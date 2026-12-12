use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_client_usage::budget_preview;
use bochi_ai_webui_format::money;
use bochi_ai_webui_kit_core::{StatusBadge, Tone};
use bochi_ai_webui_kit_form::{Choice, EntityPicker, Field, MoneyInput, lookup_error, parse_money};
use bochi_ai_webui_kit_overlay::Drawer;
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_wire_keys::KeyStatus;
use bochi_ai_wire_usage::{BudgetPreviewData, BudgetPreviewParams};
use dioxus::prelude::*;

async fn active_keys() -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::all_keys(Some(KeyStatus::Active))
        .await?
        .into_iter()
        .map(|row| Choice::new(row.id.clone(), row.data.key.key_alias).hint(row.id))
        .collect())
}

/// "Test a charge": asks the gateway whether one charge on a key would pass its key and team caps.
#[component]
pub(crate) fn TestCharge(onclose: EventHandler<()>) -> Element {
    let mut options = use_resource(active_keys);
    let mut key = use_signal(String::new);
    let mut cost = use_signal(|| "1.00".to_string());
    let mut result = use_signal(|| None::<BudgetPreviewData>);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let check = move |_| async move {
        if *busy.peek() {
            return;
        }
        let estimate = match parse_money(&cost()) {
            Ok(Some(micros)) => micros,
            Ok(None) => return error.set(Some("Enter the charge to test.".into())),
            Err(message) => return error.set(Some(message.into())),
        };
        if key.read().is_empty() {
            return error.set(Some("Choose a key.".into()));
        }
        error.set(None);
        busy.set(true);
        let params = BudgetPreviewParams {
            key: key(),
            estimate_micros: estimate,
        };
        match budget_preview(&params).await {
            Ok(found) => result.set(Some(found)),
            Err(e) => error.set(Some(e.to_string())),
        }
        busy.set(false);
    };
    let failed = lookup_error(options.read().as_ref(), "keys");
    rsx! {
        Drawer { title: "Test a charge", onclose: move |_| onclose.call(()),
            p { class: "muted", "Checks whether a request of this cost would pass the key's and its team's caps right now. Nothing is charged." }
            Field { label: "Virtual key", id: "charge-key",
                EntityPicker { id: "charge-key", value: key(), placeholder: "Search keys",
                    options: options.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                    error: failed.clone(),
                    onchange: move |v| { key.set(v); result.set(None); } }
                LookupRetry { error: failed, onretry: move |_| options.restart() }
            }
            Field { label: "Charge", id: "charge-cost", error: error(),
                MoneyInput { id: "charge-cost", value: cost(), invalid: error().is_some(), oninput: move |v| { cost.set(v); result.set(None); } }
            }
            button { class: "button primary", r#type: "button", disabled: busy(), onclick: check, "Test charge" }
            if let Some(found) = result() {
                div { class: "preview-result",
                    if found.allowed {
                        StatusBadge { tone: Tone::Good, label: "Within budget" }
                    } else {
                        StatusBadge { tone: Tone::Bad, label: "Would be refused" }
                    }
                    dl { class: "settings-list",
                        for (scope, spent, held, limit) in [
                            ("Key", found.key_spent_micros, found.key_held_micros, found.key_limit_micros),
                            ("Team", found.team_spent_micros, found.team_held_micros, found.team_limit_micros),
                        ] {
                            div { key: "{scope}",
                                dt { "{scope}" }
                                dd { {format!("{} spent · {} held · {}", money(spent), money(held), limit.map_or_else(|| "no cap".into(), |l| format!("{} cap", money(l))))} }
                            }
                        }
                    }
                }
            }
        }
    }
}
