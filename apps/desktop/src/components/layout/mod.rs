use dioxus::prelude::*;

use crate::components::common::{Glyph, Icon};

#[derive(Clone, Copy, PartialEq)]
pub enum PdfTool {
    Merge,
    Extract,
    Split,
    Compress,
    Preview,
}

#[component]
pub fn AppSidebar(active: PdfTool, on_select: EventHandler<PdfTool>) -> Element {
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
                    aria_pressed: if active == PdfTool::Merge { "true" } else { "false" },
                    onclick: move |_| on_select.call(PdfTool::Merge),
                    Icon { glyph: Glyph::Merge }
                    "Merge PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == PdfTool::Extract { "true" } else { "false" },
                    onclick: move |_| on_select.call(PdfTool::Extract),
                    Icon { glyph: Glyph::Extract }
                    "Extract PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == PdfTool::Split { "true" } else { "false" },
                    onclick: move |_| on_select.call(PdfTool::Split),
                    Icon { glyph: Glyph::Split }
                    "Split PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == PdfTool::Compress { "true" } else { "false" },
                    onclick: move |_| on_select.call(PdfTool::Compress),
                    Icon { glyph: Glyph::Compress }
                    "Compress PDF"
                }
                button {
                    r#type: "button",
                    class: "nav-item",
                    aria_pressed: if active == PdfTool::Preview { "true" } else { "false" },
                    onclick: move |_| on_select.call(PdfTool::Preview),
                    Icon { glyph: Glyph::Preview }
                    "Preview PDF"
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
            span { class: "workspace-label", "PDF workspace" }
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
