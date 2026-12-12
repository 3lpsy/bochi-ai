use super::{lookups::Names, request_facts::RequestFacts};
use bochi_ai_webui_client_records::{providers, subscriptions};
use bochi_ai_webui_kit_core::{ErrorState, Id, Skeleton};
use bochi_ai_webui_kit_overlay::Drawer;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// Where the request was served: a subscription account or a provider, by name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ServedBy {
    pub to: String,
    pub label: String,
}

/// The drawer for one request: outcome, timing, tokens and cost, names with links, routing.
#[component]
pub(crate) fn RequestDrawer(
    id: String,
    names: Names,
    #[props(default = true)] show_capture_link: bool,
    onclose: EventHandler<()>,
) -> Element {
    let mut detail = use_resource(use_reactive((&id,), |(id,)| async move {
        bochi_ai_webui_client_usage::request_detail(&id).await
    }));
    let account = detail
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .and_then(|row| row.data.account.clone())
        .filter(|a| !a.is_empty());
    let served = use_resource(use_reactive(
        (&account, &names),
        |(account, names)| async move {
            match account {
                Some(id) => served_by(id, &names).await,
                None => None,
            }
        },
    ));
    let body = match &*detail.read() {
        None => rsx! { Skeleton {} Skeleton { width: "60%" } Skeleton { width: "80%" } },
        Some(Err(e)) => {
            rsx! { ErrorState { message: e.to_string(), onretry: move |_| detail.restart() } }
        }
        Some(Ok(row)) => rsx! {
            RequestFacts { id: id.clone(), row: row.data.clone(), names, served: served.read().clone().flatten(), show_capture_link }
        },
    };
    rsx! {
        Drawer { title: "Request", onclose,
            div { class: "drawer-id", Id { value: id.clone(), head: 14, tail: 6 } }
            {body}
        }
    }
}

#[derive(Debug, PartialEq)]
enum ServedPlan {
    Known(ServedBy),
    Probe { accounts: bool, providers: bool },
}

/// Decides whether `names.routes` already resolves `id`, or which failed lookup needs probing.
fn served_plan(id: &str, names: &Names) -> ServedPlan {
    if let Some(route) = names.routes.get(id) {
        return ServedPlan::Known(ServedBy {
            to: route.detail(id),
            label: route.name.clone(),
        });
    }
    if !names.loaded {
        return ServedPlan::Probe {
            accounts: false,
            providers: false,
        };
    }
    ServedPlan::Probe {
        accounts: names.failed.contains(&"accounts"),
        providers: names.failed.contains(&"providers"),
    }
}

/// Resolves the served-by record from `names.routes`, probing only lookups that failed so API
/// providers never emit false 404 probes against `/subscriptions`.
async fn served_by(id: String, names: &Names) -> Option<ServedBy> {
    match served_plan(&id, names) {
        ServedPlan::Known(found) => Some(found),
        ServedPlan::Probe {
            accounts,
            providers,
        } => {
            if accounts && let Ok(account) = subscriptions::get(&id).await {
                let label = account
                    .data
                    .name
                    .clone()
                    .or(account.data.email.clone())
                    .unwrap_or_else(|| id.clone());
                return Some(ServedBy {
                    to: Resource::Subscriptions.detail(&id),
                    label,
                });
            }
            if providers && let Ok(provider) = providers::get(&id).await {
                return Some(ServedBy {
                    to: Resource::Providers.detail(&id),
                    label: provider.data.name.clone().unwrap_or_else(|| id.clone()),
                });
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ServedBy, ServedPlan, served_plan};
    use crate::lookups::{Names, Route, RouteKind};

    #[test]
    fn known_providers_resolve_from_routes_without_probing_subscriptions() {
        let mut names = Names {
            loaded: true,
            ..Names::default()
        };
        names.routes.insert(
            "openai".into(),
            Route {
                kind: RouteKind::Provider,
                name: "OpenAI".into(),
            },
        );
        assert_eq!(
            served_plan("openai", &names),
            ServedPlan::Known(ServedBy {
                to: "/providers/openai".into(),
                label: "OpenAI".into(),
            })
        );
        // A deleted record after clean load does not fire guaranteed 404 probes.
        assert_eq!(
            served_plan("deleted-id", &names),
            ServedPlan::Probe {
                accounts: false,
                providers: false,
            }
        );
        // Unloaded lookups wait rather than probing prematurely.
        assert_eq!(
            served_plan("openai", &Names::default()),
            ServedPlan::Probe {
                accounts: false,
                providers: false,
            }
        );
        names.failed.push("accounts");
        assert_eq!(
            served_plan("unknown-sub", &names),
            ServedPlan::Probe {
                accounts: true,
                providers: false,
            }
        );
    }
}
