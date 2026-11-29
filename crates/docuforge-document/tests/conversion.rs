use std::{fs, process::Command};

#[test]
fn converts_utf8_text_to_searchable_pdf_with_multiple_pages() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("notes.txt");
    let output = directory.path().join("notes.pdf");
    let text = format!("Résumé – Καλημέρα\n{}Last page\n", "line\n".repeat(63));
    fs::write(&source, &text).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_docuforge-document-to-pdf"))
        .args([&source, &output])
        .output()
        .unwrap();
    assert!(run.status.success(), "{:?}", run.stderr);
    let pdf = lopdf::Document::load(output).unwrap();
    assert_eq!(pdf.page_iter().count(), 2);
    assert!(
        pdf.extract_text(&[1])
            .unwrap()
            .contains("Résumé – Καλημέρα")
    );
    assert!(pdf.extract_text(&[2]).unwrap().contains("Last page"));
    assert!(docuforge_document::text_to_pdf(&source, &source).is_err());
    assert_eq!(fs::read_to_string(source).unwrap(), text);
}

#[test]
fn rejects_unusable_text_without_publishing() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("notes.txt");
    let output = directory.path().join("notes.pdf");
    for content in [b"".as_slice(), b"\xff\xff", b"text\x00binary"] {
        fs::write(&source, content).unwrap();
        assert!(docuforge_document::text_to_pdf(&source, &output).is_err());
        assert!(!output.exists());
    }
}

#[test]
fn converts_markdown_structure_without_including_remote_addresses_or_html() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("notes.md");
    let output = directory.path().join("notes.pdf");
    fs::write(
        &input,
        "# Meeting notes\n\nRead [the guide](https://example.invalid/file).\n\n1. First item\n2. Second item\n\n```\ncode_sample()\n```\n\n<div>hidden HTML</div>\n",
    ).unwrap();
    docuforge_document::convert_document(&input, &output).unwrap();
    let pdf = lopdf::Document::load(output).unwrap();
    let text = pdf.extract_text(&[1]).unwrap();
    assert!(text.contains("Meeting notes"));
    assert!(text.contains("the guide"));
    assert!(text.contains("1. First item"));
    assert!(text.contains("2. Second item"));
    assert!(text.contains("code_sample()"));
    assert!(!text.contains("example.invalid"));
    assert!(!text.contains("hidden HTML"));
}

fn make_odt(path: &std::path::Path) {
    use std::io::Write;

    let mut package = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let plain =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, value) in [
        ("mimetype", "application/vnd.oasis.opendocument.text"),
        (
            "content.xml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3">
 <office:body><office:text><text:p>Local conversion fixture</text:p></office:text></office:body>
</office:document-content>"#,
        ),
        (
            "META-INF/manifest.xml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3">
 <manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text" manifest:version="1.3"/>
 <manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
</manifest:manifest>"#,
        ),
    ] {
        package.start_file(name, plain).unwrap();
        package.write_all(value.as_bytes()).unwrap();
    }
    package.finish().unwrap();
}

#[test]
fn validates_type_and_reports_missing_libreoffice_without_output() {
    let directory = tempfile::tempdir().unwrap();
    let bad = directory.path().join("bad.docx");
    let source = directory.path().join("notes.odt");
    let output = directory.path().join("notes.pdf");
    make_odt(&source);
    fs::copy(&source, &bad).unwrap();
    assert!(matches!(
        docuforge_document::office_to_pdf(&bad, &output),
        Err(docuforge_document::DocumentError::Input { .. })
    ));
    let result = Command::new(env!("CARGO_BIN_EXE_docuforge-document-to-pdf"))
        .env("DOCUFORGE_LIBREOFFICE", directory.path().join("missing"))
        .args([&source, &output])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("install LibreOffice Writer"));
    assert!(!output.exists());
}

#[test]
#[ignore = "requires LibreOffice Writer; set DOCUFORGE_LIBREOFFICE to its executable"]
fn converts_office_documents_using_libreoffice_writer() {
    use url::Url;

    let executable = std::env::var_os("DOCUFORGE_LIBREOFFICE").unwrap();
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("notes.odt");
    make_odt(&source);
    let profile = Url::from_directory_path(directory.path().join("fixture-profile")).unwrap();
    for format in ["docx", "doc"] {
        let result = Command::new(&executable)
            .arg(format!("-env:UserInstallation={profile}"))
            .args(["--headless", "--convert-to", format, "--outdir"])
            .arg(directory.path())
            .arg(&source)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.stderr);
        assert!(
            source.with_extension(format).is_file(),
            "{:?}",
            result.stderr
        );
    }
    for format in ["odt", "docx", "doc"] {
        let output = directory.path().join(format!("{format}.pdf"));
        let count =
            docuforge_document::office_to_pdf(&source.with_extension(format), &output).unwrap();
        assert_eq!(count, 1);
        let pdf = lopdf::Document::load(output).unwrap();
        assert!(
            pdf.extract_text(&[1])
                .unwrap()
                .contains("Local conversion fixture")
        );
    }
}
