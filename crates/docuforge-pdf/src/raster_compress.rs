use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};

use crate::{
    CompressionOutput, RenderError,
    compress::save_smaller,
    render::{rasterize_page, with_pdf_pages},
};

const MAX_PAGES: u32 = 96;
const RASTER_SIDE: i32 = 1200;

/// Rebuild a PDF using JPEG page images and a quality setting between 1 and 100.
///
/// A smaller result retains the visible pages and their dimensions, while
/// interactive content, text selection and metadata are discarded. The original
/// bytes are saved if the rebuilt file is as large or larger.
pub fn compress_rasterized(
    input: &Path,
    output: &Path,
    quality: u8,
) -> Result<CompressionOutput, RenderError> {
    if !(1..=100).contains(&quality) {
        return Err(RenderError::Quality);
    }
    with_pdf_pages(input, |bytes, pages, count| {
        if count > MAX_PAGES {
            return Err(RenderError::PageLimit {
                actual: count,
                limit: MAX_PAGES,
            });
        }
        let mut pdf = Document::with_version("1.7");
        let parent = pdf.new_object_id();
        let mut children = Vec::with_capacity(count as usize);
        for page in 1..=count {
            let fail = |reason| RenderError::Render { page, reason };
            let raster = rasterize_page(pages, page, count, (RASTER_SIDE, RASTER_SIDE))?;
            let rgb = raster.image.to_rgb8();
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, quality)
                .encode_image(&rgb)
                .map_err(|error| fail(error.to_string()))?;
            let image = pdf.add_object(Stream::new(
                dictionary! {
                    "Type" => "XObject", "Subtype" => "Image", "ColorSpace" => "DeviceRGB",
                    "BitsPerComponent" => 8, "Filter" => "DCTDecode",
                    "Width" => i64::from(rgb.width()), "Height" => i64::from(rgb.height()),
                },
                jpeg,
            ));
            let (w, h) = (raster.width_points, raster.height_points);
            let content = Content {
                operations: vec![
                    Operation::new("q", vec![]),
                    Operation::new(
                        "cm",
                        vec![w.into(), 0.into(), 0.into(), h.into(), 0.into(), 0.into()],
                    ),
                    Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
                    Operation::new("Q", vec![]),
                ],
            }
            .encode()
            .map_err(|error| fail(error.to_string()))?;
            let content = pdf.add_object(Stream::new(dictionary! {}, content));
            let page = pdf.add_object(dictionary! {
                "Type" => "Page", "Parent" => parent, "Contents" => content,
                "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
                "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image } },
            });
            children.push(Object::Reference(page));
        }
        pdf.set_object(
            parent,
            dictionary! { "Type" => "Pages", "Kids" => children, "Count" => i64::from(count) },
        );
        let root = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
        pdf.trailer.set("Root", root);
        save_smaller(&mut pdf, bytes, output).map_err(|source| RenderError::Output {
            path: output.to_path_buf(),
            source,
        })
    })
}
