use std::fmt::Display;
mod compress;
mod extract;
mod preview;
mod split;
pub use compress::CompressPanel;
pub use extract::ExtractPanel;
pub use preview::PreviewPanel;
pub use split::SplitPanel;

use std::path::{Path, PathBuf};

use dioxus::prelude::*;
use docuforge_core::{JobEvents, JobQueue, start_pdf_merge};
use rfd::AsyncFileDialog;

use crate::components::common::{Glyph, Icon, JobFeedback, OutputStatus, ToolHero, wait_for_job};

#[component]
pub fn MergePanel() -> Element {
    let mut inputs = use_signal(Vec::<PathBuf>::new);
    let mut dialog_open = use_signal(|| false);
    let mut processing = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();

    let unavailable = dialog_open() || processing();
    let paths = inputs.read();
    let has_inputs = !paths.is_empty();
    let can_merge = paths.len() >= 2 && !unavailable;

    let count = paths.len();
    let file_count = if count == 1 {
        "1 PDF selected".to_owned()
    } else {
        format!("{count} PDFs selected")
    };
    let action_hint = if count < 2 {
        "Select at least two PDFs to continue."
    } else {
        "Pages follow the order shown in the file list."
    };
    let browse = move |_| async move {
        if *dialog_open.peek() || *processing.peek() {
            return;
        }
        dialog_open.set(true);
        let files = AsyncFileDialog::new()
            .set_title("Add source PDFs")
            .add_filter("PDF", &["pdf"])
            .pick_files()
            .await;
        if let Some(files) = files {
            inputs
                .write()
                .extend(files.into_iter().map(|file| file.path().to_owned()));
            status.set(OutputStatus::Idle);
        }
        dialog_open.set(false);
    };
    let save = move |_| {
        let queue = queue.clone();
        async move {
            if *dialog_open.peek() || *processing.peek() || inputs.peek().len() < 2 {
                return;
            }
            dialog_open.set(true);
            let destination = AsyncFileDialog::new()
                .set_title("Save merged PDF")
                .set_file_name("merged.pdf")
                .add_filter("PDF", &["pdf"])
                .save_file()
                .await;
            dialog_open.set(false);
            if let Some(file) = destination {
                let output = file.path().to_owned();
                let sources = inputs.peek().clone();
                processing.set(true);
                status.set(OutputStatus::Working("Queued"));
                let events = start_pdf_merge(&queue, sources, output.clone());
                let result = wait_for_output(events, &output, status, "Merging PDF pages…").await;
                status.set(result);
                processing.set(false);
            }
        }
    };

    rsx! {
        section { aria_labelledby: "merge-title",
            ToolHero {
                title_id: "merge-title",
                title: "Merge PDF",
                description: "Combine multiple PDFs into one document, in the order you choose.",
                glyph: Glyph::Merge,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "source-title",
                    div { class: "panel-heading",
                        div {
                            h2 { id: "source-title", "Source files" }
                            p { "{file_count}" }
                        }
                        if has_inputs {
                            div { class: "file-actions",
                                button {
                                    r#type: "button",
                                    class: "button text-button",
                                    disabled: unavailable,
                                    onclick: move |_| {
                                        inputs.write().clear();
                                        status.set(OutputStatus::Idle);
                                    },
                                    "Clear all"
                                }
                                button { r#type: "button", class: "button secondary", disabled: unavailable,
                                    onclick: browse,
                                    Icon { glyph: Glyph::Add }
                                    "Add PDFs"
                                }
                            }
                        }
                    }
                    if has_inputs {
                        SourceList { inputs, unavailable }
                    } else {
                        button {
                            r#type: "button",
                            class: "empty-files",
                            disabled: unavailable,
                            onclick: browse,
                            span { class: "empty-icon", Icon { glyph: Glyph::Add } }
                            strong { "Add PDFs" }
                            span { "Choose files from your device" }
                        }
                    }
                }
                section { class: "panel output-panel", aria_labelledby: "output-title",
                    span { class: "output-icon", aria_hidden: "true", Icon { glyph: Glyph::Merge } }
                    h2 { id: "output-title", "Merged document" }
                    p { "{action_hint}" }
                    button {
                        r#type: "button",
                        class: "button primary",
                        disabled: !can_merge,
                        onclick: save,
                        "Merge and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    JobFeedback { status }
                }
            }
        }
    }
}

#[component]
fn SourceList(mut inputs: Signal<Vec<PathBuf>>, unavailable: bool) -> Element {
    let paths = inputs.read();
    rsx! {
        ol { class: "merge-sources", role: "list",
            for (index, path) in paths.iter().enumerate() {
                li {
                    span { class: "row-number", aria_hidden: "true", "{index + 1}" }
                    span { class: "file-icon", Icon { glyph: Glyph::File } }
                    span { class: "source-name", title: "{path.display()}",
                        "{path.file_name().unwrap_or(path.as_os_str()).to_string_lossy()}"
                    }
                    div { class: "source-actions",
                        button {
                            r#type: "button",
                            class: "icon-button",
                            title: "Up",
                            aria_label: "Move source {index + 1} up",
                            disabled: unavailable || index == 0,
                            onclick: move |_| {
                                let mut sources = inputs.write();
                                if index > 0 && index < sources.len() {
                                    sources.swap(index, index - 1);
                                }
                            },
                            Icon { glyph: Glyph::Up }
                        }
                        button {
                            r#type: "button",
                            class: "icon-button",
                            title: "Down",
                            aria_label: "Move source {index + 1} down",
                            disabled: unavailable || index + 1 == paths.len(),
                            onclick: move |_| {
                                let mut sources = inputs.write();
                                if index + 1 < sources.len() {
                                    sources.swap(index, index + 1);
                                }
                            },
                            Icon { glyph: Glyph::Down }
                        }
                        button {
                            r#type: "button",
                            class: "icon-button",
                            title: "Remove",
                            aria_label: "Remove source {index + 1}",
                            disabled: unavailable,
                            onclick: move |_| {
                                let mut sources = inputs.write();
                                if index < sources.len() {
                                    sources.remove(index);
                                }
                            },
                            Icon { glyph: Glyph::Close }
                        }
                    }
                }
            }
        }
    }
}

async fn choose_source_pdf() -> Option<PathBuf> {
    AsyncFileDialog::new()
        .set_title("Choose a source PDF")
        .add_filter("PDF", &["pdf"])
        .pick_file()
        .await
        .map(|file| file.path().to_owned())
}

async fn wait_for_output(
    events: Result<JobEvents<Result<usize, impl Display>>, impl Display>,
    output: &Path,
    status: Signal<OutputStatus>,
    working_message: &'static str,
) -> OutputStatus {
    wait_for_job(events, status, working_message, |pages| {
        let unit = if pages == 1 { "page" } else { "pages" };
        format!("Saved {pages} {unit} to {}.", output.display())
    })
    .await
}
