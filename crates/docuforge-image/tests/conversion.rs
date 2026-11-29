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

#[test]
fn batch_keeps_successes_and_reports_invalid_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("first.png");
    let broken = dir.path().join("broken.png");
    RgbaImage::from_pixel(12, 8, Rgba([40, 80, 160, 255]))
        .save(&source)
        .unwrap();
    fs::write(&broken, b"invalid").unwrap();
    let output = dir.path().join("output");
    fs::create_dir(&output).unwrap();
    let settings = Conversion {
        format: Format::Png,
        size: None,
        jpeg_quality: 85,
    };

    let result = docuforge_image::convert_batch(
        &[source.clone(), broken.clone(), source],
        &output,
        settings,
    )
    .unwrap();
    let folder = result.directory.unwrap();
    assert!(result.items[0].result.is_ok());
    assert!(result.items[1].result.is_err());
    assert!(result.items[2].result.is_ok());
    assert!(!folder.join("image-002.png").exists());
    for name in ["image-001.png", "image-003.png"] {
        assert_eq!(
            image::open(folder.join(name))
                .unwrap()
                .to_rgba8()
                .get_pixel(0, 0)
                .0,
            [40, 80, 160, 255]
        );
    }

    assert!(
        docuforge_image::convert_batch(&[broken], &output, settings)
            .unwrap()
            .directory
            .is_none()
    );
    assert_eq!(fs::read_dir(output).unwrap().count(), 1);
}

#[test]
fn inspects_metadata_by_signature_and_reports_alpha() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("metadata.jpg");
    RgbaImage::from_pixel(17, 9, Rgba([220, 100, 40, 130]))
        .save_with_format(&source, ImageFormat::Png)
        .unwrap();
    let info = docuforge_image::inspect(&source).unwrap();
    assert_eq!(info.format, Format::Png);
    assert_eq!((info.dimensions.width, info.dimensions.height), (17, 9));
    assert_eq!(info.bytes as u64, fs::metadata(&source).unwrap().len());
    assert!(info.has_alpha);
    assert!(!info.has_exif);
    assert!(!info.has_icc);
    assert_eq!(info.orientation, 1);

    let cli = Command::new(env!("CARGO_BIN_EXE_docuforge-image-info"))
        .arg(source)
        .output()
        .unwrap();
    assert!(cli.status.success());
    assert!(String::from_utf8_lossy(&cli.stdout).contains("Alpha channel: true"));
}

#[test]
fn creates_one_pdf_page_per_image_in_input_order() {
    let directory = tempfile::tempdir().unwrap();
    let first = directory.path().join("first.png");
    let second = directory.path().join("second.png");
    let output = directory.path().join("images.pdf");
    RgbaImage::from_pixel(8, 4, Rgba([220, 30, 60, 255]))
        .save(&first)
        .unwrap();
    RgbaImage::from_pixel(4, 8, Rgba([10, 120, 210, 0]))
        .save(&second)
        .unwrap();

    let run = Command::new(env!("CARGO_BIN_EXE_docuforge-images-to-pdf"))
        .args([&output, &second, &first])
        .output()
        .unwrap();
    assert!(run.status.success(), "{:?}", run.stderr);
    let pdf = lopdf::Document::load(&output).unwrap();
    assert_eq!(pdf.page_iter().count(), 2);
    for (id, dimensions, color) in pdf
        .page_iter()
        .zip([(4, 8), (8, 4)])
        .zip([[255, 255, 255], [220, 30, 60]])
        .map(|((id, dimensions), color)| (id, dimensions, color))
    {
        let page = pdf.get_dictionary(id).unwrap();
        let object = page
            .get(b"Resources")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"XObject")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Im0")
            .unwrap()
            .as_reference()
            .unwrap();
        let stream = pdf.get_object(object).unwrap().as_stream().unwrap();
        assert_eq!(
            stream.dict.get(b"Width").unwrap().as_i64().unwrap(),
            dimensions.0
        );
        assert_eq!(
            stream.dict.get(b"Height").unwrap().as_i64().unwrap(),
            dimensions.1
        );
        let pixels = if stream.dict.has(b"Filter") {
            stream.decompressed_content().unwrap()
        } else {
            stream.content.clone()
        };
        let (pixels, remainder) = pixels.as_chunks::<3>();
        assert!(remainder.is_empty());
        assert!(pixels.iter().all(|pixel| *pixel == color));
    }
    assert!(docuforge_image::images_to_pdf(&[first], &output).is_err());
}

#[test]
fn converts_webp_bmp_and_gif_and_uses_only_the_first_animation_frame() {
    let directory = tempfile::tempdir().unwrap();
    let gif = directory.path().join("animated.gif");
    let source = fs::File::create(&gif).unwrap();
    let mut encoder = image::codecs::gif::GifEncoder::new(source);
    for color in [[240, 30, 50, 255], [20, 80, 240, 255]] {
        let pixels = RgbaImage::from_pixel(16, 16, Rgba(color));
        encoder.encode_frame(image::Frame::new(pixels)).unwrap();
    }
    drop(encoder);
    assert_eq!(docuforge_image::inspect(&gif).unwrap().format, Format::Gif);
    let webp = directory.path().join("first.webp");
    let bmp = directory.path().join("first.bmp");
    let converted_gif = directory.path().join("first-only.gif");
    let settings = Conversion {
        format: Format::WebP,
        size: None,
        jpeg_quality: 85,
    };
    convert(&gif, &webp, settings).unwrap();
    convert(
        &webp,
        &bmp,
        Conversion {
            format: Format::Bmp,
            ..settings
        },
    )
    .unwrap();
    convert(
        &bmp,
        &converted_gif,
        Conversion {
            format: Format::Gif,
            ..settings
        },
    )
    .unwrap();

    for (file, format) in [
        (webp, Format::WebP),
        (bmp, Format::Bmp),
        (converted_gif.clone(), Format::Gif),
    ] {
        assert_eq!(docuforge_image::inspect(&file).unwrap().format, format);
        assert_eq!(
            image::open(file).unwrap().to_rgba8().get_pixel(8, 8).0,
            [240, 30, 50, 255]
        );
    }
    let gif = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(
        fs::File::open(converted_gif).unwrap(),
    ))
    .unwrap();
    assert_eq!(image::AnimationDecoder::into_frames(gif).count(), 1);
}
