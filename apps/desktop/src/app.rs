use dioxus::prelude::*;
use docuforge_core::JobQueue;

use crate::components::{
    document::DocumentPanel,
    image::ConvertPanel,
    layout::{AppHeader, AppSidebar, Tool},
    pdf::{CompressPanel, ExtractPanel, MergePanel, PreviewPanel, SplitPanel},
};

#[component]
pub fn App() -> Element {
    let mut light_theme = use_signal(|| false);
    let mut active = use_signal(|| Tool::Merge);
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
                    div { hidden: active() != Tool::Merge, MergePanel {} }
                    div { hidden: active() != Tool::Extract, ExtractPanel {} }
                    div { hidden: active() != Tool::Split, SplitPanel {} }
                    div { hidden: active() != Tool::Compress, CompressPanel {} }
                    div { hidden: active() != Tool::Preview, PreviewPanel {} }
                    div { hidden: active() != Tool::ConvertImage, ConvertPanel {} }
                    div { hidden: active() != Tool::ConvertDocument, DocumentPanel {} }
                }
            }
        }
    }
}
