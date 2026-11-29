use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use base64::{Engine, engine::general_purpose::STANDARD};
use dioxus::prelude::*;
use docuforge_core::{
    JobQueue, PageImageFormat, PagePreview, PageSelection, start_pdf_image_batch,
    start_pdf_preview, start_pdf_selection, start_preview_image_export,
};
use rfd::AsyncFileDialog;

use super::choose_source_pdf;
use crate::components::common::{
    Glyph, Icon, JobFeedback, OutputStatus, ToolHero, receive_job, wait_for_job,
};

const MAX_VISUAL_PAGES: usize = 128;

struct Preview {
    rendered: Arc<PagePreview>,
    image: String,
    page: u32,
    total: u32,
}

#[component]
pub fn PreviewPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut preview = use_signal(|| None::<Preview>);
    let mut selected_pages = use_signal(BTreeMap::<u32, String>::new);
    let mut format = use_signal(|| PageImageFormat::Png);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let selected = source.read();
    let current = preview.read();
    let selected_thumbnails = selected_pages.read();

    let open_queue = queue.clone();
    let export_queue = queue.clone();
    let batch_queue = queue.clone();
    let selection_queue = queue.clone();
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

    let thumbnail_navigate = navigate.clone();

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
                                    selected_pages.write().clear();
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
                        label { class: "preview-format",
                            "Export format"
                            select {
                                value: format().extension(), disabled: busy(),
                                onchange: move |event| format.set(if event.value() == "jpg" { PageImageFormat::Jpeg } else { PageImageFormat::Png }),
                                option { value: "png", "PNG" }
                                option { value: "jpg", "JPEG" }
                            }
                        }
                        button {
                            r#type: "button", class: "button secondary",
                            disabled: busy(),
                            onclick: move |_| {
                                let queue = export_queue.clone();
                                async move {
                                    if *busy.peek() { return; }
                                    let Some((page, rendered)) = preview.peek().as_ref().map(|item| (item.page, Arc::clone(&item.rendered))) else { return };
                                    let encoding = *format.peek();
                                    let extension = encoding.extension();
                                    busy.set(true);
                                    if let Some(file) = AsyncFileDialog::new()
                                        .set_title("Save PDF page image")
                                        .set_file_name(format!("page-{page}.{extension}"))
                                        .add_filter("Page image", &[extension])
                                        .save_file().await
                                    {
                                        let output = file.path().to_owned();
                                        status.set(OutputStatus::Working("Queued"));
                                        let events = start_preview_image_export(&queue, rendered, page, output.clone(), encoding);
                                        let result = wait_for_job(events, status, "Writing page image…", |()| {
                                            format!("Saved page {page} to {}.", output.display())
                                        }).await;
                                        status.set(result);
                                    }
                                    busy.set(false);
                                }
                            },
                            "Save {format().label()}"
                        }
                        button {
                            r#type: "button", class: "button secondary",
                            disabled: busy(),
                            onclick: move |_| {
                                let queue = batch_queue.clone();
                                async move {
                                    if *busy.peek() { return; }
                                    let Some(path) = source.peek().clone() else { return; };
                                    busy.set(true);
                                    if let Some(folder) = AsyncFileDialog::new()
                                        .set_title("Choose the destination for page images")
                                        .pick_folder().await
                                    {
                                        status.set(OutputStatus::Working("Queued"));
                                        let events = start_pdf_image_batch(&queue, path, folder.path().to_owned(), *format.peek());
                                        let result = wait_for_job(events, status, "Exporting page images…", |result| {
                                            let unit = if result.pages == 1 { "image" } else { "images" };
                                            format!("Saved {} {unit} to {}.", result.pages, result.directory.display())
                                        }).await;
                                        status.set(result);
                                    }
                                    busy.set(false);
                                }
                            },
                            "Save all as {format().label()}"
                        }
                        button {
                            r#type: "button", class: "button secondary",
                            disabled: busy() || (!selected_thumbnails.contains_key(&current.page) && selected_thumbnails.len() >= MAX_VISUAL_PAGES),
                            aria_pressed: if selected_thumbnails.contains_key(&current.page) { "true" } else { "false" },
                            onclick: move |_| {
                                if *busy.peek() { return; }
                                let shown = preview.peek();
                                let Some(page) = shown.as_ref() else { return; };
                                let mut selection = selected_pages.write();
                                if selection.remove(&page.page).is_none() && selection.len() < MAX_VISUAL_PAGES {
                                    selection.insert(page.page, format!("data:image/png;base64,{}", STANDARD.encode(&page.rendered.thumbnail_png)));
                                }
                            },
                            if selected_thumbnails.contains_key(&current.page) { "Deselect page" } else { "Select page" }
                        }
                    }
                }
                if !selected_thumbnails.is_empty() {
                    div { class: "preview-selection",
                        div { class: "preview-controls",
                            span { "{selected_thumbnails.len()} selected" }
                            button {
                                r#type: "button", class: "button secondary",
                                disabled: busy(),
                                onclick: move |_| {
                                    let queue = selection_queue.clone();
                                    async move {
                                        if *busy.peek() { return; }
                                        let Some(path) = source.peek().clone() else { return; };
                                        let specification = selected_pages.peek().keys().map(u32::to_string).collect::<Vec<_>>().join(",");
                                        let Ok(selection) = specification.parse::<PageSelection>() else { return; };
                                        busy.set(true);
                                        if let Some(file) = AsyncFileDialog::new()
                                            .set_title("Save selected pages as PDF")
                                            .set_file_name("selected.pdf")
                                            .add_filter("PDF", &["pdf"])
                                            .save_file().await
                                        {
                                            let output = file.path().to_owned();
                                            status.set(OutputStatus::Working("Queued"));
                                            let events = start_pdf_selection(&queue, path, selection, output.clone());
                                            let result = wait_for_job(events, status, "Extracting selected pages…", |pages| {
                                                format!("Saved {pages} selected pages to {}.", output.display())
                                            }).await;
                                            status.set(result);
                                        }
                                        busy.set(false);
                                    }
                                },
                                "Save selected as PDF"
                            }
                        }
                        ul { class: "thumbnail-tray", aria_label: "Selected pages",
                            for (page, image) in selected_thumbnails.iter() {
                                li { key: "{page}",
                                    button {
                                        r#type: "button",
                                        class: "thumbnail",
                                        disabled: busy(),
                                        aria_label: "Preview selected page {page}",
                                        onclick: {
                                            let page = *page;
                                            let navigate = thumbnail_navigate.clone();
                                            move |_| navigate(page)
                                        },
                                        img { src: "{image}", alt: "" }
                                        span { "{page}" }
                                    }
                                }
                            }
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
                image: format!("data:image/png;base64,{}", STANDARD.encode(&result.png)),
                page,
                total: result.total_pages,
                rendered: Arc::new(result),
            })
        }
        Err(error) => {
            status.set(OutputStatus::Failed(error));
            None
        }
    }
}
