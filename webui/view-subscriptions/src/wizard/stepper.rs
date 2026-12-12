use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

pub(super) const STEPS: [&str; 6] = [
    "Choose",
    "Sign in",
    "Paste URL",
    "Confirm plan",
    "Add to pool",
    "Add models",
];
/// The plan step, skipped when sign-in revealed the plan.
pub(super) const PLAN_STEP: usize = 3;

/// The wizard's progress: done steps get a check, a skipped one says so, the current one is
/// highlighted. Phones get "Step 3 of 6 · Paste URL" over a bar instead of the full list.
#[component]
pub(super) fn Stepper(active: usize, #[props(default)] skipped: bool) -> Element {
    let shown = active.min(STEPS.len() - 1);
    let done = (shown + 1) * 100 / STEPS.len();
    rsx! {
        div { class: "stepper-compact", aria_hidden: "true",
            span { "Step {shown + 1} of {STEPS.len()} · " strong { "{STEPS[shown]}" } }
            div { class: "meter", i { style: "width:{done}%" } }
        }
        ol { class: "stepper", aria_label: "Progress",
            for (index, label) in STEPS.iter().enumerate() {
                li {
                    key: "{label}",
                    class: if skipped && index == PLAN_STEP && index < active { "step skipped" } else if index < active { "step done" } else if index == active { "step current" } else { "step" },
                    aria_current: if index == active { "step" } else { "false" },
                    span { class: "step-mark",
                        if index < active && !(skipped && index == PLAN_STEP) { Icon { name: IconName::Check, size: 12 } } else { "{index + 1}" }
                    }
                    span { if skipped && index == PLAN_STEP && index < active { "Plan detected" } else { "{label}" } }
                }
            }
        }
    }
}
