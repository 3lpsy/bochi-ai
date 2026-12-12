use super::{draft::PoolDraft, fields::PoolFields};
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton};
use bochi_ai_webui_paths::{Resource, param};
use bochi_ai_wire_meta::is_valid_id;
use bochi_ai_wire_providers::SubscriptionPlan;
use dioxus::prelude::*;

/// Creates a pool inside another form's drawer, then hands back its ID.
#[component]
pub fn PoolCreate(onsaved: EventHandler<String>, oncancel: EventHandler<()>) -> Element {
    rsx! { PoolFields { id: None, version: None, draft: PoolDraft::blank(), onsaved, oncancel } }
}

/// A new pool from a link: `provider` and `plan` prefill the form when they read as an ID and
/// a plan; the form checks the pair on save.
fn linked_draft(route: &str) -> PoolDraft {
    let mut draft = PoolDraft::blank();
    if let Some(provider) = param(route, "provider").filter(|p| is_valid_id(p)) {
        draft.provider = provider;
    }
    if let Some(plan) = param(route, "plan").and_then(|p| SubscriptionPlan::from_name(&p)) {
        draft.plan = plan.name().into();
    }
    draft
}

/// `/pools/new` and `/pools/:id/edit`. Editing loads the pool so the form starts from it.
#[component]
pub(crate) fn PoolForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => pools::get(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let read = existing.read();
    let mut crumbs = vec![Crumb::link("Pools", Resource::Pools.list())];
    let title = match (&*read, &id) {
        (Some(Ok(Some(pool))), Some(id)) => {
            let name = pool.data.name.clone().unwrap_or_else(|| id.clone());
            crumbs.push(Crumb::link(name.clone(), Resource::Pools.detail(id)));
            crumbs.push(Crumb::here("Edit"));
            format!("Edit {name}")
        }
        (_, Some(_)) => {
            crumbs.push(Crumb::here("Edit"));
            "Edit pool".into()
        }
        (_, None) => {
            crumbs.push(Crumb::here("New"));
            "Create pool".into()
        }
    };
    rsx! {
        PageHeader { title, crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(pool)) => rsx! {
                PoolFields {
                    id: id.clone(),
                    version: pool.as_ref().map(|p| p.version),
                    draft: match (pool, &id) {
                        (Some(pool), Some(id)) => PoolDraft::from_pool(id, &pool.data),
                        _ => linked_draft(&history().current_route()),
                    },
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::linked_draft;

    #[test]
    fn a_link_prefills_only_a_valid_provider_id_and_a_known_plan() {
        let draft = linked_draft("/pools/new?provider=claude&plan=max_5x");
        assert_eq!(
            (draft.provider.as_str(), draft.plan.as_str()),
            ("claude", "max_5x")
        );
        for route in [
            "/pools/new",
            "/pools/new?provider=a%2Fb&plan=platinum",
            "/pools/new?provider=%3Cscript%3E&plan=Max+5x",
        ] {
            let draft = linked_draft(route);
            assert_eq!(
                (draft.provider.as_str(), draft.plan.as_str()),
                ("", ""),
                "{route}"
            );
        }
    }
}
