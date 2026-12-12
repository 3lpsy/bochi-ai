use super::candidates::{Candidate, Standing, candidates, is_fallback_provider};
use super::details::{Details, DetailsDrawer};
use super::model_row::{Move, Row};
use super::reroute::{RerouteError, reroute};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{models, pools, presets, providers};
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton, use_toaster};
use bochi_ai_wire_meta::RecordStoreData;
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};
use dioxus::prelude::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq)]
struct Loaded {
    found: Vec<Candidate>,
    fallback: Option<String>,
    /// Provider IDs eligible to serve as a pool's metered fallback.
    eligible_fallbacks: HashSet<String>,
    /// Display names of providers and pools by stored target, such as `provider:anthropic`.
    names: HashMap<String, String>,
}

// A provider listing that cannot be read leaves the presets, which still serve.
async fn load(
    kind: ProviderKind,
    provider: String,
    pool: String,
    plan: SubscriptionPlan,
) -> Result<Loaded, ApiError> {
    let listing = providers::models(&provider)
        .await
        .map(|l| l.models)
        .unwrap_or_default();
    let all = presets::list().await?;
    let existing = models::choices().await?;
    let fallback = pools::get(&pool).await?.data.fallback;
    let mut names = HashMap::new();
    let mut eligible_fallbacks = HashSet::new();
    for p in providers::choices().await? {
        if is_fallback_provider(&p.data) {
            eligible_fallbacks.insert(p.id.clone());
        }
        names.insert(format!("provider:{}", p.id), p.data.name.unwrap_or(p.id));
    }
    for p in pools::choices().await? {
        names.insert(format!("pool:{}", p.id), p.data.name.unwrap_or(p.id));
    }
    let suffix = plan.name().replace('_', "-");
    Ok(Loaded {
        found: candidates(kind, &listing, &all, &existing, (&pool, &suffix)),
        fallback,
        eligible_fallbacks,
        names,
    })
}

/// Step 6: every model the subscription serves. New ones join the pool in one click; one that
/// routes to a provider can move here, one on another plan's pool gets a plan-suffixed copy.
#[component]
pub(super) fn AddModels(
    kind: ProviderKind,
    provider: String,
    pool: String,
    plan: SubscriptionPlan,
    onfinish: EventHandler<Vec<String>>,
) -> Element {
    let toaster = use_toaster();
    let source = (provider.clone(), pool.clone());
    let mut loaded = use_resource(move || load(kind, source.0.clone(), source.1.clone(), plan));
    let mut picked = use_signal(|| None::<Vec<String>>);
    let mut served = use_signal(Vec::<String>::new);
    let mut busy = use_signal(String::new);
    let mut details = use_signal(HashMap::<String, Details>::new);
    let mut editing = use_signal(|| None::<Candidate>);
    let read = loaded.read();
    let Loaded {
        mut found,
        fallback,
        eligible_fallbacks,
        names,
    } = match &*read {
        None => return rsx! { Skeleton {} Skeleton { width: "60%" } },
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| loaded.restart() } };
        }
        Some(Ok(found)) => found.clone(),
    };
    for c in &mut found {
        if let Some(d) = details.read().get(&c.id) {
            c.limits = Some(d.limits);
            c.prices = d.prices.or(c.prices);
        }
    }
    let needs_price = fallback.is_some();
    let pool_name = names
        .get(&format!("pool:{pool}"))
        .cloned()
        .unwrap_or_else(|| pool.clone());
    let done = |id: &str| served.read().iter().any(|s| s == id);
    // Until the operator touches a box, every preset the pool can take now is chosen.
    let chosen = picked().unwrap_or_else(|| {
        found
            .iter()
            .filter(|c| c.is_preset && c.is_ready(needs_price))
            .map(|c| c.id.clone())
            .collect()
    });
    let to_add: Vec<Candidate> = found
        .iter()
        .filter(|c| c.is_ready(needs_price) && chosen.contains(&c.id) && !done(&c.id))
        .cloned()
        .collect();
    let count = to_add.len();
    let target = pool.clone();
    let add = move |_| {
        let list = to_add.clone();
        let pool = target.clone();
        spawn(async move {
            busy.set("add".into());
            let mut failed = false;
            for c in list {
                let Some(model) = c.model(&pool, &c.id) else {
                    continue;
                };
                match models::create(&model).await {
                    Ok(_) => served.write().push(c.id.clone()),
                    Err(error) => {
                        failed = true;
                        toaster.error(format!("{}: {error}", c.name));
                    }
                }
            }
            busy.set(String::new());
            if !failed {
                onfinish.call(served.peek().clone());
            }
        });
    };
    let finish = move |_| onfinish.call(served.peek().clone());
    let before_edit = chosen.clone();
    let act = {
        let pool = pool.clone();
        move |(c, step): (Candidate, Move)| {
            let pool = pool.clone();
            spawn(async move {
                let Some(model) = c.existing.clone() else {
                    return;
                };
                busy.set(c.id.clone());
                let result = match &step {
                    Move::Here => reroute(&model, &pool, None).await,
                    Move::Fallback(provider) => {
                        let prices = c.fallback_prices().unwrap_or_default();
                        reroute(&model, &pool, Some((provider.as_str(), prices))).await
                    }
                    Move::Copy(alias) => {
                        let mut data = model.data.clone();
                        data.target = format!("pool:{pool}");
                        let input = RecordStoreData {
                            id: alias.clone(),
                            data,
                        };
                        models::create(&input)
                            .await
                            .map(|_| ())
                            .map_err(|error| RerouteError {
                                error,
                                model_updated: false,
                            })
                    }
                };
                busy.set(String::new());
                match result {
                    Ok(()) => {
                        let id = match step {
                            Move::Copy(alias) => alias,
                            _ => c.id.clone(),
                        };
                        served.write().push(id);
                        // The pool's fallback may have changed, so read it again.
                        loaded.restart();
                    }
                    Err(err) => {
                        toaster.error(format!("{}: {}", c.name, err.error));
                        if err.model_updated {
                            loaded.restart();
                        }
                    }
                }
            });
        }
    };
    rsx! {
        section { class: "wizard-step",
            h2 { span { class: "step-number", "6" } "Add models" }
            p { "Each model routes to the " strong { "{pool_name}" } " pool, and clients call it by its ID. Covered by the plan; prices apply only when the fallback serves." }
            if found.is_empty() {
                p { class: "muted", "The provider lists no models. Add them from the Models page." }
            }
            ul { class: "pool-choices model-choices",
                for c in found {
                    li { key: "{c.id}",
                        Row {
                            candidate: c.clone(),
                            standing: if done(&c.id) { Standing::OnPool(c.id.clone()) } else { c.standing(&pool) },
                            names: names.clone(),
                            plan_alias: c.plan_alias(&plan.name().replace('_', "-")),
                            fallback: c.fallback(fallback.as_deref(), &eligible_fallbacks),
                            ready: c.is_ready(needs_price),
                            checked: chosen.contains(&c.id),
                            busy: !busy.read().is_empty(),
                            ontoggle: { let id = c.id.clone(); let chosen = chosen.clone(); move |on: bool| {
                                let mut list = chosen.clone();
                                list.retain(|p| *p != id);
                                if on { list.push(id.clone()); }
                                picked.set(Some(list));
                            } },
                            onedit: { let c = c.clone(); move |_| editing.set(Some(c.clone())) },
                            onmove: { let c = c.clone(); let act = act.clone(); move |step| act((c.clone(), step)) },
                        }
                    }
                }
            }
            div { class: "wizard-actions",
                if count == 0 {
                    button { r#type: "button", class: "button primary", disabled: !busy.read().is_empty(), onclick: finish, "Finish" }
                } else {
                    button { r#type: "button", class: "button", disabled: !busy.read().is_empty(), onclick: finish, "Skip" }
                    button { r#type: "button", class: "button primary", disabled: !busy.read().is_empty(), onclick: add,
                        Icon { name: IconName::Plus }
                        match count { 1 => "Add 1 model".to_owned(), n => format!("Add {n} models") }
                    }
                }
            }
        }
        if let Some(c) = editing() {
            DetailsDrawer {
                candidate: c.clone(),
                needs_price,
                onclose: move |_| editing.set(None),
                onsave: move |d: Details| {
                    details.write().insert(c.id.clone(), d);
                    let mut list = before_edit.clone();
                    if !list.contains(&c.id) { list.push(c.id.clone()); }
                    picked.set(Some(list));
                },
            }
        }
    }
}
