use crate::signed_in::SignedIn;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton, use_toaster};
use bochi_ai_wire_meta::{RecordStoreData, RecordUpdateData};
use bochi_ai_wire_pools::{PoolMemberData, SubscriptionPoolConfigData};
use bochi_ai_wire_subscriptions::SubscriptionConnectedData;
use dioxus::prelude::*;

async fn join(pool: &str, account: &str) -> Result<(), ApiError> {
    let mut record = pools::get(pool).await?;
    if !record.data.members.iter().any(|m| m.account == account) {
        record.data.members.push(PoolMemberData {
            account: account.into(),
            weight: 1,
        });
    }
    let update = RecordUpdateData {
        version: record.version,
        data: record.data,
    };
    pools::update(pool, &update).await.map(|_| ())
}

/// Creates `<provider>-<plan>` holding the account, or `-2`, `-3`… when that ID is taken.
async fn create(done: &SubscriptionConnectedData) -> Result<String, ApiError> {
    let base = format!("{}-{}", done.provider, done.plan.name().replace('_', "-"));
    let data: SubscriptionPoolConfigData = serde_json::from_value(serde_json::json!({
        "provider": done.provider,
        "plan": done.plan,
        "members": [{"account": done.account, "weight": 1}],
    }))
    .map_err(|_| ApiError::Invalid)?;
    for n in 1..=5 {
        let id = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let input = RecordStoreData {
            id: id.clone(),
            data: data.clone(),
        };
        match pools::create(&input).await {
            Ok(_) => return Ok(id),
            Err(ApiError::Conflict) => continue,
            Err(other) => return Err(other),
        }
    }
    Err(ApiError::Conflict)
}

/// Step 5: put the account in a pool of the same provider and plan: one it joins, one it is
/// already in, or a new one, which is one click.
#[component]
pub(super) fn AddToPool(
    done: SubscriptionConnectedData,
    #[props(default)] resumed: bool,
    onpooled: EventHandler<Option<String>>,
) -> Element {
    let toaster = use_toaster();
    let mut list = use_resource(pools::choices);
    let mut busy = use_signal(String::new);
    let account = done.account.clone();
    let read = list.read();
    let matching = match &*read {
        None => {
            return rsx! { SignedIn { done: done.clone(), resumed, pools_next: true } Skeleton {} };
        }
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| list.restart() } };
        }
        Some(Ok(all)) => all
            .iter()
            .filter(|p| p.data.provider == done.provider && p.data.plan == done.plan)
            .cloned()
            .collect::<Vec<_>>(),
    };
    // A matching pool is the usual answer; a new one would only duplicate it.
    let create_class = if matching.is_empty() {
        "button primary"
    } else {
        "button"
    };
    let first = matching.first().map(|p| p.id.clone());
    let proposed = format!("{}-{}", done.provider, done.plan.name().replace('_', "-"));
    let creating = done.clone();
    let make = move |_| {
        let done = creating.clone();
        spawn(async move {
            busy.set("new".into());
            let result = create(&done).await;
            busy.set(String::new());
            match result {
                Ok(id) => {
                    toaster.success("Pool created");
                    onpooled.call(Some(id));
                }
                Err(error) => toaster.error(error.to_string()),
            }
        });
    };
    rsx! {
        SignedIn { done: done.clone(), resumed, pools_next: true }
        section { class: "wizard-step",
            h2 { span { class: "step-number", "5" } "Add to a pool" }
            p { "Models route to pools, not to single accounts. A pool spreads requests across accounts on the same provider and the {done.plan.label()} plan." }
            ul { class: "pool-choices",
                for (pool, class) in matching.into_iter().map(|p| {
                    let class = if first.as_deref() == Some(p.id.as_str()) { "button primary" } else { "button" };
                    (p, class)
                }) {
                    li { key: "{pool.id}",
                        div { class: "cell-stack",
                            strong { {pool.data.name.clone().unwrap_or_else(|| pool.id.clone())} }
                            span { class: "muted", {bochi_ai_webui_format::count(pool.data.members.len() as i64, "account", "accounts")} }
                        }
                        if pool.data.members.iter().any(|m| m.account == account) {
                            button { r#type: "button", class, disabled: !busy.read().is_empty(),
                                onclick: { let id = pool.id.clone(); move |_| onpooled.call(Some(id.clone())) },
                                "Use this pool"
                            }
                        } else {
                            button { r#type: "button", class, disabled: !busy.read().is_empty(),
                                onclick: { let id = pool.id.clone(); let account = account.clone(); move |_| {
                                    let (id, account) = (id.clone(), account.clone());
                                    spawn(async move {
                                        busy.set(id.clone());
                                        let joined = join(&id, &account).await;
                                        busy.set(String::new());
                                        match joined {
                                            Ok(()) => { toaster.success("Added to pool"); onpooled.call(Some(id)); }
                                            Err(error) => toaster.error(error.to_string()),
                                        }
                                    });
                                } },
                                Icon { name: IconName::Plus } "Add to this pool"
                            }
                        }
                    }
                }
                li { key: "new",
                    div { class: "cell-stack",
                        strong { "New pool" }
                        span { class: "muted", "{proposed}, with this account" }
                    }
                    button { r#type: "button", class: create_class, disabled: !busy.read().is_empty(), onclick: make,
                        Icon { name: IconName::Plus } "Create pool"
                    }
                }
            }
            div { class: "wizard-actions",
                button { r#type: "button", class: "button", onclick: move |_| onpooled.call(None), "Skip" }
            }
        }
    }
}
