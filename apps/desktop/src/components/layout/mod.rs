use dioxus::prelude::*;

use crate::components::common::{Glyph, Icon};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Merge,
    Extract,
    Split,
    Compress,
    Preview,
    ConvertImage,
    ConvertDocument,
}

#[component]
pub fn AppSidebar(active: Tool, on_select: EventHandler<Tool>) -> Element {
    rsx! {
        aside { class: "sidebar",
            div { class: "brand",
                span { class: "brand-mark", Icon { glyph: Glyph::Layers } }
                span { "DocuForge" }
            }
            nav { aria_label: "PDF tools",
                p { class: "nav-label", "PDF tools" }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::Merge { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::Merge),
                    Icon { glyph: Glyph::Merge }
                    "Merge PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::Extract { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::Extract),
                    Icon { glyph: Glyph::Extract }
                    "Extract PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::Split { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::Split),
                    Icon { glyph: Glyph::Split }
                    "Split PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::Compress { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::Compress),
                    Icon { glyph: Glyph::Compress }
                    "Compress PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::Preview { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::Preview),
                    Icon { glyph: Glyph::Preview }
                    "Preview PDF"
                }
            }
            nav { aria_label: "Image tools",
                p { class: "nav-label", "Image tools" }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == Tool::ConvertImage { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::ConvertImage),
                    Icon { glyph: Glyph::Image }
                    "Convert Image"
                }
            }
            nav { aria_label: "Document tools",
                p { class: "nav-label", "Document tools" }
                button {
                    r#type: "button", class: "nav-item",
                    aria_pressed: if active == Tool::ConvertDocument { "true" } else { "false" },
                    onclick: move |_| on_select.call(Tool::ConvertDocument),
                    Icon { glyph: Glyph::File }
                    "Document to PDF"
                }
            }
            div { class: "privacy",
                Icon { glyph: Glyph::Lock }
                span { "Files stay on this device" }
            }
        }
    }
}

#[component]
pub fn AppHeader(light_theme: bool, on_toggle_theme: EventHandler<MouseEvent>) -> Element {
    rsx! {
        header { class: "app-header",
            span { class: "workspace-label", "Workspace" }
            button {
                class: "theme-button",
                r#type: "button",
                aria_label: "Light theme",
                aria_pressed: if light_theme { "true" } else { "false" },
                onclick: move |event| on_toggle_theme.call(event),
                Icon { glyph: if light_theme { Glyph::Sun } else { Glyph::Moon } }
                span { if light_theme { "Light" } else { "Dark" } }
            }
        }
    }
}
