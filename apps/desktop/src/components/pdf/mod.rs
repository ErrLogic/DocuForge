mod compress;
mod extract;
mod preview;
mod split;
pub use compress::CompressPanel;
pub use extract::ExtractPanel;
pub use preview::PreviewPanel;
pub use split::SplitPanel;

use std::{
    fmt::Display,
    path::{Path, PathBuf},
};

use dioxus::prelude::*;
use docuforge_core::{JobEvent, JobEvents, JobQueue, start_pdf_merge};
use rfd::AsyncFileDialog;

use crate::components::common::{Glyph, Icon};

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

#[component]
fn ToolHero(
    title_id: &'static str,
    title: &'static str,
    description: &'static str,
    glyph: Glyph,
) -> Element {
    rsx! {
        div { class: "hero",
            div { class: "hero-content",
                h1 { id: title_id, "{title}" }
                p { "{description}" }
            }
            div { class: "hero-art", aria_hidden: "true",
                span { class: "art-sheet art-sheet-back" }
                span { class: "art-sheet art-sheet-front", Icon { glyph: Glyph::File } }
                span { class: "art-merge", Icon { glyph } }
            }
        }
    }
}

#[component]
fn JobFeedback(status: Signal<OutputStatus>) -> Element {
    let status = status.read();
    rsx! {
        div { class: "job-status", "data-state": status.tone(), role: "status",
            if matches!(*status, OutputStatus::Working(_)) {
                span { class: "spinner", aria_hidden: "true" }
            }
            if !status.message().is_empty() {
                span { "{status.message()}" }
            }
        }
    }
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

async fn wait_for_job<T>(
    events: Result<JobEvents<Result<T, impl Display>>, impl Display>,
    status: Signal<OutputStatus>,
    working_message: &'static str,
    saved_message: impl FnOnce(T) -> String,
) -> OutputStatus {
    match receive_job(events, status, working_message).await {
        Ok(result) => OutputStatus::Saved(saved_message(result)),
        Err(error) => OutputStatus::Failed(error),
    }
}

async fn receive_job<T>(
    events: Result<JobEvents<Result<T, impl Display>>, impl Display>,
    mut status: Signal<OutputStatus>,
    working_message: &'static str,
) -> Result<T, String> {
    let mut events = events.map_err(|error| format!("Could not start. {error}"))?;
    while let Some(event) = events.recv().await {
        match event {
            JobEvent::Processing => status.set(OutputStatus::Working(working_message)),
            JobEvent::Finished(Ok(result)) => return result.map_err(|error| error.to_string()),
            JobEvent::Finished(Err(error)) => return Err(error.to_string()),
        }
    }
    Err("The job ended without a result.".into())
}

#[derive(Default)]
enum OutputStatus {
    #[default]
    Idle,
    Working(&'static str),
    Saved(String),
    Failed(String),
}

impl OutputStatus {
    fn tone(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working(_) => "working",
            Self::Saved(_) => "success",
            Self::Failed(_) => "error",
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Idle => "",
            Self::Working(message) => message,
            Self::Saved(message) | Self::Failed(message) => message,
        }
    }
}
