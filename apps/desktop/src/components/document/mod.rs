use std::path::PathBuf;

use dioxus::prelude::*;
use docuforge_core::{JobQueue, start_document_conversion};
use rfd::AsyncFileDialog;

use crate::components::common::{Glyph, Icon, JobFeedback, OutputStatus, ToolHero, wait_for_job};

#[component]
pub fn DocumentPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let input = source.read();

    rsx! {
        section { aria_labelledby: "document-title",
            ToolHero {
                title_id: "document-title",
                title: "Document to PDF",
                description: "Convert TXT, Markdown, DOC, DOCX, or ODT to PDF.",
                glyph: Glyph::File,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "document-source-title",
                    div { class: "panel-heading", h2 { id: "document-source-title", "Source document" } }
                    button {
                        r#type: "button", class: "button secondary", disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() { return; }
                            busy.set(true);
                            if let Some(file) = AsyncFileDialog::new().add_filter("Supported documents", &["txt", "md", "markdown", "doc", "docx", "odt"]).pick_file().await {
                                source.set(Some(file.path().to_owned()));
                                status.set(OutputStatus::Idle);
                            }
                            busy.set(false);
                        },
                        Icon { glyph: Glyph::File }
                        if input.is_some() { "Change document" } else { "Choose document" }
                    }
                    if let Some(file) = input.as_ref() {
                        p { class: "source-name", title: "{file.display()}",
                            "{file.file_name().unwrap_or(file.as_os_str()).to_string_lossy()}"
                        }
                    }
                }
                section { class: "panel output-panel", aria_labelledby: "document-output-title",
                    span { class: "output-icon", Icon { glyph: Glyph::File } }
                    h2 { id: "document-output-title", "PDF document" }
                    p { "Office documents require LibreOffice Writer." }
                    button {
                        r#type: "button", class: "button primary",
                        disabled: input.is_none() || busy(),
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                let Some(input) = source.peek().clone() else { return; };
                                busy.set(true);
                                if let Some(file) = AsyncFileDialog::new()
                                    .set_title("Save as PDF")
                                    .set_file_name("document.pdf")
                                    .add_filter("PDF", &["pdf"])
                                    .save_file().await
                                {
                                    let output = file.path().to_owned();
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_document_conversion(&queue, input, output.clone());
                                    let result = wait_for_job(events, status, "Creating PDF pages…", |pages| {
                                        let unit = if pages == 1 { "page" } else { "pages" };
                                        format!("Saved {pages} {unit} to {}.", output.display())
                                    }).await;
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Convert and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    JobFeedback { status }
                }
            }
        }
    }
}
