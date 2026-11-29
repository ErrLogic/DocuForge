use std::path::PathBuf;

use dioxus::prelude::*;
use docuforge_core::{
    INPUT_EXTENSIONS, ImageConversion, ImageFormat, ImageMetadata, JobQueue, start_image_batch,
    start_image_conversion, start_image_inspection, start_images_to_pdf,
};
use rfd::AsyncFileDialog;

use crate::components::common::{
    Glyph, Icon, JobFeedback, OutputStatus, SourceList, ToolHero, receive_job, wait_for_job,
};

#[component]
pub fn ConvertPanel() -> Element {
    let mut sources = use_signal(Vec::<PathBuf>::new);
    let mut metadata = use_signal(|| None::<ImageMetadata>);
    let mut report = use_signal(Vec::<String>::new);
    let mut format = use_signal(|| ImageFormat::Png);
    let mut resize = use_signal(|| false);
    let mut width = use_signal(|| "1920".to_owned());
    let mut height = use_signal(|| "1080".to_owned());
    let mut quality = use_signal(|| "85".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let info_queue = queue.clone();
    let pdf_queue = queue.clone();
    let files = sources.read();
    let batch = files.len() > 1;

    let settings = move || {
        let size = if *resize.peek() {
            Some((width.peek().parse().ok()?, height.peek().parse().ok()?))
        } else {
            None
        };
        let format = *format.peek();
        let jpeg_quality = if format == ImageFormat::Jpeg {
            quality
                .peek()
                .parse()
                .ok()
                .filter(|value| (1..=100).contains(value))?
        } else {
            85
        };
        Some(ImageConversion {
            format,
            size,
            jpeg_quality,
        })
    };
    let ready = {
        // Track form fields so button eligibility updates while the user types.
        let _fields = (
            resize.read(),
            width.read(),
            height.read(),
            format.read(),
            quality.read(),
        );
        !files.is_empty() && settings().is_some() && !busy()
    };

    rsx! {
        section { aria_labelledby: "image-convert-title",
            ToolHero {
                title_id: "image-convert-title",
                title: "Convert Image",
                description: "Convert PNG, JPEG, WebP, BMP, and GIF images.",
                glyph: Glyph::Image,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "image-source-title",
                    div { class: "panel-heading", h2 { id: "image-source-title", "Source images" } }
                    button {
                        r#type: "button", class: "button secondary", disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() { return; }
                            busy.set(true);
                            if let Some(files) = AsyncFileDialog::new().add_filter("Images", INPUT_EXTENSIONS).pick_files().await {
                                if files.len() <= 64 {
                                    metadata.set(None);
                                    sources.set(files.into_iter().map(|file| file.path().to_owned()).collect());
                                    status.set(OutputStatus::Idle);
                                } else {
                                    status.set(OutputStatus::Failed("Select at most 64 images.".into()));
                                }
                                report.write().clear();
                            }
                            busy.set(false);
                        },
                        Icon { glyph: Glyph::Image }
                        if files.is_empty() { "Choose images" } else { "Change images" }
                    }
                    if batch {
                        p { "{files.len()} images selected" }
                        SourceList { inputs: sources, unavailable: busy() }
                    } else if let Some(file) = files.first() {
                        p { class: "source-name", title: "{file.display()}",
                            "{file.file_name().unwrap_or(file.as_os_str()).to_string_lossy()}"
                        }
                    }
                    if files.len() == 1 {
                        button {
                            r#type: "button", class: "button text-button",
                            disabled: busy(),
                            onclick: move |_| {
                                let queue = info_queue.clone();
                                async move {
                                    if *busy.peek() { return; }
                                    let Some(input) = sources.peek().first().cloned() else { return; };
                                    busy.set(true);
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_image_inspection(&queue, input);
                                    match receive_job(events, status, "Reading image metadata…").await {
                                        Ok(result) => {
                                            metadata.set(Some(result));
                                            status.set(OutputStatus::Idle);
                                        },
                                        Err(error) => status.set(OutputStatus::Failed(error)),
                                    }
                                    busy.set(false);
                                }
                            },
                            "Inspect metadata"
                        }
                        if let Some(info) = metadata.read().as_ref() {
                            dl { class: "image-details",
                                dt { "Format" } dd { "{info.format:?}" }
                                dt { "Dimensions" } dd { "{info.dimensions.width} × {info.dimensions.height}" }
                                dt { "File size" } dd { "{info.bytes} bytes" }
                                dt { "Alpha channel" } dd { if info.has_alpha { "Present" } else { "None" } }
                                dt { "EXIF metadata" } dd { if info.has_exif { "Present" } else { "None" } }
                                dt { "Orientation" } dd { "{info.orientation}" }
                                dt { "ICC profile" } dd { if info.has_icc { "Present" } else { "None" } }
                            }
                        }
                    }
                    div { class: "page-range",
                        label {
                            "Format"
                            select {
                                value: format().extension(), disabled: busy(),
                                onchange: move |event| {
                                    if let Ok(selected) = event.value().parse::<ImageFormat>() {
                                        format.set(selected);
                                    }
                                    status.set(OutputStatus::Idle);
                                },
                                option { value: "png", "PNG" }
                                option { value: "jpg", "JPEG" }
                                option { value: "webp", "WebP" }
                                option { value: "bmp", "BMP" }
                                option { value: "gif", "GIF" }
                            }
                        }
                        if format() == ImageFormat::Jpeg {
                            label {
                                "JPEG quality"
                                input {
                                    r#type: "number", min: "1", max: "100", step: "1",
                                    value: "{quality}", disabled: busy(),
                                    oninput: move |event| quality.set(event.value())
                                }
                            }
                        }
                    }
                    label { class: "check-setting",
                        input {
                            r#type: "checkbox", checked: resize(), disabled: busy(),
                            onchange: move |event| resize.set(event.checked()),
                        }
                        "Resize to fit"
                    }
                    if resize() {
                        div { class: "page-range",
                            label {
                                "Maximum width"
                                input {
                                    r#type: "number", min: "1", max: "16384", step: "1",
                                    value: "{width}", disabled: busy(),
                                    oninput: move |event| width.set(event.value()),
                                }
                            }
                            label {
                                "Maximum height"
                                input {
                                    r#type: "number", min: "1", max: "16384", step: "1",
                                    value: "{height}", disabled: busy(),
                                    oninput: move |event| height.set(event.value()),
                                }
                            }
                        }
                    }
                }
                section { class: "panel output-panel", aria_labelledby: "image-output-title",
                    span { class: "output-icon", Icon { glyph: Glyph::Image } }
                    h2 { id: "image-output-title", if batch { "Converted images" } else { "Converted image" } }
                    if batch {
                        p { "Converted files are saved in a new folder." }
                    }
                    if matches!(format(), ImageFormat::Jpeg | ImageFormat::Bmp) {
                        p { "Transparent pixels are composited onto white." }
                    } else if format() == ImageFormat::Gif {
                        p { "GIF uses one frame and a limited color palette." }
                    }
                    button {
                        r#type: "button", class: "button primary", disabled: !ready,
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                let inputs = sources.peek().clone();
                                let Some(input) = inputs.first().cloned() else { return };
                                let Some(settings) = settings() else { return };
                                let extension = settings.format.extension();
                                busy.set(true);
                                if inputs.len() > 1 {
                                    if let Some(folder) = AsyncFileDialog::new().set_title("Choose the destination for converted images").pick_folder().await {
                                        report.write().clear();
                                        status.set(OutputStatus::Working("Queued"));
                                        let events = start_image_batch(&queue, inputs, folder.path().to_owned(), settings);
                                        match receive_job(events, status, "Converting images…").await {
                                            Ok(result) => {
                                                let lines = result.items.into_iter().map(|item| {
                                                    let input = item.input.file_name().unwrap_or(item.input.as_os_str()).to_string_lossy();
                                                    match item.result {
                                                        Ok((name, _)) => format!("{input} → {name}"),
                                                        Err(error) => format!("{input}: {error}"),
                                                    }
                                                }).collect();
                                                report.set(lines);
                                                status.set(match result.directory {
                                                    Some(folder) => OutputStatus::Saved(format!("Converted files saved to {}.", folder.display())),
                                                    None => OutputStatus::Failed("None of the selected images could be converted.".into()),
                                                });
                                            }
                                            Err(error) => status.set(OutputStatus::Failed(error)),
                                        }
                                    }
                                } else if let Some(file) = AsyncFileDialog::new()
                                    .set_title("Save converted image")
                                    .set_file_name(format!("converted.{extension}"))
                                    .add_filter("Converted image", &[extension])
                                    .save_file().await
                                {
                                    let output = file.path().to_owned();
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_image_conversion(&queue, input, output.clone(), settings);
                                    let result = wait_for_job(events, status, "Converting image…", |result| {
                                        format!("Saved {} × {} pixels to {}.", result.width, result.height, output.display())
                                    }).await;
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Convert and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    button {
                        r#type: "button", class: "button secondary image-pdf-button",
                        disabled: busy() || files.is_empty(),
                        onclick: move |_| {
                            let queue = pdf_queue.clone();
                            async move {
                                if *busy.peek() || sources.peek().is_empty() { return; }
                                let inputs = sources.peek().clone();
                                busy.set(true);
                                if let Some(file) = AsyncFileDialog::new()
                                    .set_title("Save images as PDF")
                                    .set_file_name("images.pdf")
                                    .add_filter("PDF", &["pdf"])
                                    .save_file().await
                                {
                                    let output = file.path().to_owned();
                                    report.write().clear();
                                    status.set(OutputStatus::Working("Queued"));
                                    let events = start_images_to_pdf(&queue, inputs, output.clone());
                                    let result = wait_for_job(events, status, "Creating PDF pages…", |pages| {
                                        let unit = if pages == 1 { "page" } else { "pages" };
                                        format!("Saved {pages} {unit} to {}.", output.display())
                                    }).await;
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Save images as PDF"
                    }
                    JobFeedback { status }
                    if !report.read().is_empty() {
                        ul { class: "batch-report",
                            for line in report.read().iter() {
                                li { "{line}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
