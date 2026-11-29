use std::path::{Path, PathBuf};

use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};

use crate::{ImageError, decode, white_background, write_image};

const PAGE_WIDTH: f32 = 595.0;
const PAGE_HEIGHT: f32 = 842.0;
const MARGIN: f32 = 24.0;
const MAX_ITEMS: usize = 64;
const MAX_PIXELS: u64 = 40_000_000;

/// Create a PDF containing one image per A4 page, in the given order.
///
/// Transparency is composited onto white. Images retain their pixel dimensions
/// and are compressed losslessly inside the PDF. Existing outputs are preserved.
pub fn images_to_pdf(inputs: &[PathBuf], output: &Path) -> Result<usize, ImageError> {
    if !(1..=MAX_ITEMS).contains(&inputs.len()) {
        return Err(ImageError::PdfLimit);
    }
    let mut pdf = Document::with_version("1.7");
    let pages = pdf.new_object_id();
    let mut children = Vec::with_capacity(inputs.len());
    let mut pixels = 0;

    for input in inputs {
        let decoded = decode(input)?;
        let (width, height) = (decoded.width(), decoded.height());
        pixels += u64::from(width) * u64::from(height);
        if pixels > MAX_PIXELS {
            return Err(ImageError::PdfLimit);
        }
        let mut raster = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(width),
                "Height" => i64::from(height),
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
            },
            white_background(&decoded).into_raw(),
        );
        raster.compress()?;
        let image_id = pdf.add_object(raster);
        let content = pdf.add_object(Stream::new(
            dictionary! {},
            placement(width, height).encode()?,
        ));
        let page = pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
            "Contents" => content,
        });
        children.push(Object::Reference(page));
    }

    pdf.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => children,
            "Count" => inputs.len() as i64,
            "MediaBox" => vec![0.into(), 0.into(), PAGE_WIDTH.into(), PAGE_HEIGHT.into()],
        }),
    );
    let root = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    pdf.trailer.set("Root", root);
    write_image(output, |file| {
        pdf.save_to(file).map_err(|source| ImageError::Output {
            path: output.to_path_buf(),
            source,
        })
    })?;
    Ok(inputs.len())
}

fn placement(width: u32, height: u32) -> Content {
    let (width, height) = (width as f32, height as f32);
    let scale = ((PAGE_WIDTH - 2.0 * MARGIN) / width).min((PAGE_HEIGHT - 2.0 * MARGIN) / height);
    let (width, height) = (width * scale, height * scale);
    Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "cm",
                vec![
                    width.into(),
                    0.into(),
                    0.into(),
                    height.into(),
                    ((PAGE_WIDTH - width) / 2.0).into(),
                    ((PAGE_HEIGHT - height) / 2.0).into(),
                ],
            ),
            Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
            Operation::new("Q", vec![]),
        ],
    }
}
