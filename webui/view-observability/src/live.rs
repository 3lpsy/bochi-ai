use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

const EVERY_MS: u32 = 5_000;

/// Reloads `list` every five seconds while `on` holds. The timer keeps running and only skips,
/// so toggling never stacks a second loop.
pub(crate) fn use_live<T: 'static>(on: Memo<bool>, mut list: Resource<T>) {
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(EVERY_MS).await;
            if *on.peek() {
                list.restart();
            }
        }
    });
}

/// The Live toggle: Live starts auto-refresh, Pause stops it.
#[component]
pub(crate) fn LiveToggle(on: bool, disabled: bool, onchange: EventHandler<bool>) -> Element {
    let title = if disabled {
        "Live works with a relative time range"
    } else if on {
        "Updating every 5 seconds"
    } else {
        "Refresh every 5 seconds"
    };
    rsx! {
        button {
            class: if on { "button live on" } else { "button live" },
            r#type: "button",
            title,
            aria_pressed: "{on}",
            disabled,
            onclick: move |_| onchange.call(!on),
            Icon { name: if on { IconName::Pause } else { IconName::Play } }
            if on { "Pause" } else { "Live" }
        }
    }
}
