use std::{fs, path::Path, process::Command};

use lopdf::{Document, Object, Stream, dictionary};

fn fixture(path: &Path, width: i64, content: &[u8]) {
    let mut pdf = Document::with_version("1.7");
    let pages = pdf.new_object_id();
    let stream = pdf.add_object(Stream::new(dictionary! {}, content.to_vec()));
    let page = pdf.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages, "Contents" => stream,
    });
    pdf.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Count" => 1, "Kids" => vec![Object::Reference(page)],
            "MediaBox" => vec![0.into(), 0.into(), width.into(), 200.into()],
            "Resources" => dictionary! {},
        }),
    );
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    pdf.trailer.set("Root", catalog);
    pdf.save(path).unwrap();
}

#[test]
fn merges_in_argument_order_and_preserves_inherited_page_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first input.pdf");
    let second = dir.path().join("second.pdf");
    let output = dir.path().join("merged.pdf");
    fixture(&first, 250, b"1 0 0 rg");
    fixture(&second, 400, b"0 1 0 rg");

    let process = Command::new(env!("CARGO_BIN_EXE_docuforge-merge"))
        .args([&output, &second, &first])
        .output()
        .unwrap();
    assert!(process.status.success(), "{:?}", process.stderr);
    assert_eq!(process.stdout.trim_ascii(), b"Wrote 2 pages.");

    let pdf = Document::load(output).unwrap();
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    for (index, width, content) in [(1, 400, &b"0 1 0 rg"[..]), (2, 250, &b"1 0 0 rg"[..])] {
        let page = pages[&index];
        assert_eq!(pdf.get_page_content(page).trim_ascii(), content);
        let parent = pdf
            .get_dictionary(page)
            .unwrap()
            .get(b"Parent")
            .unwrap()
            .as_reference()
            .unwrap();
        let media_box = pdf
            .get_dictionary(parent)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(media_box[2].as_i64().unwrap(), width);
    }
}

#[test]
fn preserves_existing_outputs_and_leaves_no_output_for_invalid_input() {
    let dir = tempfile::tempdir().unwrap();
    let valid = dir.path().join("original.pdf");
    let invalid = dir.path().join("invalid.pdf");
    let output = dir.path().join("output.pdf");
    fixture(&valid, 250, b"1 0 0 rg");
    let original = fs::read(&valid).unwrap();

    assert!(docuforge_pdf::merge(&[valid.clone(), valid.clone()], &valid).is_err());
    assert_eq!(fs::read(&valid).unwrap(), original);

    for contents in [b"".as_slice(), b"not a pdf", b"%PDF-1.7\nmalformed"] {
        fs::write(&invalid, contents).unwrap();
        assert!(docuforge_pdf::merge(&[valid.clone(), invalid.clone()], &output).is_err());
        assert!(!output.exists());
    }
}

#[test]
fn extracts_an_inclusive_range_from_nested_page_trees() {
    let dir = tempfile::tempdir().unwrap();
    let originals = [250, 350, 450].map(|width| {
        let path = dir.path().join(format!("{width}.pdf"));
        fixture(&path, width, format!("{width} w").as_bytes());
        path
    });
    let source = dir.path().join("source.pdf");
    let output = dir.path().join("selected.pdf");
    docuforge_pdf::merge(&originals, &source).unwrap();

    let process = Command::new(env!("CARGO_BIN_EXE_docuforge-extract"))
        .arg(&source)
        .arg(&output)
        .args(["2", "3"])
        .output()
        .unwrap();
    assert!(process.status.success(), "{:?}", process.stderr);
    assert_eq!(process.stdout.trim_ascii(), b"Wrote 2 pages.");

    let pdf = Document::load(&output).unwrap();
    let contents: Vec<_> = pdf
        .page_iter()
        .map(|page| pdf.get_page_content(page))
        .collect();
    assert_eq!(contents.len(), 2);
    assert_eq!(contents[0].trim_ascii(), b"350 w");
    assert_eq!(contents[1].trim_ascii(), b"450 w");

    let original = fs::read(&source).unwrap();
    assert!(docuforge_pdf::extract_pages(&source, 1..=1, &source).is_err());
    assert_eq!(fs::read(&source).unwrap(), original);
    let invalid = dir.path().join("invalid-range.pdf");
    assert!(matches!(
        docuforge_pdf::extract_pages(&source, 2..=4, &invalid),
        Err(docuforge_pdf::ExtractError::InvalidRange { pages: 3, .. })
    ));
    assert!(!invalid.exists());
}

#[test]
fn splits_into_ordered_parts_and_keeps_the_final_short_group() {
    use std::num::NonZeroU32;

    let dir = tempfile::tempdir().unwrap();
    let inputs = [250, 350, 450].map(|width| {
        let path = dir.path().join(format!("{width}.pdf"));
        fixture(&path, width, format!("{width} w").as_bytes());
        path
    });
    let source = dir.path().join("source.pdf");
    docuforge_pdf::merge(&inputs, &source).unwrap();
    let destination = dir.path().join("output");
    fs::create_dir(&destination).unwrap();
    let process = Command::new(env!("CARGO_BIN_EXE_docuforge-split"))
        .args([&source, &destination])
        .arg("2")
        .output()
        .unwrap();
    assert!(process.status.success(), "{:?}", process.stderr);
    let first_dir = fs::read_dir(&destination)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    for (name, expected) in [
        ("part-001.pdf", &[b"250 w".as_slice(), b"350 w"][..]),
        ("part-002.pdf", &[b"450 w".as_slice()][..]),
    ] {
        let pdf = Document::load(first_dir.join(name)).unwrap();
        let contents: Vec<_> = pdf.page_iter().map(|id| pdf.get_page_content(id)).collect();
        assert_eq!(
            contents
                .iter()
                .map(|page| page.trim_ascii())
                .collect::<Vec<_>>(),
            expected
        );
    }
    let again =
        docuforge_pdf::split_pdf(&source, NonZeroU32::new(2).unwrap(), &destination).unwrap();
    assert_eq!(again.parts, 2);
    assert_ne!(again.directory, first_dir);
    assert!(first_dir.join("part-001.pdf").is_file());

    let malformed = dir.path().join("invalid.pdf");
    fs::write(&malformed, b"%PDF-1.7\nmalformed").unwrap();
    assert!(docuforge_pdf::split_pdf(&malformed, NonZeroU32::MIN, &destination).is_err());
    assert_eq!(fs::read_dir(destination).unwrap().count(), 2);
}

#[test]
fn lossless_compression_preserves_contents_and_never_overwrites() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    let optimized = directory.path().join("optimized.pdf");
    let second_pass = directory.path().join("second-pass.pdf");
    let contents = b"0 0 10 10 re f\n".repeat(4096);
    fixture(&source, 250, &contents);
    let original = fs::read(&source).unwrap();

    let process = Command::new(env!("CARGO_BIN_EXE_docuforge-compress"))
        .args([&source, &optimized])
        .output()
        .unwrap();
    assert!(process.status.success(), "{:?}", process.stderr);
    let optimized_bytes = fs::read(&optimized).unwrap();
    assert!(optimized_bytes.len() < original.len());
    let pdf = Document::load(&optimized).unwrap();
    assert_eq!(pdf.page_iter().count(), 1);
    let page = pdf.page_iter().next().unwrap();
    assert_eq!(
        pdf.get_page_content(page).trim_ascii(),
        contents.trim_ascii()
    );

    let result = docuforge_pdf::compress_pdf(&optimized, &second_pass).unwrap();
    assert_eq!(result.original_bytes, result.output_bytes);
    assert_eq!(fs::read(second_pass).unwrap(), optimized_bytes);

    assert!(docuforge_pdf::compress_pdf(&source, &source).is_err());
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn extracts_disjoint_pages_once_each_in_source_order() {
    use docuforge_pdf::{ExtractError, PageSelection, extract_selection};

    let directory = tempfile::tempdir().unwrap();
    let inputs = [100, 200, 300, 400, 500].map(|width| {
        let path = directory.path().join(format!("{width}.pdf"));
        fixture(&path, width, format!("{width} w").as_bytes());
        path
    });
    let source = directory.path().join("source.pdf");
    let output = directory.path().join("selected.pdf");
    docuforge_pdf::merge(&inputs, &source).unwrap();

    let process = Command::new(env!("CARGO_BIN_EXE_docuforge-extract"))
        .args([&source, &output])
        .arg("5, 1-2, 2")
        .output()
        .unwrap();
    assert!(process.status.success(), "{:?}", process.stderr);
    assert_eq!(process.stdout.trim_ascii(), b"Wrote 3 pages.");
    let result = Document::load(output).unwrap();
    let content: Vec<_> = result
        .page_iter()
        .map(|id| result.get_page_content(id))
        .collect();
    assert_eq!(
        content
            .iter()
            .map(|page| page.trim_ascii())
            .collect::<Vec<_>>(),
        [b"100 w", b"200 w", b"500 w"]
    );

    for invalid in ["", "0", "1,,3", "3-2", "1-2-3", "4294967296"] {
        assert!(invalid.parse::<PageSelection>().is_err(), "{invalid}");
    }
    let large = "1-4294967295,4294967295".parse::<PageSelection>().unwrap();
    assert_eq!(large.page_count(), u32::MAX);
    let missing = directory.path().join("out-of-bounds.pdf");
    assert!(matches!(
        extract_selection(&source, &large, &missing),
        Err(ExtractError::InvalidRange { pages: 5, .. })
    ));
    assert!(!missing.exists());
}

#[test]
#[ignore = "requires PDFium 8125; set DOCUFORGE_PDFIUM to its absolute library path"]
fn rasterizes_the_requested_page_and_exports_png_without_overwriting() {
    let directory = tempfile::tempdir().unwrap();
    let first = directory.path().join("first.pdf");
    let second = directory.path().join("second.pdf");
    let source = directory.path().join("source.pdf");
    let output = directory.path().join("page.png");
    fixture(&first, 250, b"1 0 0 rg 0 0 250 200 re f");
    fixture(&second, 400, b"0 1 0 rg 0 0 400 200 re f");
    docuforge_pdf::merge(&[first, second], &source).unwrap();

    let preview = docuforge_pdf::render_page(&source, 1).unwrap();
    assert_eq!(preview.total_pages, 2);
    let thumb = image::load_from_memory(&preview.thumbnail_png).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (132, 106));
    let first = image::load_from_memory(&preview.png).unwrap().to_rgb8();
    assert_eq!(
        *first.get_pixel(first.width() / 2, first.height() / 2),
        image::Rgb([255, 0, 0])
    );

    let command = || {
        Command::new(env!("CARGO_BIN_EXE_docuforge-render"))
            .args([&source, &output])
            .arg("2")
            .output()
            .unwrap()
    };
    let run = command();
    assert!(run.status.success(), "{:?}", run.stderr);
    let bytes = fs::read(&output).unwrap();
    let second = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_eq!(second.dimensions(), (1000, 500));
    assert_eq!(*second.get_pixel(500, 250), image::Rgb([0, 255, 0]));
    assert!(!command().status.success());
    assert_eq!(fs::read(output).unwrap(), bytes);
    assert!(matches!(
        docuforge_pdf::render_page(&source, 3),
        Err(docuforge_pdf::RenderError::PageOutOfBounds { page: 3, total: 2 })
    ));
}

#[test]
fn png_export_reports_missing_pdfium_without_creating_output() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    let output = directory.path().join("page.png");
    fixture(&source, 250, b"0 0 10 10 re f");

    let result = Command::new(env!("CARGO_BIN_EXE_docuforge-render"))
        .env("DOCUFORGE_PDFIUM", directory.path().join("missing-library"))
        .args([&source, &output])
        .arg("1")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("PDFium is unavailable"));
    assert!(!output.exists());
}

#[test]
#[ignore = "requires PDFium 8125; set DOCUFORGE_PDFIUM to its absolute library path"]
fn lossy_compression_preserves_page_bounds_and_rasterizes_content() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("large.pdf");
    let output = directory.path().join("lossy.pdf");
    let drawing = [
        b"0 1 0 rg\n".as_slice(),
        &b"0 0 250 200 re f\n".repeat(8192),
    ]
    .concat();
    fixture(&source, 250, &drawing);

    let run = Command::new(env!("CARGO_BIN_EXE_docuforge-compress"))
        .args([&source, &output])
        .args(["--lossy", "55"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{:?}", run.stderr);
    assert!(fs::metadata(&output).unwrap().len() < fs::metadata(&source).unwrap().len());
    let pdf = Document::load(&output).unwrap();
    let page = pdf.page_iter().next().unwrap();
    let bounds = pdf
        .get_dictionary(page)
        .unwrap()
        .get(b"MediaBox")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(bounds[2].as_float().unwrap(), 250.0);
    assert_eq!(bounds[3].as_float().unwrap(), 200.0);
    let preview = docuforge_pdf::render_page(&output, 1).unwrap();
    let pixels = image::load_from_memory(&preview.png).unwrap().to_rgb8();
    let green = pixels.get_pixel(pixels.width() / 2, pixels.height() / 2).0;
    assert!(green[1] > 230 && green[0] < 25 && green[2] < 25);
}

#[test]
#[ignore = "requires PDFium 8125; set DOCUFORGE_PDFIUM to its absolute library path"]
fn exports_all_pages_in_a_new_numbered_png_directory() {
    let directory = tempfile::tempdir().unwrap();
    let first = directory.path().join("first.pdf");
    let second = directory.path().join("second.pdf");
    let source = directory.path().join("source.pdf");
    fixture(&first, 250, b"1 0 0 rg 0 0 250 200 re f");
    fixture(&second, 400, b"0 0 1 rg 0 0 400 200 re f");
    docuforge_pdf::merge(&[first, second], &source).unwrap();

    let result = docuforge_pdf::export_all_pages_png(&source, directory.path()).unwrap();
    assert_eq!(result.pages, 2);
    for (name, expected) in [("page-001.png", [255, 0, 0]), ("page-002.png", [0, 0, 255])] {
        let image = image::open(result.directory.join(name)).unwrap().to_rgb8();
        assert_eq!(
            image.get_pixel(image.width() / 2, image.height() / 2).0,
            expected
        );
    }
    let retry = docuforge_pdf::export_all_pages_png(&source, directory.path()).unwrap();
    assert_ne!(retry.directory, result.directory);
    assert!(result.directory.join("page-001.png").exists());
}

#[test]
#[ignore = "requires PDFium 8125; set DOCUFORGE_PDFIUM to its absolute library path"]
fn exports_jpeg_from_cli_and_from_an_existing_preview() {
    use docuforge_pdf::PageImageFormat;

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.pdf");
    fixture(&source, 250, b"1 0 0 rg 0 0 250 200 re f");
    let output = directory.path().join("page.jpg");
    let run = Command::new(env!("CARGO_BIN_EXE_docuforge-render"))
        .args([&source, &output])
        .args(["1", "--jpeg"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{:?}", run.stderr);
    let preview = docuforge_pdf::render_page(&source, 1).unwrap();
    let snapshot = directory.path().join("snapshot.jpg");
    preview
        .save_image(1, &snapshot, PageImageFormat::Jpeg)
        .unwrap();

    for path in [output, snapshot] {
        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            image::guess_format(&bytes).unwrap(),
            image::ImageFormat::Jpeg
        );
        let raster = image::open(path).unwrap().to_rgb8();
        assert_eq!(raster.dimensions(), (1000, 800));
        let [red, green, blue] = raster.get_pixel(500, 400).0;
        assert!(red > 230 && green < 25 && blue < 25);
    }
    let result =
        docuforge_pdf::export_all_page_images(&source, directory.path(), PageImageFormat::Jpeg)
            .unwrap();
    assert!(result.directory.join("page-001.jpg").is_file());
}
