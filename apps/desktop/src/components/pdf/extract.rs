use std::{ops::RangeInclusive, path::PathBuf};

use dioxus::prelude::*;
use docuforge_core::{JobQueue, start_pdf_extract};
use rfd::AsyncFileDialog;

use super::{JobFeedback, OutputStatus, ToolHero, wait_for_output};
use crate::components::common::{Glyph, Icon};

#[component]
pub fn ExtractPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut first = use_signal(|| "1".to_owned());
    let mut last = use_signal(|| "1".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();

    let selection = page_range(&first.read(), &last.read());
    let path = source.read();
    let can_extract = path.is_some() && selection.is_some() && !busy();
    let hint = if selection.is_none() {
        "Enter positive whole numbers. The last page must be at least the first page."
    } else {
        "Page numbers start at 1 and both endpoints are included."
    };

    rsx! {
        section { aria_labelledby: "extract-title",
            ToolHero {
                title_id: "extract-title",
                title: "Extract PDF",
                description: "Save an inclusive range of pages from a PDF as a new document.",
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
                            if let Some(file) = AsyncFileDialog::new()
                                .set_title("Choose a source PDF")
                                .add_filter("PDF", &["pdf"])
                                .pick_file()
                                .await
                            {
                                source.set(Some(file.path().to_owned()));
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
                    div { class: "page-range",
                        label {
                            "First page"
                            input {
                                r#type: "number", min: "1", step: "1",
                                value: "{first}", disabled: busy(),
                                aria_describedby: "extract-range-help",
                                oninput: move |event| {
                                    first.set(event.value());
                                    status.set(OutputStatus::Idle);
                                }
                            }
                        }
                        label {
                            "Last page"
                            input {
                                r#type: "number", min: "1", step: "1",
                                value: "{last}", disabled: busy(),
                                aria_describedby: "extract-range-help",
                                oninput: move |event| {
                                    last.set(event.value());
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
                    if let Some(range) = selection {
                        p { "Pages {range.start()}–{range.end()}" }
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
                                let Some(range) = page_range(&first.peek(), &last.peek()) else { return };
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
                                    let events = start_pdf_extract(&queue, input, range, output.clone());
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

fn page_range(first: &str, last: &str) -> Option<RangeInclusive<u32>> {
    let first = first.parse::<u32>().ok()?;
    let last = last.parse::<u32>().ok()?;
    (first > 0 && last >= first).then_some(first..=last)
}
