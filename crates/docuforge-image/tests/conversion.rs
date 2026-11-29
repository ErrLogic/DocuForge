use std::{fs, process::Command};

use docuforge_image::{Conversion, Format, ImageError, convert};
use image::{ImageFormat, Rgba, RgbaImage};

#[test]
fn detects_source_formats_resizes_and_preserves_png_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("png-with-another-extension.dat");
    let output = dir.path().join("resized.png");
    let pixels = RgbaImage::from_pixel(32, 16, Rgba([90, 140, 180, 110]));
    pixels.save_with_format(&source, ImageFormat::Png).unwrap();

    let run = Command::new(env!("CARGO_BIN_EXE_docuforge-image-convert"))
        .args([&source, &output])
        .args(["png", "16", "16", "85"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{:?}", run.stderr);
    let image = image::open(output).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (16, 8));
    assert_eq!(*image.get_pixel(8, 4), Rgba([90, 140, 180, 110]));
}

#[test]
fn converts_jpeg_and_png_and_protects_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("transparent.png");
    let jpeg = dir.path().join("flat.jpg");
    let png = dir.path().join("restored.png");
    RgbaImage::from_pixel(16, 16, Rgba([255, 0, 0, 0]))
        .save(&source)
        .unwrap();
    let original = fs::read(&source).unwrap();
    let settings = Conversion {
        format: Format::Jpeg,
        size: None,
        jpeg_quality: 90,
    };

    convert(&source, &jpeg, settings).unwrap();
    convert(
        &jpeg,
        &png,
        Conversion {
            format: Format::Png,
            ..settings
        },
    )
    .unwrap();
    assert_eq!(
        image::open(png).unwrap().to_rgb8().get_pixel(8, 8).0,
        [255, 255, 255]
    );
    assert!(convert(&source, &source, settings).is_err());
    assert_eq!(fs::read(&source).unwrap(), original);

    let missing = dir.path().join("unwritten.jpg");
    assert!(matches!(
        convert(
            &source,
            &missing,
            Conversion {
                size: Some((20_000, 20_000)),
                ..settings
            }
        ),
        Err(ImageError::Size)
    ));
    assert!(matches!(
        convert(
            &source,
            &missing,
            Conversion {
                jpeg_quality: 0,
                ..settings
            }
        ),
        Err(ImageError::Quality)
    ));
    fs::write(&source, b"invalid").unwrap();
    assert!(matches!(
        convert(&source, &missing, settings),
        Err(ImageError::Input { .. })
    ));
    assert!(!missing.exists());
}
