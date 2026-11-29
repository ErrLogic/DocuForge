use std::fmt::Display;

use dioxus::prelude::*;
use docuforge_core::{JobEvent, JobEvents};

use super::{Glyph, Icon};

#[component]
pub fn ToolHero(
    title_id: &'static str,
    title: &'static str,
    description: &'static str,
    glyph: Glyph,
) -> Element {
    rsx! {
        div { class: "hero",
            div { class: "hero-content",
                h1 { id: title_id, "{title}" }
                p { "{description}" }
            }
            div { class: "hero-art", aria_hidden: "true",
                span { class: "art-sheet art-sheet-back" }
                span { class: "art-sheet art-sheet-front", Icon { glyph: Glyph::File } }
                span { class: "art-merge", Icon { glyph } }
            }
        }
    }
}

#[component]
pub fn JobFeedback(status: Signal<OutputStatus>) -> Element {
    let status = status.read();
    rsx! {
        div { class: "job-status", "data-state": status.tone(), role: "status",
            if matches!(*status, OutputStatus::Working(_)) {
                span { class: "spinner", aria_hidden: "true" }
            }
            if !status.message().is_empty() {
                span { "{status.message()}" }
            }
        }
    }
}

pub async fn wait_for_job<T>(
    events: Result<JobEvents<Result<T, impl Display>>, impl Display>,
    status: Signal<OutputStatus>,
    working_message: &'static str,
    saved_message: impl FnOnce(T) -> String,
) -> OutputStatus {
    match receive_job(events, status, working_message).await {
        Ok(result) => OutputStatus::Saved(saved_message(result)),
        Err(error) => OutputStatus::Failed(error),
    }
}

pub async fn receive_job<T>(
    events: Result<JobEvents<Result<T, impl Display>>, impl Display>,
    mut status: Signal<OutputStatus>,
    working_message: &'static str,
) -> Result<T, String> {
    let mut events = events.map_err(|error| format!("Could not start. {error}"))?;
    while let Some(event) = events.recv().await {
        match event {
            JobEvent::Processing => status.set(OutputStatus::Working(working_message)),
            JobEvent::Finished(Ok(result)) => return result.map_err(|error| error.to_string()),
            JobEvent::Finished(Err(error)) => return Err(error.to_string()),
        }
    }
    Err("The job ended without a result.".into())
}

#[derive(Default)]
pub enum OutputStatus {
    #[default]
    Idle,
    Working(&'static str),
    Saved(String),
    Failed(String),
}

impl OutputStatus {
    fn tone(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working(_) => "working",
            Self::Saved(_) => "success",
            Self::Failed(_) => "error",
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Idle => "",
            Self::Working(message) => message,
            Self::Saved(message) | Self::Failed(message) => message,
        }
    }
}
