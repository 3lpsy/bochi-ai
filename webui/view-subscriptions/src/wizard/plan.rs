use crate::edit::plan_choices;
use crate::signed_in::SignedIn;
use bochi_ai_webui_client_records::subscriptions;
use bochi_ai_webui_kit_form::{Field, Select};
use bochi_ai_wire_meta::RecordUpdateData;
use bochi_ai_wire_providers::{ProviderCatalogEntryData, SubscriptionPlan};
use bochi_ai_wire_subscriptions::SubscriptionConnectedData;
use dioxus::prelude::*;

/// Step 4, only when sign-in did not reveal the plan: pools match on it, so the operator confirms it.
#[component]
pub(super) fn ConfirmPlan(
    entry: ProviderCatalogEntryData,
    done: SubscriptionConnectedData,
    #[props(default)] resumed: bool,
    onsaved: EventHandler<SubscriptionPlan>,
) -> Element {
    let mut plan = use_signal(|| done.plan);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let account = done.account.clone();
    let stored = done.plan;
    let save = move |_| {
        let account = account.clone();
        spawn(async move {
            let chosen = plan();
            if chosen == stored {
                return onsaved.call(chosen);
            }
            busy.set(true);
            let result = async {
                let mut record = subscriptions::get(&account).await?;
                record.data.plan = chosen;
                subscriptions::update(
                    &account,
                    &RecordUpdateData {
                        version: record.version,
                        data: record.data,
                    },
                )
                .await
            }
            .await;
            busy.set(false);
            match result {
                Ok(_) => onsaved.call(chosen),
                Err(failure) => error.set(Some(failure.to_string())),
            }
        });
    };
    rsx! {
        SignedIn { done: done.clone(), resumed, pools_next: true }
        section { class: "wizard-step",
            h2 { span { class: "step-number", "4" } "Confirm the plan" }
            p { "{entry.name} did not say which plan this account has. Pools only route to accounts on their plan, so pick the one you pay for." }
            Field { label: "Plan", id: "confirm-plan", error: error(),
                Select { id: "confirm-plan", value: plan().name(), options: plan_choices(Some(entry.kind), Some(done.plan)),
                    onchange: move |v: String| if let Some(p) = SubscriptionPlan::from_name(&v) { plan.set(p) },
                }
            }
            div { class: "wizard-actions",
                button { r#type: "button", class: "button primary", disabled: busy(), onclick: save, "Confirm plan" }
            }
        }
    }
}
