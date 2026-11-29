//! Local document conversion.

mod markdown;
mod office;
pub use markdown::markdown_to_pdf;
pub use office::office_to_pdf;

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use lopdf::{
    Document, Object, ObjectId, Stream, StringFormat,
    content::{Content, Operation},
    dictionary,
};
use tempfile::NamedTempFile;
use ttf_parser::Face;

const TEXT_LIMIT: u64 = 1024 * 1024;
const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
const FONT_NOTICE: &str = include_str!("../assets/DejaVu-License.txt");
const COLUMNS: usize = 76;
const LINES_PER_PAGE: usize = 50;
const MAX_PAGES: usize = 200;

/// A failure during local document conversion.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// Source validation or reading failed.
    #[error("cannot read document {path:?}: {reason}")]
    Input {
        /// Source path.
        path: PathBuf,
        /// Reason the input is unsupported.
        reason: String,
    },
    /// The embedded font has no glyph for a source character.
    #[error("the embedded font does not support character U+{0:04X}")]
    MissingGlyph(u32),
    /// The PDF would exceed the permitted page count.
    #[error("the document would exceed {MAX_PAGES} pages")]
    PageLimit,
    /// The embedded font could not be read.
    #[error("cannot load the embedded font")]
    Font,
    /// LibreOffice could not start or convert the document.
    #[error("LibreOffice conversion failed: {0}")]
    Office(String),
    /// A PDF object could not be encoded.
    #[error("cannot encode PDF: {0}")]
    Pdf(#[from] lopdf::Error),
    /// The destination could not be written.
    #[error("cannot write {path:?}: {source}")]
    Output {
        /// Destination path.
        path: PathBuf,
        /// Underlying filesystem error.
        source: io::Error,
    },
}

/// Convert nonempty UTF-8 plain text into a paginated PDF.
///
/// A local embedded font provides searchable text. Unsupported glyphs produce
/// an error. Tabs are expanded to four spaces and long lines are wrapped.
pub fn text_to_pdf(input: &Path, output: &Path) -> Result<usize, DocumentError> {
    let text = read_text(input)?;
    write_text_pdf(&text, output)
}

/// Convert TXT, Markdown, DOC, DOCX, or ODT after validating the file contents.
pub fn convert_document(input: &Path, output: &Path) -> Result<usize, DocumentError> {
    let extension = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "txt" => text_to_pdf(input, output),
        "md" | "markdown" => markdown_to_pdf(input, output),
        "doc" | "docx" | "odt" => office_to_pdf(input, output),
        _ => Err(DocumentError::Input {
            path: input.to_path_buf(),
            reason: "choose a TXT, Markdown, DOC, DOCX, or ODT document".into(),
        }),
    }
}

fn read_text(input: &Path) -> Result<String, DocumentError> {
    let invalid = |reason| DocumentError::Input {
        path: input.to_path_buf(),
        reason,
    };
    let io_error = |error: io::Error| invalid(error.to_string());
    let metadata = fs::symlink_metadata(input).map_err(io_error)?;
    if !metadata.is_file() || metadata.len() > TEXT_LIMIT {
        return Err(invalid(
            "expected a regular UTF-8 text file up to 1 MiB".into(),
        ));
    }
    let mut bytes = Vec::new();
    File::open(input)
        .map_err(io_error)?
        .take(TEXT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() as u64 > TEXT_LIMIT {
        return Err(invalid("text exceeds 1 MiB".into()));
    }
    let mut text = String::from_utf8(bytes).map_err(|error| invalid(error.to_string()))?;
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    if text.trim().is_empty()
        || text
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        return Err(invalid(
            "expected nonempty text with printable characters".into(),
        ));
    }
    Ok(text)
}

fn write_text_pdf(text: &str, output: &Path) -> Result<usize, DocumentError> {
    let text = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    let face = Face::parse(FONT, 0).map_err(|_| DocumentError::Font)?;
    let mut characters = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut encoded = Vec::new();
        for ch in line.chars() {
            if encoded.len() == COLUMNS * 2 {
                lines.push(std::mem::take(&mut encoded));
            }
            let next_cid = (characters.len() + 1) as u16;
            let glyph = face
                .glyph_index(ch)
                .ok_or(DocumentError::MissingGlyph(u32::from(ch)))?;
            let &mut (cid, _) = characters.entry(ch).or_insert((next_cid, glyph.0));
            encoded.extend_from_slice(&cid.to_be_bytes());
        }
        lines.push(encoded);
        if lines.len() > LINES_PER_PAGE * MAX_PAGES {
            return Err(DocumentError::PageLimit);
        }
    }
    if lines.is_empty() {
        lines.push(Vec::new());
    }

    let mut pdf = Document::with_version("1.7");
    let font = embed_font(&mut pdf, &face, &characters)?;
    let pages = pdf.new_object_id();
    let mut children = Vec::new();
    for group in lines.chunks(LINES_PER_PAGE) {
        let mut operations = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F0".to_vec()), 11.into()]),
            Operation::new("TL", vec![15.into()]),
            Operation::new("Td", vec![43.into(), 790.into()]),
        ];
        for line in group {
            operations.push(Operation::new(
                "Tj",
                vec![Object::String(line.clone(), StringFormat::Hexadecimal)],
            ));
            operations.push(Operation::new("T*", vec![]));
        }
        operations.push(Operation::new("ET", vec![]));
        let stream = pdf.add_object(Stream::new(
            dictionary! {},
            Content { operations }.encode()?,
        ));
        let page = pdf
            .add_object(dictionary! { "Type" => "Page", "Parent" => pages, "Contents" => stream });
        children.push(Object::Reference(page));
    }
    let count = children.len();
    pdf.set_object(
        pages,
        dictionary! {
            "Type" => "Pages", "Kids" => children, "Count" => count as i64,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F0" => font } },
        },
    );
    let root = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    pdf.trailer.set("Root", root);
    let info = pdf.add_object(dictionary! { "Subject" => Object::string_literal(FONT_NOTICE) });
    pdf.trailer.set("Info", info);
    pdf.compress();
    publish_pdf(output, |file| pdf.save_to(file))?;
    Ok(count)
}

fn embed_font(
    pdf: &mut Document,
    face: &Face<'_>,
    characters: &std::collections::BTreeMap<char, (u16, u16)>,
) -> Result<ObjectId, DocumentError> {
    let scale = |value: i16| i64::from(value) * 1000 / i64::from(face.units_per_em());
    let bounds = face.global_bounding_box();
    let font_file = pdf.add_object(Stream::new(
        dictionary! { "Length1" => FONT.len() as i64 },
        FONT.to_vec(),
    ));
    let descriptor = pdf.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "DejaVuSansMono", "Flags" => 33,
        "FontBBox" => vec![scale(bounds.x_min).into(), scale(bounds.y_min).into(), scale(bounds.x_max).into(), scale(bounds.y_max).into()],
        "Ascent" => scale(face.ascender()), "Descent" => scale(face.descender()),
        "CapHeight" => scale(face.capital_height().unwrap_or(face.ascender())),
        "ItalicAngle" => 0, "StemV" => 80, "FontFile2" => font_file,
    });
    let mut glyph_map = vec![0; (characters.len() + 1) * 2];
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /DocuForgeText def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = characters.iter().collect();
    for block in entries.chunks(100) {
        writeln!(cmap, "{} beginbfchar", block.len()).map_err(|_| DocumentError::Font)?;
        for &(character, &(cid, glyph)) in block {
            let start = usize::from(cid) * 2;
            glyph_map[start..start + 2].copy_from_slice(&glyph.to_be_bytes());
            write!(cmap, "<{cid:04X}> <").map_err(|_| DocumentError::Font)?;
            for unit in character.encode_utf16(&mut [0; 2]) {
                write!(cmap, "{unit:04X}").map_err(|_| DocumentError::Font)?;
            }
            cmap.push_str(">\n");
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    let map = pdf.add_object(Stream::new(dictionary! {}, glyph_map));
    let unicode = pdf.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
    let cid_font = pdf.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "DejaVuSansMono",
        "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
        "FontDescriptor" => descriptor, "CIDToGIDMap" => map, "DW" => 602,
    });
    Ok(pdf.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "DejaVuSansMono",
        "Encoding" => "Identity-H", "DescendantFonts" => vec![Object::Reference(cid_font)], "ToUnicode" => unicode,
    }))
}

fn publish_pdf(
    output: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<(), DocumentError> {
    let fail = |source| DocumentError::Output {
        path: output.to_path_buf(),
        source,
    };
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = NamedTempFile::new_in(parent).map_err(fail)?;
    write(temp.as_file_mut()).map_err(fail)?;
    temp.as_file().sync_all().map_err(fail)?;
    temp.persist_noclobber(output)
        .map_err(|error| fail(error.error))?;
    Ok(())
}
