use dioxus::prelude::*;
use docuforge_core::JobQueue;

use crate::components::{
    layout::{AppHeader, AppSidebar, PdfTool},
    pdf::{CompressPanel, ExtractPanel, MergePanel, PreviewPanel, SplitPanel},
};

#[component]
pub fn App() -> Element {
    let mut light_theme = use_signal(|| false);
    let mut active = use_signal(|| PdfTool::Merge);
    use_context_provider(JobQueue::default);
    let theme = if light_theme() { "light" } else { "dark" };

    rsx! {
        document::Title { "DocuForge" }
        style { {include_str!("../styles/app.css")} }
        div { class: "app", "data-theme": theme,
            AppSidebar { active: active(), on_select: move |tool| active.set(tool) }
            div { class: "main-column",
                AppHeader {
                    light_theme: light_theme(),
                    on_toggle_theme: move |_| light_theme.toggle(),
                }
                main { class: "workspace",
                    div { hidden: active() != PdfTool::Merge, MergePanel {} }
                    div { hidden: active() != PdfTool::Extract, ExtractPanel {} }
                    div { hidden: active() != PdfTool::Split, SplitPanel {} }
                    div { hidden: active() != PdfTool::Compress, CompressPanel {} }
                    div { hidden: active() != PdfTool::Preview, PreviewPanel {} }
                }
            }
        }
    }
}
