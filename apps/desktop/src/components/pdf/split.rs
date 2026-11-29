use std::{num::NonZeroU32, path::PathBuf};

use dioxus::prelude::*;
use docuforge_core::{JobQueue, start_pdf_split};
use rfd::AsyncFileDialog;

use super::{JobFeedback, OutputStatus, ToolHero, wait_for_job};
use crate::components::common::{Glyph, Icon};

#[component]
pub fn SplitPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut size = use_signal(|| "1".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();

    let input = source.read();
    let valid_size = size.read().parse::<NonZeroU32>().is_ok();

    rsx! {
        section { aria_labelledby: "split-title",
            ToolHero {
                title_id: "split-title",
                title: "Split PDF",
                description: "Divide a PDF into consecutive files of a chosen size.",
                glyph: Glyph::Split,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "split-source-title",
                    div { class: "panel-heading", h2 { id: "split-source-title", "Source file" } }
                    button {
                        r#type: "button",
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() { return; }
                            busy.set(true);
                            if let Some(file) = AsyncFileDialog::new()
                                .set_title("Choose a source PDF")
                                .add_filter("PDF", &["pdf"])
                                .pick_file().await
                            {
                                source.set(Some(file.path().to_owned()));
                                status.set(OutputStatus::Idle);
                            }
                            busy.set(false);
                        },
                        Icon { glyph: Glyph::File }
                        if input.is_some() { "Change PDF" } else { "Choose PDF" }
                    }
                    if let Some(file) = input.as_ref() {
                        p { class: "source-name", title: "{file.display()}",
                            "{file.file_name().unwrap_or(file.as_os_str()).to_string_lossy()}"
                        }
                    }
                    div { class: "page-range",
                        label {
                            "Pages per file"
                            input {
                                r#type: "number", min: "1", step: "1",
                                value: "{size}", disabled: busy(),
                                aria_describedby: "split-size-help",
                                oninput: move |event| {
                                    size.set(event.value());
                                    status.set(OutputStatus::Idle);
                                }
                            }
                        }
                    }
                    p { id: "split-size-help",
                        if valid_size {
                            "The last file may contain fewer pages."
                        } else {
                            "Enter a positive whole number."
                        }
                    }
                }
                section { class: "panel output-panel", aria_labelledby: "split-output-title",
                    span { class: "output-icon", Icon { glyph: Glyph::Split } }
                    h2 { id: "split-output-title", "Split documents" }
                    p { "Files are saved in a new folder inside your chosen destination." }
                    button {
                        r#type: "button",
                        class: "button primary",
                        disabled: busy() || input.is_none() || !valid_size,
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                let Some(input) = source.peek().clone() else { return };
                                let Ok(size) = size.peek().parse::<NonZeroU32>() else { return };
                                busy.set(true);
                                if let Some(folder) = AsyncFileDialog::new()
                                    .set_title("Choose the destination for split PDFs")
                                    .pick_folder().await
                                {
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_pdf_split(&queue, input, size, folder.path().to_owned());
                                    let result = wait_for_job(events, status, "Splitting PDF pages…", |output| {
                                        let unit = if output.parts == 1 { "file" } else { "files" };
                                        format!("Saved {} PDF {unit} to {}.", output.parts, output.directory.display())
                                    }).await;
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Split and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    JobFeedback { status }
                }
            }
        }
    }
}
