use std::path::PathBuf;

use base64::{Engine, engine::general_purpose::STANDARD};
use dioxus::prelude::*;
use docuforge_core::{JobQueue, start_pdf_preview};

use super::{JobFeedback, OutputStatus, ToolHero, choose_source_pdf, receive_job};
use crate::components::common::{Glyph, Icon};

#[derive(Clone)]
struct Preview {
    image: String,
    page: u32,
    total: u32,
}

#[component]
pub fn PreviewPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut preview = use_signal(|| None::<Preview>);
    let mut busy = use_signal(|| false);
    let status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let selected = source.read();
    let current = preview.read();

    let open_queue = queue.clone();
    let navigate = move |page| {
        let queue = queue.clone();
        async move {
            if *busy.peek() {
                return;
            }
            let Some(path) = source.peek().clone() else {
                return;
            };
            busy.set(true);
            if let Some(result) = load_preview(&queue, path, page, status).await {
                preview.set(Some(result));
            }
            busy.set(false);
        }
    };

    rsx! {
        section { aria_labelledby: "preview-title",
            ToolHero {
                title_id: "preview-title",
                title: "Preview PDF",
                description: "Inspect a PDF one page at a time.",
                glyph: Glyph::Preview,
            }
            section { class: "panel preview-panel", aria_labelledby: "preview-source-title",
                div { class: "panel-heading",
                    div {
                        h2 { id: "preview-source-title", "Source file" }
                        if let Some(path) = selected.as_ref() {
                            p { class: "source-name", title: "{path.display()}",
                                "{path.file_name().unwrap_or(path.as_os_str()).to_string_lossy()}"
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| {
                            let queue = open_queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                busy.set(true);
                                if let Some(path) = choose_source_pdf().await {
                                    source.set(Some(path.clone()));
                                    preview.set(None);
                                    preview.set(load_preview(&queue, path, 1, status).await);
                                }
                                busy.set(false);
                            }
                        },
                        Icon { glyph: Glyph::File }
                        if selected.is_some() { "Change PDF" } else { "Choose PDF" }
                    }
                }
                if let Some(current) = current.as_ref() {
                    div { class: "preview-controls",
                        button {
                            r#type: "button", class: "button secondary",
                            disabled: busy() || current.page == 1,
                            onclick: {
                                let page = current.page.saturating_sub(1);
                                let navigate = navigate.clone();
                                move |_| navigate(page)
                            },
                            "Previous"
                        }
                        span { aria_live: "polite", "Page {current.page} of {current.total}" }
                        button {
                            r#type: "button", class: "button secondary",
                            disabled: busy() || current.page == current.total,
                            onclick: {
                                let page = current.page.saturating_add(1);
                                move |_| navigate(page)
                            },
                            "Next"
                        }
                    }
                }
                JobFeedback { status }
                if let Some(current) = current.as_ref() {
                    div { class: "preview-sheet",
                        img { src: "{current.image}", alt: "PDF page {current.page}" }
                    }
                }
            }
        }
    }
}

async fn load_preview(
    queue: &JobQueue,
    path: PathBuf,
    page: u32,
    mut status: Signal<OutputStatus>,
) -> Option<Preview> {
    status.set(OutputStatus::Working("Queued"));
    let events = start_pdf_preview(queue, path, page);
    match receive_job(events, status, "Rendering PDF page…").await {
        Ok(result) => {
            status.set(OutputStatus::Idle);
            Some(Preview {
                image: format!("data:image/png;base64,{}", STANDARD.encode(result.png)),
                page,
                total: result.total_pages,
            })
        }
        Err(error) => {
            status.set(OutputStatus::Failed(error));
            None
        }
    }
}
