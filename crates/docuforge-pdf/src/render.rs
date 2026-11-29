use std::{
    env, io,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

use image::{DynamicImage, ImageFormat};
use pdfium_render::prelude::{PdfPages, PdfRenderConfig, Pdfium};

use crate::{MAX_TOTAL_INPUT_BYTES, read_source, write_new};

const PREVIEW_WIDTH: i32 = 1000;
const PREVIEW_HEIGHT: i32 = 1300;

// PDFium maintains global state. Keep one binding and serialize native rendering,
// including calls from users of this crate outside the desktop job queue.
static PDFIUM: Mutex<Option<Pdfium>> = Mutex::new(None);

/// One rasterized PDF page and the source document's page count.
pub struct PagePreview {
    /// Encoded PNG bytes.
    pub png: Vec<u8>,
    /// A small PNG for the visual selection tray.
    pub thumbnail_png: Vec<u8>,
    /// Number of pages in the source PDF.
    pub total_pages: u32,
}

/// A failure while rasterizing a PDF page.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The configured PDFium installation is missing or incompatible.
    #[error(
        "PDFium is unavailable at {path:?}: {reason}. Install the compatible PDFium library or set DOCUFORGE_PDFIUM to its absolute path"
    )]
    Library {
        /// Library path or invalid configured value.
        path: PathBuf,
        /// Binding failure.
        reason: String,
    },
    /// The native renderer was interrupted in another thread.
    #[error("the PDF renderer is unavailable after an interrupted render")]
    Unavailable,
    /// The source file could not be read or opened.
    #[error("cannot open PDF {path:?}: {reason}")]
    Input {
        /// Source file.
        path: PathBuf,
        /// Reason the source could not be opened.
        reason: String,
    },
    /// The requested one-based number falls outside the document.
    #[error("page {page} is outside the valid range 1–{total}")]
    PageOutOfBounds {
        /// Requested page number.
        page: u32,
        /// Page count.
        total: u32,
    },
    /// PDFium or the PNG encoder could not produce a preview.
    #[error("cannot render page {page}: {reason}")]
    Render {
        /// Requested page number.
        page: u32,
        /// Rendering failure.
        reason: String,
    },
    /// Invalid compression quality.
    #[error("JPEG quality must be between 1 and 100")]
    Quality,
    /// The document is too large for the chosen raster operation.
    #[error("the operation supports at most {limit} pages (document has {actual})")]
    PageLimit {
        /// Maximum supported page count.
        limit: u32,
        /// Page count in the source PDF.
        actual: u32,
    },
    /// The combined PNG output exceeded its budget.
    #[error("image export exceeds the combined output limit of 512 MiB")]
    OutputLimit,
    /// A destination could not be created.
    #[error("cannot write {path:?}: {source}")]
    Output {
        /// Destination for the PNG.
        path: PathBuf,
        /// Underlying write error.
        source: io::Error,
    },
}

/// Render a one-based PDF page to a PNG bounded to 1000 × 1300 pixels.
///
/// PDFium is loaded from the absolute `DOCUFORGE_PDFIUM` path or beside the
/// executable. The source PDF remains local and untouched.
pub fn render_page(input: &Path, page: u32) -> Result<PagePreview, RenderError> {
    with_pdf_pages(input, |_, pages, total_pages| {
        let raster = rasterize_page(pages, page, total_pages, (PREVIEW_WIDTH, PREVIEW_HEIGHT))?;
        let png = encode_png(&raster.image, page)?;
        let thumbnail = raster.image.thumbnail(132, 168);
        let thumbnail_png = encode_png(&thumbnail, page)?;
        Ok(PagePreview {
            png,
            thumbnail_png,
            total_pages,
        })
    })
}

pub(super) fn with_pdf_pages<T>(
    input: &Path,
    use_pages: impl FnOnce(&[u8], &PdfPages<'_>, u32) -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    let input_error = |reason| RenderError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let mut remaining = MAX_TOTAL_INPUT_BYTES;
    let data = read_source(input, &mut remaining).map_err(input_error)?;
    let metadata = lopdf::Document::load_metadata_mem(&data)
        .map_err(|error| input_error(error.to_string()))?;
    if metadata.encrypted {
        return Err(input_error("encrypted PDFs are unsupported".into()));
    }

    let mut guard = PDFIUM.lock().map_err(|_| RenderError::Unavailable)?;
    if guard.is_none() {
        *guard = Some(load_pdfium()?);
    }
    let pdfium = guard.as_ref().ok_or(RenderError::Unavailable)?;
    let document = pdfium
        .load_pdf_from_byte_slice(&data, None)
        .map_err(|error| input_error(error.to_string()))?;
    let pages = document.pages();
    let total_pages =
        u32::try_from(pages.len()).map_err(|_| input_error("invalid page count".into()))?;
    if total_pages == 0 {
        return Err(input_error("the document has no pages".into()));
    }
    use_pages(&data, pages, total_pages)
}

pub(super) struct RasterPage {
    pub image: DynamicImage,
    pub width_points: f32,
    pub height_points: f32,
}

pub(super) fn rasterize_page(
    pages: &PdfPages<'_>,
    page: u32,
    total_pages: u32,
    maximum: (i32, i32),
) -> Result<RasterPage, RenderError> {
    if page == 0 || page > total_pages {
        return Err(RenderError::PageOutOfBounds {
            page,
            total: total_pages,
        });
    }

    let render_error = |reason| RenderError::Render { page, reason };
    let source_page = pages
        .get(page as i32 - 1)
        .map_err(|error| render_error(error.to_string()))?;
    let width = source_page.width().value;
    let height = source_page.height().value;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(render_error("invalid page dimensions".into()));
    }
    let scale =
        (f64::from(maximum.0) / f64::from(width)).min(f64::from(maximum.1) / f64::from(height));
    let pixel_width = (f64::from(width) * scale)
        .round()
        .clamp(1.0, f64::from(maximum.0)) as i32;
    let pixel_height = (f64::from(height) * scale)
        .round()
        .clamp(1.0, f64::from(maximum.1)) as i32;
    let bitmap = source_page
        .render_with_config(&PdfRenderConfig::new().set_fixed_size(pixel_width, pixel_height))
        .map_err(|error| render_error(error.to_string()))?;
    Ok(RasterPage {
        image: bitmap
            .as_image()
            .map_err(|error| render_error(error.to_string()))?,
        width_points: width,
        height_points: height,
    })
}

fn encode_png(image: &DynamicImage, page: u32) -> Result<Vec<u8>, RenderError> {
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| RenderError::Render {
            page,
            reason: error.to_string(),
        })?;
    Ok(png.into_inner())
}

/// Image encoding for PDF page exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageImageFormat {
    /// Lossless PNG.
    Png,
    /// JPEG with quality 85.
    Jpeg,
}

impl PageImageFormat {
    /// The file extension used for page images.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    /// Human-readable name shown in the export action.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
        }
    }

    fn encode(self, image: &DynamicImage, page: u32) -> Result<Vec<u8>, RenderError> {
        if self == Self::Png {
            return encode_png(image, page);
        }
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 85)
            .encode_image(&image.to_rgb8())
            .map_err(|error| RenderError::Render {
                page,
                reason: error.to_string(),
            })?;
        Ok(data)
    }
}

/// The output folder and number of PNGs written in a batch.
#[derive(Debug)]
pub struct PageImages {
    /// Newly created output subfolder.
    pub directory: PathBuf,
    /// Number of PNG images written.
    pub pages: u32,
}

/// Export every page of a PDF to numbered PNGs in a newly created subfolder.
///
/// The source is opened once. A failed batch removes its partial results.
pub fn export_all_pages_png(input: &Path, destination: &Path) -> Result<PageImages, RenderError> {
    export_all_page_images(input, destination, PageImageFormat::Png)
}

/// Export every page to the chosen format in a newly created subfolder.
pub fn export_all_page_images(
    input: &Path,
    destination: &Path,
    format: PageImageFormat,
) -> Result<PageImages, RenderError> {
    const MAX_PAGES: u32 = 96;
    const MAX_BYTES: u64 = 512 * 1024 * 1024;
    with_pdf_pages(input, |_, pdf, total_pages| {
        if total_pages > MAX_PAGES {
            return Err(RenderError::PageLimit {
                limit: MAX_PAGES,
                actual: total_pages,
            });
        }
        let directory = tempfile::Builder::new()
            .prefix(match format {
                PageImageFormat::Png => "docuforge-png-",
                PageImageFormat::Jpeg => "docuforge-jpeg-",
            })
            .tempdir_in(destination)
            .map_err(|source| RenderError::Output {
                path: destination.to_path_buf(),
                source,
            })?;
        let mut bytes = 0;
        for page in 1..=total_pages {
            let raster = rasterize_page(pdf, page, total_pages, (PREVIEW_WIDTH, PREVIEW_HEIGHT))?;
            let data = format.encode(&raster.image, page)?;
            bytes += data.len() as u64;
            if bytes > MAX_BYTES {
                return Err(RenderError::OutputLimit);
            }
            let output = directory
                .path()
                .join(format!("page-{page:03}.{}", format.extension()));
            write_new(&output, |file| file.write_all(&data)).map_err(|source| {
                RenderError::Output {
                    path: output,
                    source,
                }
            })?;
        }
        Ok(PageImages {
            directory: directory.keep(),
            pages: total_pages,
        })
    })
}

/// Render and save one page as a PNG without replacing an existing destination.
pub fn export_page_png(input: &Path, page: u32, output: &Path) -> Result<(), RenderError> {
    render_page(input, page)?.save_png(output)
}

/// Render and export one PDF page in the chosen format.
pub fn export_page_image(
    input: &Path,
    page: u32,
    output: &Path,
    format: PageImageFormat,
) -> Result<(), RenderError> {
    with_pdf_pages(input, |_, pages, total_pages| {
        let raster = rasterize_page(pages, page, total_pages, (PREVIEW_WIDTH, PREVIEW_HEIGHT))?;
        let data = format.encode(&raster.image, page)?;
        save_image_bytes(output, &data)
    })
}

impl PagePreview {
    /// Write the already-rendered PNG without replacing an existing destination.
    pub fn save_png(&self, output: &Path) -> Result<(), RenderError> {
        save_image_bytes(output, &self.png)
    }

    /// Write the already-rendered page in the requested image format.
    pub fn save_image(
        &self,
        page: u32,
        output: &Path,
        format: PageImageFormat,
    ) -> Result<(), RenderError> {
        if format == PageImageFormat::Png {
            return self.save_png(output);
        }
        let image =
            image::load_from_memory_with_format(&self.png, ImageFormat::Png).map_err(|error| {
                RenderError::Render {
                    page,
                    reason: error.to_string(),
                }
            })?;
        save_image_bytes(output, &format.encode(&image, page)?)
    }
}

fn save_image_bytes(output: &Path, data: &[u8]) -> Result<(), RenderError> {
    write_new(output, |file| file.write_all(data)).map_err(|source| RenderError::Output {
        path: output.to_path_buf(),
        source,
    })
}

fn load_pdfium() -> Result<Pdfium, RenderError> {
    let path = match env::var_os("DOCUFORGE_PDFIUM") {
        Some(value) => PathBuf::from(value),
        None => {
            let exe = env::current_exe().map_err(|error| RenderError::Library {
                path: PathBuf::new(),
                reason: error.to_string(),
            })?;
            exe.with_file_name(Pdfium::pdfium_platform_library_name())
        }
    };
    let library_error = |reason| RenderError::Library {
        path: path.clone(),
        reason,
    };
    if !path.is_absolute() {
        return Err(library_error("expected an absolute path".into()));
    }
    let bindings =
        Pdfium::bind_to_library(&path).map_err(|error| library_error(error.to_string()))?;
    Ok(Pdfium::new(bindings))
}
