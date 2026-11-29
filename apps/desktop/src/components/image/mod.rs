use std::path::PathBuf;

use dioxus::prelude::*;
use docuforge_core::{ImageConversion, ImageFormat, JobQueue, start_image_conversion};
use rfd::AsyncFileDialog;

use crate::components::common::{Glyph, Icon, JobFeedback, OutputStatus, ToolHero, wait_for_job};

#[component]
pub fn ConvertPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut format = use_signal(|| ImageFormat::Png);
    let mut resize = use_signal(|| false);
    let mut width = use_signal(|| "1920".to_owned());
    let mut height = use_signal(|| "1080".to_owned());
    let mut quality = use_signal(|| "85".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let path = source.read();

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
        path.is_some() && settings().is_some() && !busy()
    };

    rsx! {
        section { aria_labelledby: "image-convert-title",
            ToolHero {
                title_id: "image-convert-title",
                title: "Convert Image",
                description: "Convert PNG and JPEG images, with optional resizing.",
                glyph: Glyph::Image,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "image-source-title",
                    div { class: "panel-heading", h2 { id: "image-source-title", "Source image" } }
                    button {
                        r#type: "button", class: "button secondary", disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() { return; }
                            busy.set(true);
                            if let Some(file) = AsyncFileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file().await {
                                source.set(Some(file.path().to_owned()));
                                status.set(OutputStatus::Idle);
                            }
                            busy.set(false);
                        },
                        Icon { glyph: Glyph::Image }
                        if path.is_some() { "Change image" } else { "Choose image" }
                    }
                    if let Some(file) = path.as_ref() {
                        p { class: "source-name", title: "{file.display()}",
                            "{file.file_name().unwrap_or(file.as_os_str()).to_string_lossy()}"
                        }
                    }
                    div { class: "page-range",
                        label {
                            "Format"
                            select {
                                value: format().extension(), disabled: busy(),
                                onchange: move |event| {
                                    format.set(if event.value() == "jpg" { ImageFormat::Jpeg } else { ImageFormat::Png });
                                    status.set(OutputStatus::Idle);
                                },
                                option { value: "png", "PNG" }
                                option { value: "jpg", "JPEG" }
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
                    h2 { id: "image-output-title", "Converted image" }
                    if format() == ImageFormat::Jpeg {
                        p { "Transparent pixels are composited onto white." }
                    }
                    button {
                        r#type: "button", class: "button primary", disabled: !ready,
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                let Some(input) = source.peek().clone() else { return };
                                let Some(settings) = settings() else { return };
                                let extension = settings.format.extension();
                                busy.set(true);
                                if let Some(file) = AsyncFileDialog::new()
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
                    JobFeedback { status }
                }
            }
        }
    }
}
