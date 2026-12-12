use dioxus::prelude::*;

/// The kit's 16px stroke icons. They take `currentColor`, so buttons and links tint them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconName {
    Alert,
    Archive,
    Calendar,
    Check,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Close,
    Copy,
    Download,
    External,
    Info,
    Key,
    Minus,
    More,
    Pause,
    Stop,
    Pencil,
    Play,
    Plus,
    Rotate,
    Search,
    Sliders,
    Sort,
    SortDown,
    SortUp,
    Trash,
    Upload,
}

impl IconName {
    fn shapes(self) -> Element {
        match self {
            Self::Alert => {
                rsx! { path { d: "M8 2.5 14 13.5H2z" } path { d: "M8 6.5v3M8 11.5v.01" } }
            }
            Self::Archive => rsx! {
                rect { x: "2.5", y: "3", width: "11", height: "3", rx: ".5" }
                path { d: "M3.5 6v6.5h9V6M6.5 8.5h3" }
            },
            Self::Calendar => rsx! {
                rect { x: "2.5", y: "3.5", width: "11", height: "10", rx: "1.5" }
                path { d: "M2.5 6.5h11M5.5 2v3M10.5 2v3" }
            },
            Self::Check => rsx! { path { d: "m3.5 8.5 3 3 6-7" } },
            Self::ChevronDown => rsx! { path { d: "m4 6 4 4 4-4" } },
            Self::ChevronLeft => rsx! { path { d: "m10 4-4 4 4 4" } },
            Self::ChevronRight => rsx! { path { d: "m6 4 4 4-4 4" } },
            Self::Close => rsx! { path { d: "m4 4 8 8M12 4l-8 8" } },
            Self::Copy => rsx! {
                rect { x: "5.5", y: "5.5", width: "8", height: "8", rx: "1.5" }
                path { d: "M3 10.5V4a1 1 0 0 1 1-1h6.5" }
            },
            Self::Download => rsx! { path { d: "M8 2.5v8m-3-3 3 3 3-3M3 13.5h10" } },
            Self::External => rsx! { path { d: "M9 3h4v4M13 3 7.5 8.5M11 9.5V13H3V5h3.5" } },
            Self::Info => {
                rsx! { circle { cx: "8", cy: "8", r: "6" } path { d: "M8 7.5V11M8 5v.01" } }
            }
            Self::Key => {
                rsx! { circle { cx: "5.5", cy: "10.5", r: "3" } path { d: "M7.6 8.4 13 3m-2 2 1.5 1.5" } }
            }
            Self::Minus => rsx! { path { d: "M3 8h10" } },
            Self::More => rsx! {
                circle { cx: "3.5", cy: "8", r: ".9", fill: "currentColor" }
                circle { cx: "8", cy: "8", r: ".9", fill: "currentColor" }
                circle { cx: "12.5", cy: "8", r: ".9", fill: "currentColor" }
            },
            Self::Pause => rsx! { path { d: "M6 3.5v9M10 3.5v9" } },
            Self::Stop => rsx! { rect { x: "4", y: "4", width: "8", height: "8", rx: "1.5" } },
            Self::Pencil => rsx! { path { d: "M11 2.5 13.5 5 6 12.5 3 13l.5-3zM9.5 4 12 6.5" } },
            Self::Play => rsx! { path { d: "M5 3.5 12 8l-7 4.5z" } },
            Self::Plus => rsx! { path { d: "M8 3v10M3 8h10" } },
            Self::Rotate => rsx! { path { d: "M13 8a5 5 0 1 1-1.5-3.6M13 2.5v3h-3" } },
            Self::Search => {
                rsx! { circle { cx: "7", cy: "7", r: "4.5" } path { d: "m10.5 10.5 3.5 3.5" } }
            }
            Self::Sliders => rsx! {
                path { d: "M2.5 5h6m3 0h2M2.5 11h2m3 0h6" }
                circle { cx: "10", cy: "5", r: "1.5" }
                circle { cx: "6", cy: "11", r: "1.5" }
            },
            Self::Sort => rsx! { path { d: "m5 6 3-3 3 3M5 10l3 3 3-3" } },
            Self::SortDown => rsx! { path { d: "M8 3v10m-3-3 3 3 3-3" } },
            Self::SortUp => rsx! { path { d: "M8 13V3M5 6l3-3 3 3" } },
            Self::Trash => rsx! { path { d: "M3 4.5h10M6.5 4.5V3h3v1.5m-5 0 .7 8.5h5.6l.7-8.5" } },
            Self::Upload => rsx! { path { d: "M8 10.5v-8m-3 3 3-3 3 3M3 13.5h10" } },
        }
    }
}

#[component]
pub fn Icon(name: IconName, #[props(default = 16)] size: u32) -> Element {
    rsx! {
        svg {
            class: "icon",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 16 16",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.5",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {name.shapes()}
        }
    }
}
