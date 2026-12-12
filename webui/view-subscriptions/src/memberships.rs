use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{EmptyState, ErrorState, IconName, Skeleton, use_toaster};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_meta::RecordUpdateData;
use dioxus::prelude::*;

async fn leave(pool: &str, account: &str) -> Result<(), ApiError> {
    let mut record = pools::get(pool).await?;
    record.data.members.retain(|m| m.account != account);
    let update = RecordUpdateData {
        version: record.version,
        data: record.data,
    };
    pools::update(pool, &update).await.map(|_| ())
}

/// The pools that route to this account, each with Remove. A pool member cannot be deleted.
#[component]
pub(crate) fn AccountPools(account: String) -> Element {
    let toaster = use_toaster();
    let mut list = use_resource(pools::choices);
    let mut busy = use_signal(String::new);
    let read = list.read();
    let holding = match &*read {
        None => return rsx! { Skeleton {} },
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| list.restart() } };
        }
        Some(Ok(all)) => all
            .iter()
            .filter(|p| p.data.members.iter().any(|m| m.account == account))
            .cloned()
            .collect::<Vec<_>>(),
    };
    if holding.is_empty() {
        return rsx! {
            EmptyState { title: "In no pool", body: "Models reach this account only through a pool. Setup adds it to one and adds its models.", icon: IconName::Plus,
                action: rsx! { Link { class: "button primary", to: crate::wizard::finish_setup(&account), "Finish setup" } } }
        };
    }
    rsx! {
        ul { class: "pool-choices",
            for pool in holding {
                li { key: "{pool.id}",
                    div { class: "cell-stack",
                        Link { class: "row-title", to: Resource::Pools.detail(&pool.id), {pool.data.name.clone().unwrap_or_else(|| pool.id.clone())} }
                        span { class: "muted", {format!("{} · {}", bochi_ai_webui_format::count(pool.data.members.len() as i64, "account", "accounts"), pool.data.plan.label())} }
                    }
                    button { r#type: "button", class: "button", disabled: !busy.read().is_empty(),
                        onclick: { let id = pool.id.clone(); let account = account.clone(); move |_| {
                            let (id, account) = (id.clone(), account.clone());
                            spawn(async move {
                                busy.set(id.clone());
                                match leave(&id, &account).await {
                                    Ok(()) => { toaster.success("Removed from pool"); list.restart(); }
                                    Err(error) => toaster.error(error.to_string()),
                                }
                                busy.set(String::new());
                            });
                        } },
                        "Remove from pool"
                    }
                }
            }
        }
    }
}
