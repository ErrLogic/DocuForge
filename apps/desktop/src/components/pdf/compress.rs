use std::path::PathBuf;

use dioxus::prelude::*;
use docuforge_core::{CompressionOutput, JobQueue, start_pdf_compress, start_pdf_lossy_compress};
use rfd::AsyncFileDialog;

use super::choose_source_pdf;
use crate::components::common::{Glyph, Icon, JobFeedback, OutputStatus, ToolHero, wait_for_job};

#[component]
pub fn CompressPanel() -> Element {
    let mut source = use_signal(|| None::<PathBuf>);
    let mut lossy = use_signal(|| false);
    let mut quality = use_signal(|| "70".to_owned());
    let mut busy = use_signal(|| false);
    let mut status = use_signal(OutputStatus::default);
    let queue = use_context::<JobQueue>();
    let input = source.read();
    let valid_quality = quality
        .read()
        .parse::<u8>()
        .is_ok_and(|value| (1..=100).contains(&value));

    rsx! {
        section { aria_labelledby: "compress-title",
            ToolHero {
                title_id: "compress-title",
                title: "Compress PDF",
                description: "Optimize PDF streams or compress rasterized pages.",
                glyph: Glyph::Compress,
            }
            div { class: "merge-layout",
                section { class: "panel files-panel", aria_labelledby: "compress-source-title",
                    div { class: "panel-heading", h2 { id: "compress-source-title", "Source file" } }
                    button {
                        r#type: "button",
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| async move {
                            if *busy.peek() { return; }
                            busy.set(true);
                            if let Some(path) = choose_source_pdf().await {
                                source.set(Some(path));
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
                    label { class: "check-setting",
                        input {
                            r#type: "checkbox", checked: lossy(), disabled: busy(),
                            onchange: move |event| {
                                lossy.set(event.checked());
                                status.set(OutputStatus::Idle);
                            }
                        }
                        "Use lossy compression"
                    }
                    if lossy() {
                        div { class: "page-range",
                            label {
                                "JPEG quality"
                                input {
                                    r#type: "number", min: "1", max: "100", step: "1",
                                    value: "{quality}", disabled: busy(),
                                    oninput: move |event| quality.set(event.value())
                                }
                            }
                        }
                        p { "Requires PDFium. Rasterizes pages and removes selectable text, links, and interactive content if the file is reduced." }
                    }
                }
                section { class: "panel output-panel", aria_labelledby: "compress-output-title",
                    span { class: "output-icon", Icon { glyph: Glyph::Compress } }
                    h2 { id: "compress-output-title", "Optimized document" }
                    p { "If the PDF cannot be made smaller, DocuForge saves an unchanged copy." }
                    button {
                        r#type: "button",
                        class: "button primary",
                        disabled: busy() || input.is_none() || (lossy() && !valid_quality),
                        onclick: move |_| {
                            let queue = queue.clone();
                            async move {
                                if *busy.peek() { return; }
                                let Some(input) = source.peek().clone() else { return };
                                busy.set(true);
                                if let Some(file) = AsyncFileDialog::new()
                                    .set_title("Save optimized PDF")
                                    .set_file_name("optimized.pdf")
                                    .add_filter("PDF", &["pdf"])
                                    .save_file().await
                                {
                                    let output = file.path().to_owned();
                                    status.set(OutputStatus::Working("Queued"));
                                    let saved = |result: CompressionOutput| {
                                        let original = file_size(result.original_bytes);
                                        let saved = file_size(result.output_bytes);
                                        if result.original_bytes == result.output_bytes {
                                            format!("No size reduction. Saved an unchanged copy ({saved}) to {}.", output.display())
                                        } else {
                                            format!("Reduced from {original} to {saved}. Saved to {}.", output.display())
                                        }
                                    };
                                    let result = if *lossy.peek() {
                                        let parsed = quality.peek().parse::<u8>().unwrap_or(0);
                                        let events = start_pdf_lossy_compress(&queue, input, output.clone(), parsed);
                                        wait_for_job(events, status, "Rasterizing and compressing pages…", saved).await
                                    } else {
                                        let events = start_pdf_compress(&queue, input, output.clone());
                                        wait_for_job(events, status, "Optimizing PDF streams…", saved).await
                                    };
                                    status.set(result);
                                }
                                busy.set(false);
                            }
                        },
                        "Compress and save"
                        Icon { glyph: Glyph::Arrow }
                    }
                    JobFeedback { status }
                }
            }
        }
    }
}

fn file_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * KIB;
    if bytes >= MIB {
        format!("{:.2} MiB ({bytes} bytes)", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.2} KiB ({bytes} bytes)", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} bytes")
    }
}
