use std::{fmt::Write as _, path::Path};

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::{DocumentError, read_text, write_text_pdf};

/// Convert Markdown into a searchable PDF with a text-oriented layout.
///
/// Lists, headings, paragraphs and code are rendered as text. Raw HTML is
/// omitted and link and image labels are kept without fetching resources.
pub fn markdown_to_pdf(input: &Path, output: &Path) -> Result<usize, DocumentError> {
    let source = read_text(input)?;
    let mut text = String::new();
    let mut lists = Vec::new();
    let mut heading = None;

    for event in Parser::new_ext(&source, Options::ENABLE_TASKLISTS) {
        match event {
            Event::Text(value) | Event::Code(value) => text.push_str(&value),
            Event::Start(Tag::Heading { .. }) => heading = Some(text.len()),
            Event::End(TagEnd::Heading(_)) => {
                let width = heading
                    .take()
                    .map_or(0, |start| text[start..].chars().count());
                text.push('\n');
                text.push_str(&"=".repeat(width.min(76)));
                text.push_str("\n\n");
            }
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                if lists.is_empty() {
                    text.push('\n');
                }
            }
            Event::Start(Tag::Item) => {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&"  ".repeat(lists.len().saturating_sub(1).min(8)));
                if let Some(Some(index)) = lists.last_mut() {
                    write!(text, "{index}. ").map_err(|_| DocumentError::PageLimit)?;
                    *index = index.saturating_add(1);
                } else {
                    text.push_str("- ");
                }
            }
            Event::End(TagEnd::Item) | Event::HardBreak => text.push('\n'),
            Event::SoftBreak => text.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::BlockQuote(_)) => {
                text.push_str("\n\n");
            }
            Event::Rule => text.push_str("\n----------------\n\n"),
            Event::TaskListMarker(checked) => text.push_str(if checked { "[x] " } else { "[ ] " }),
            _ => {}
        }
    }

    if text.trim().is_empty() {
        return Err(DocumentError::Input {
            path: input.to_path_buf(),
            reason: "Markdown contains no printable text".into(),
        });
    }
    write_text_pdf(&text, output)
}
