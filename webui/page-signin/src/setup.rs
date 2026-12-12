use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_wire_session::AuthStatusData;
use dioxus::prelude::*;

/// Where one setup step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Done,
    Current,
    Later,
}

/// The first-run steps read from the server: OIDC sign-in works, then a group maps to Gateway admin.
/// The first step not done is current; both need a setup session, which the form below starts.
pub(crate) fn steps(status: &AuthStatusData) -> [(&'static str, Step); 2] {
    let done = [status.oidc_enabled, !status.bootstrap_required];
    let first_open = done.iter().position(|d| !d);
    let at = |i: usize| match (done[i], first_open) {
        (true, _) => Step::Done,
        (false, Some(open)) if open == i => Step::Current,
        (false, _) => Step::Later,
    };
    [
        ("Configure OIDC sign-in", at(0)),
        ("Map a group to Gateway admin", at(1)),
    ]
}

/// First-run steps, shown only while no OIDC group can grant gateway admin.
#[component]
pub(crate) fn SetupChecklist(status: AuthStatusData, next: Option<String>) -> Element {
    rsx! {
        section { class: "setup", aria_labelledby: "setup-title",
            h2 { id: "setup-title", "Finish setup" }
            p { class: "muted",
                "Start a setup session with the bootstrap token, then finish these steps. The token stops being offered once a group maps to Gateway admin."
            }
            ol { class: "checklist",
                for (text, step) in steps(&status) {
                    li { key: "{text}", class: match step { Step::Done => "done", Step::Current => "current", Step::Later => "" },
                        aria_current: if step == Step::Current { "step" } else { "false" },
                        span { class: "check", Icon { name: if step == Step::Done { IconName::Check } else { IconName::ChevronRight }, size: 14 } }
                        "{text}"
                    }
                }
            }
            super::bootstrap::BootstrapForm { submit: "Start setup session", next }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, steps};
    use bochi_ai_wire_session::AuthStatusData;

    fn status(oidc_enabled: bool, bootstrap_required: bool) -> AuthStatusData {
        AuthStatusData {
            oidc_enabled,
            bootstrap_required,
            provider_name: None,
        }
    }

    #[test]
    fn the_first_open_step_is_current() {
        let fresh = steps(&status(false, true));
        assert_eq!((fresh[0].1, fresh[1].1), (Step::Current, Step::Later));
        let half = steps(&status(true, true));
        assert_eq!((half[0].1, half[1].1), (Step::Done, Step::Current));
        let finished = steps(&status(true, false));
        assert_eq!((finished[0].1, finished[1].1), (Step::Done, Step::Done));
    }
}
