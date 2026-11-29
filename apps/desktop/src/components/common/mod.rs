mod source_list;
pub use source_list::SourceList;
mod tool;
pub use tool::{JobFeedback, OutputStatus, ToolHero, receive_job, wait_for_job};

use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Layers,
    Merge,
    Extract,
    Split,
    Compress,
    Preview,
    File,
    Image,
    Add,
    Up,
    Down,
    Close,
    Sun,
    Moon,
    Lock,
    Arrow,
}

#[component]
pub fn Icon(glyph: Glyph) -> Element {
    let drawing = match glyph {
        Glyph::Layers => "M12 3 2 8l10 5 10-5-10-5ZM2 12l10 5 10-5M2 16l10 5 10-5",
        Glyph::Merge => "M5 4v3a5 5 0 0 0 5 5h9m-14 8v-3a5 5 0 0 1 5-5m5-4 4 4-4 4",
        Glyph::Extract => {
            "M13 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h7m0-18v7h7m-7-7 7 7m-1 4v7m-3-3 3 3 3-3"
        }
        Glyph::Split => "M12 20v-7a6 6 0 0 0-6-6H3m9 6a6 6 0 0 1 6-6h3M7 3 3 7l4 4m10-8 4 4-4 4",
        Glyph::Compress => "M4 4l5 5M4 9h5V4m11 0-5 5m0-5v5h5M4 20l5-5m-5 0h5v5m11 0-5-5m0 5v-5h5",
        Glyph::Preview => {
            "M2 12s3.6-6 10-6 10 6 10 6-3.6 6-10 6S2 12 2 12Zm13 0a3 3 0 1 0-6 0 3 3 0 0 0 6 0Z"
        }
        Glyph::File => {
            "M13 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V10Zm0 0v7h7M8 14h8m-8 3h6"
        }
        Glyph::Image => "M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 5m-5-8h.01",
        Glyph::Add => "M12 5v14M5 12h14",
        Glyph::Up => "m6 15 6-6 6 6",
        Glyph::Down => "m6 9 6 6 6-6",
        Glyph::Close => "m6 6 12 12M6 18 18 6",
        Glyph::Sun => {
            "M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4m11.2 11.2L19 19M5 19l1.4-1.4M17.6 6.4 19 5M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z"
        }
        Glyph::Moon => "M20.8 14.5A9 9 0 1 1 9.5 3.2a7.2 7.2 0 0 0 11.3 11.3Z",
        Glyph::Lock => {
            "M7 11V7a5 5 0 0 1 10 0v4m-11 0h12a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2Zm6 4v2"
        }
        Glyph::Arrow => "M5 12h14m-6-6 6 6-6 6",
    };
    rsx! {
        svg {
            class: "icon",
            "aria-hidden": "true",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.7",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: drawing }
        }
    }
}
