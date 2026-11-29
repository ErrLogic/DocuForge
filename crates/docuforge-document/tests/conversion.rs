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
