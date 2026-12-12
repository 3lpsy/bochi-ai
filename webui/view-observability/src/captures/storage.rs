use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_kit_core::{ErrorState, Skeleton};
use bochi_ai_wire_request_captures::RequestCaptureStorageData;
use dioxus::prelude::*;

pub(super) fn bytes(value: u64) -> String {
    let mut amount = value as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] {
        if amount < 1024.0 {
            return if unit == "B" {
                format!("{value} B")
            } else {
                format!("{amount:.1} {unit}")
            };
        }
        amount /= 1024.0;
    }
    format!("{value} B")
}

#[component]
pub(super) fn Storage(mut stats: Resource<Result<RequestCaptureStorageData, ApiError>>) -> Element {
    match &*stats.read() {
        Some(Ok(s)) => rsx! {
            dl { class: "capture-storage",
                for (label, count, size) in [("Current",s.current_count,s.current_bytes), ("Archived",s.archived_count,s.archived_bytes)] {
                    div { dt { "{label} · {count} " if count == 1 { "request" } else { "requests" } }
                        dd { title: "{size} bytes", "{bytes(size)}" } }
                }
                if s.staging_bytes > 0 {
                    div { dt { "Temporary storage" } dd { title: "{s.staging_bytes} bytes", "{bytes(s.staging_bytes)}" } }
                }
            }
        },
        Some(Err(e)) => {
            rsx! { ErrorState { message: e.to_string(), onretry: move |_| stats.restart() } }
        }
        None => rsx! { Skeleton { width: "30%" } },
    }
}
