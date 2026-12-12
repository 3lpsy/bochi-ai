use bochi_ai_webui_account_state::{Credential, Routing, summary};
use bochi_ai_webui_kit_core::{
    EmptyState, ErrorState, IconName, Skeleton, StatusBadge, Time, meter_class, now,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_webui_view_quotas::window_label;
use bochi_ai_wire_subscriptions::{QuotaWindowData, SubscriptionStatusData};
use chrono::DateTime;
use dioxus::prelude::*;

/// The window with the least left decides whether an account can take more traffic.
pub(crate) fn tightest(windows: &[QuotaWindowData]) -> Option<&QuotaWindowData> {
    windows
        .iter()
        .min_by(|a, b| a.remaining_percent.total_cmp(&b.remaining_percent))
}

/// The account's badge in the vocabulary Subscriptions and Quotas use.
fn state(row: &SubscriptionStatusData) -> Element {
    let (tone, label) = summary(Some(row), true, true, now());
    rsx! { StatusBadge { tone, label } }
}

/// A cooling account keeps its meter, so the badge beside its name says why it is skipped.
fn is_cooling(row: &SubscriptionStatusData) -> bool {
    Routing::of(Some(row), true, true, now().timestamp()) == Routing::Cooling
}

/// Subscription accounts, tightest quota first, with sign-in problems called out.
#[component]
pub(crate) fn Headroom() -> Element {
    let mut accounts = use_resource(bochi_ai_webui_client_records::subscriptions::status);
    let body = match &*accounts.read() {
        None => rsx! { for i in 0..3 { div { key: "{i}", class: "headroom", Skeleton {} } } },
        Some(Err(e)) => {
            rsx! { ErrorState { message: e.to_string(), onretry: move |_| accounts.restart() } }
        }
        Some(Ok(rows)) if rows.is_empty() => rsx! {
            EmptyState {
                title: "No subscription accounts",
                body: "Connect a Claude, ChatGPT or Google subscription to route requests through it.",
                icon: IconName::Info,
                action: rsx! { Link { class: "button", to: Resource::Subscriptions.create(), "Connect subscription" } },
            }
        },
        Some(Ok(rows)) => {
            let mut rows: Vec<SubscriptionStatusData> = rows.clone();
            rows.sort_by(|a, b| {
                let left = |s: &SubscriptionStatusData| {
                    tightest(&s.windows).map_or(101.0, |w| w.remaining_percent)
                };
                (!a.is_signin_required(), left(a))
                    .partial_cmp(&(!b.is_signin_required(), left(b)))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            rsx! {
                for row in rows.into_iter().take(4) {
                    div { key: "{row.id}", class: "headroom",
                        div { class: "headroom-head",
                            Link { class: "row-title", to: Resource::Subscriptions.detail(&row.id), "{row.id}" }
                            if is_cooling(&row) && !row.windows.is_empty() {
                                StatusBadge { tone: Routing::Cooling.tone(), label: Routing::Cooling.label() }
                            }
                        }
                        if Credential::of(Some(&row), true).is_signin_needed() {
                            {state(&row)}
                        } else if let Some(window) = tightest(&row.windows) {
                            div { class: "headroom-window",
                                span { class: meter_class(100.0 - window.remaining_percent),
                                    i { style: "width:{window.remaining_percent.clamp(0.0, 100.0):.0}%" }
                                }
                                small {
                                    "{window.remaining_percent:.0}% of {window_label(&window.label)} left · resets "
                                    Time { at: DateTime::from_timestamp(window.reset_at, 0) }
                                }
                            }
                        } else {
                            {state(&row)}
                        }
                    }
                }
            }
        }
    };
    rsx! {
        section { class: "panel",
            header { class: "panel-head",
                h2 { "Subscription headroom now" }
                Link { to: Resource::Quotas.list(), {Resource::Quotas.plural()} }
            }
            {body}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::tightest;
    use bochi_ai_wire_subscriptions::QuotaWindowData;

    #[test]
    fn the_lowest_window_wins() {
        let window = |label: &str, remaining_percent| QuotaWindowData {
            label: label.into(),
            remaining_percent,
            reset_at: 0,
            model_family: None,
        };
        let windows = [window("5h", 62.0), window("weekly", 18.5)];
        assert_eq!(tightest(&windows).unwrap().label, "weekly");
        assert!(tightest(&[]).is_none());
    }
}
