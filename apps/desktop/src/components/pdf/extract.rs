use std::path::PathBuf;

use dioxus::prelude::*;
use docuforge_core::{JobQueue, PageSelection, start_pdf_selection};
use rfd::AsyncFileDialog;

use super::{choose_source_pdf, wait_for_output};
use crate::components::common::{Glyph, Icon, JobFeedback, OutputStatus, ToolHero};

#[component]
pub fn ExtractPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut pages = use_signal(|| "1".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();

    let selection = pages.read().parse::<PageSelection>();
    let selected_count = selection.as_ref().ok().map(PageSelection::page_count);
    let path = source.read();
    let can_extract = path.is_some() && selection.is_ok() && !busy();
    let hint = match &selection {
        Ok(_) => "Use commas between pages or ranges, for example 1,3-5,8.".to_owned(),
        Err(error) => error.to_string(),
    };

    rsx! {
        section { aria_labelledby: "extract-title",
            ToolHero {
                title_id: "extract-title",
                title: "Extract PDF",
                description: "Save selected pages from a PDF as a new document.",
                glyph: Glyph::Extract,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "extract-source-title",
                    div { class: "panel-heading",
                        h2 { id: "extract-source-title", "Source file" }
                    }
                    button {
                        r#type: "button",
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() {
                                return;
                            }
                            busy.set(true);
                            if let Some(path) = choose_source_pdf().await {
                                source.set(Some(path));
                                status.set(OutputStatus::Idle);
                            }
                            busy.set(false);
                        },
                        Icon { glyph: Glyph::File }
                        if path.is_some() { "Change PDF" } else { "Choose PDF" }
                    }
                    if let Some(file) = path.as_ref() {
                        p { class: "source-name", title: "{file.display()}",
                            "{file.file_name().unwrap_or(file.as_os_str()).to_string_lossy()}"
                        }
                    }
                    div { class: "page-range page-selection",
                        label {
                            "Pages to extract"
                            input {
                                r#type: "text",
                                value: "{pages}", disabled: busy(),
                                aria_invalid: if selection.is_err() { "true" } else { "false" },
                                aria_describedby: "extract-range-help",
                                oninput: move |event| {
                                    pages.set(event.value());
                                    status.set(OutputStatus::Idle);
                                }
                            }
                        }
                    }
                    p { id: "extract-range-help", "{hint}" }
                }
                section { class: "panel output-panel", aria_labelledby: "extract-output-title",
                    span { class: "output-icon", Icon { glyph: Glyph::Extract } }
                    h2 { id: "extract-output-title", "Extracted document" }
                    if let Some(count) = selected_count {
                        p { "{count} selected. Pages keep their source order." }
                    }
                    button {
                        r#type: "button",
                        class: "button primary",
                        disabled: !can_extract,
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() {
                                    return;
                                }
                                let Some(input) = source.peek().clone() else { return };
                                let Ok(selection) = pages.peek().parse::<PageSelection>() else { return };
                                busy.set(true);
                                if let Some(file) = AsyncFileDialog::new()
                                    .set_title("Save extracted pages")
                                    .set_file_name("extracted.pdf")
                                    .add_filter("PDF", &["pdf"])
                                    .save_file()
                                    .await
                                {
                                    let output = file.path().to_owned();
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_pdf_selection(&queue, input, selection, output.clone());
                                    let result = wait_for_output(events, &output, status, "Extracting PDF pages…").await;
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Extract and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    JobFeedback { status }
                }
            }
        }
    }
}
