//! Offline image conversion with bounded input and no-clobber output.

mod batch;
mod pdf;
pub use batch::{BatchError, BatchItem, BatchOutput, convert_batch};
pub use pdf::images_to_pdf;

use std::{
    fs::{self, File},
    io::{self, BufReader, Cursor, Read},
    path::{Path, PathBuf},
};

use image::{DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use tempfile::NamedTempFile;

const INPUT_LIMIT: u64 = 64 * 1024 * 1024;
const DECODE_LIMIT: u64 = 128 * 1024 * 1024;
const PIXEL_LIMIT: u64 = 24_000_000;
const MAX_DIMENSION: u32 = 16_384;

/// A supported output encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Lossless PNG, including transparency.
    Png,
    /// JPEG with transparency composited onto white.
    Jpeg,
    /// Lossless WebP.
    WebP,
    /// RGB bitmap with transparency composited onto white.
    Bmp,
    /// Single-frame GIF with palette quantization.
    Gif,
}

impl Format {
    /// The preferred extension and short command-line name.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Bmp => "bmp",
            Self::Gif => "gif",
        }
    }
}

impl std::str::FromStr for Format {
    type Err = ImageError;

    /// Parse an output format by its common extension.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::WebP),
            "bmp" => Ok(Self::Bmp),
            "gif" => Ok(Self::Gif),
            _ => Err(ImageError::Format),
        }
    }
}

/// Filename extensions shown by native image dialogs.
pub const INPUT_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Settings for converting one image.
#[derive(Clone, Copy, Debug)]
pub struct Conversion {
    /// Output encoding.
    pub format: Format,
    /// Optional bounding box in pixels. The aspect ratio is retained.
    pub size: Option<(u32, u32)>,
    /// JPEG quality on a 1–100 scale. PNG ignores this value.
    pub jpeg_quality: u8,
}

/// Pixel dimensions of the converted image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// A failure while reading, converting, or publishing an image.
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    /// An input image could not be opened or decoded.
    #[error("cannot read image {path:?}: {reason}")]
    Input {
        /// The source path.
        path: PathBuf,
        /// The reason the image could not be read.
        reason: String,
    },
    /// The selected image format is unavailable.
    #[error("choose PNG, JPEG, WebP, BMP, or GIF")]
    Format,
    /// The requested dimensions exceed the output limits.
    #[error(
        "dimensions must be between 1 and {MAX_DIMENSION} pixels per side and at most {PIXEL_LIMIT} pixels total"
    )]
    Size,
    /// JPEG quality is outside its supported range.
    #[error("JPEG quality must be between 1 and 100")]
    Quality,
    /// The encoder could not write the image.
    #[error("cannot encode image: {0}")]
    Encode(#[from] image::ImageError),
    /// The image selection is too large to assemble into one bounded document.
    #[error("select 1–64 images with at most 40 million pixels in total")]
    PdfLimit,
    /// A PDF page could not be encoded.
    #[error("cannot encode PDF: {0}")]
    Pdf(#[from] lopdf::Error),
    /// The destination could not be created.
    #[error("cannot write {path:?}: {source}")]
    Output {
        /// The destination path.
        path: PathBuf,
        /// The underlying filesystem error.
        source: io::Error,
    },
}

/// Convert a supported image by file signature and publish a new image.
///
/// EXIF orientation is applied before resizing. Metadata and color profiles are
/// omitted. Animated images use the first/default frame.
pub fn convert(
    input: &Path,
    output: &Path,
    settings: Conversion,
) -> Result<Dimensions, ImageError> {
    if let Some((width, height)) = settings.size
        && !valid_size(width, height)
    {
        return Err(ImageError::Size);
    }
    if settings.format == Format::Jpeg && !(1..=100).contains(&settings.jpeg_quality) {
        return Err(ImageError::Quality);
    }
    let mut image = decode(input)?;
    if let Some((width, height)) = settings.size {
        image = image.resize(width, height, image::imageops::FilterType::Lanczos3);
    }
    let (width, height) = image.dimensions();
    write_image(output, |file| {
        match settings.format {
            Format::Png => image.write_to(file, ImageFormat::Png)?,
            Format::WebP => {
                DynamicImage::ImageRgba8(image.to_rgba8()).write_to(file, ImageFormat::WebP)?
            }
            Format::Bmp => DynamicImage::ImageRgb8(white_background(&image))
                .write_to(file, ImageFormat::Bmp)?,
            Format::Gif => {
                DynamicImage::ImageRgba8(image.to_rgba8()).write_to(file, ImageFormat::Gif)?
            }
            Format::Jpeg => {
                let flattened = white_background(&image);
                image::codecs::jpeg::JpegEncoder::new_with_quality(file, settings.jpeg_quality)
                    .encode_image(&flattened)?;
            }
        }
        Ok(())
    })?;
    Ok(Dimensions { width, height })
}

fn valid_size(width: u32, height: u32) -> bool {
    (1..=MAX_DIMENSION).contains(&width)
        && (1..=MAX_DIMENSION).contains(&height)
        && u64::from(width) * u64::from(height) <= PIXEL_LIMIT
}

fn read_image(input: &Path) -> Result<(Vec<u8>, ImageFormat), ImageError> {
    let invalid = |reason| ImageError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let io_error = |error: io::Error| invalid(error.to_string());
    let metadata = fs::symlink_metadata(input).map_err(io_error)?;
    if !metadata.is_file() || metadata.len() > INPUT_LIMIT {
        return Err(invalid("expected a regular file up to 64 MiB".into()));
    }
    let mut data = Vec::new();
    BufReader::new(File::open(input).map_err(io_error)?)
        .take(INPUT_LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(io_error)?;
    if data.len() as u64 > INPUT_LIMIT {
        return Err(invalid("image exceeds 64 MiB".into()));
    }
    let format = image::guess_format(&data).map_err(|error| invalid(error.to_string()))?;
    if !matches!(
        format,
        ImageFormat::Png
            | ImageFormat::Jpeg
            | ImageFormat::WebP
            | ImageFormat::Bmp
            | ImageFormat::Gif
    ) {
        return Err(invalid(
            "only PNG, JPEG, WebP, BMP, and GIF input is supported".into(),
        ));
    }
    Ok((data, format))
}

fn image_reader(data: &[u8], format: ImageFormat) -> ImageReader<Cursor<&[u8]>> {
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(DECODE_LIMIT);
    reader.limits(limits);
    reader
}

fn decode(input: &Path) -> Result<DynamicImage, ImageError> {
    let invalid = |error: image::ImageError| ImageError::Input {
        path: input.to_path_buf(),
        reason: error.to_string(),
    };
    let (data, format) = read_image(input)?;
    let mut decoder = image_reader(&data, format)
        .into_decoder()
        .map_err(invalid)?;
    let (width, height) = decoder.dimensions();
    if !valid_size(width, height) || decoder.total_bytes() > DECODE_LIMIT {
        return Err(ImageError::Size);
    }
    let orientation = decoder.orientation().map_err(invalid)?;
    let mut result = DynamicImage::from_decoder(decoder).map_err(invalid)?;
    result.apply_orientation(orientation);
    Ok(result)
}

fn white_background(image: &DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.to_rgb8();
    }
    let pixels = image.to_rgba8();
    RgbImage::from_fn(pixels.width(), pixels.height(), |x, y| {
        let [r, g, b, opacity] = pixels.get_pixel(x, y).0;
        let alpha = u16::from(opacity);
        image::Rgb(
            [r, g, b]
                .map(|value| ((u16::from(value) * alpha + 255 * (255 - alpha) + 127) / 255) as u8),
        )
    })
}

fn write_image(
    output: &Path,
    write: impl FnOnce(&mut File) -> Result<(), ImageError>,
) -> Result<(), ImageError> {
    let failure = |source| ImageError::Output {
        path: output.to_path_buf(),
        source,
    };
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = NamedTempFile::new_in(parent).map_err(failure)?;
    write(temp.as_file_mut())?;
    temp.as_file().sync_all().map_err(failure)?;
    temp.persist_noclobber(output)
        .map_err(|error| failure(error.error))?;
    Ok(())
}

/// Header and metadata information for a supported image.
#[derive(Debug)]
pub struct Metadata {
    /// Detected image encoding.
    pub format: Format,
    /// Stored width and height before applying EXIF orientation.
    pub dimensions: Dimensions,
    /// Encoded file size in bytes.
    pub bytes: usize,
    /// Decoded pixels support an alpha channel.
    pub has_alpha: bool,
    /// EXIF metadata is present.
    pub has_exif: bool,
    /// EXIF orientation, from 1 to 8.
    pub orientation: u8,
    /// An embedded ICC color profile is present.
    pub has_icc: bool,
}

/// Inspect an image's metadata without decoding its pixel buffer.
pub fn inspect(input: &Path) -> Result<Metadata, ImageError> {
    let (data, encoding) = read_image(input)?;
    let invalid = |error: image::ImageError| ImageError::Input {
        path: input.to_path_buf(),
        reason: error.to_string(),
    };
    let mut decoder = image_reader(&data, encoding)
        .into_decoder()
        .map_err(invalid)?;
    let (width, height) = decoder.dimensions();
    if !valid_size(width, height) || decoder.total_bytes() > DECODE_LIMIT {
        return Err(ImageError::Size);
    }
    let has_exif = decoder.exif_metadata().map_err(invalid)?.is_some();
    let orientation = decoder.orientation().map_err(invalid)?.to_exif();
    let has_icc = decoder.icc_profile().map_err(invalid)?.is_some();
    Ok(Metadata {
        format: match encoding {
            ImageFormat::Png => Format::Png,
            ImageFormat::Jpeg => Format::Jpeg,
            ImageFormat::WebP => Format::WebP,
            ImageFormat::Bmp => Format::Bmp,
            ImageFormat::Gif => Format::Gif,
            _ => return Err(ImageError::Format),
        },
        dimensions: Dimensions { width, height },
        bytes: data.len(),
        has_alpha: decoder.color_type().has_alpha(),
        has_exif,
        orientation,
        has_icc,
    })
}
