use std::path::PathBuf;

use dioxus::prelude::*;

use super::{Glyph, Icon};

#[component]
pub fn SourceList(mut inputs: Signal<Vec<PathBuf>>, unavailable: bool) -> Element {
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
