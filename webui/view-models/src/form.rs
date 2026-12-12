use super::draft::{ModelDraft, ModelLink};
use super::fields::ModelFields;
use bochi_ai_webui_client_records::{models, presets};
use bochi_ai_webui_kit_core::{Crumb, EmptyState, ErrorState, PageHeader, Skeleton};
use bochi_ai_webui_paths::{Resource, param};
use dioxus::prelude::*;

/// `/models/new` starts with the preset picker, or the linked model's preset; `/models/:id/edit`
/// loads the model first.
#[component]
pub fn ModelForm(id: Option<String>, preset: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => models::get(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let route = router().full_route_string();
    let linked_upstream = param(&route, "upstream").filter(|_| id.is_none() && preset.is_none());
    let is_linked = linked_upstream.is_some();
    let mut catalog = use_resource(use_reactive(
        (&preset, &linked_upstream),
        |(preset, upstream)| async move {
            if upstream.is_some() || preset.as_ref().is_some_and(|s| s != "blank") {
                presets::list().await.map(Some)
            } else {
                Ok(None)
            }
        },
    ));
    let mut crumbs = vec![Crumb::link("Models", Resource::Models.list())];
    let title = match &id {
        Some(id) => {
            crumbs.push(Crumb::link(id.clone(), Resource::Models.detail(id)));
            crumbs.push(Crumb::here("Edit"));
            "Edit model"
        }
        None => {
            crumbs.push(Crumb::here("New"));
            "Create model"
        }
    };
    let picking = id.is_none() && !is_linked && preset.is_none();
    let read = existing.read();
    let body = match &*read {
        None => {
            rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } }
        }
        Some(Err(error)) => {
            rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } }
        }
        Some(Ok(Some(model))) => rsx! {
            ModelFields { id: id.clone(), version: Some(model.version), draft: ModelDraft::from_model(&model.id, &model.data), preset: None }
        },
        Some(Ok(None)) if picking => rsx! { super::presets::PresetPicker {} },
        Some(Ok(None)) => {
            let loaded = catalog.read();
            let entries = match &*loaded {
                None => return rsx! { PageHeader { title, crumbs } Skeleton { width: "60%" } },
                Some(Err(error)) => {
                    return rsx! { PageHeader { title, crumbs } ErrorState { message: error.to_string(), onretry: move |_| catalog.restart() } };
                }
                Some(Ok(entries)) => entries.as_deref().unwrap_or_default(),
            };
            let selected = match (preset.as_deref(), linked_upstream.as_deref()) {
                (Some("blank"), _) => None,
                (Some(id), _) => match entries.iter().find(|p| p.id == id) {
                    Some(model) => Some(model.clone()),
                    None => {
                        return rsx! { PageHeader { title, crumbs } EmptyState { title: "Model preset not found", body: "Choose a model from the catalog.",
                        action: rsx! { Link { class: "button", to: Resource::Models.create(), "Choose a model" } } } };
                    }
                },
                (None, Some(upstream)) => entries
                    .iter()
                    .find(|p| p.upstream_model == upstream)
                    .cloned(),
                (None, None) => None,
            };
            let mut draft = ModelDraft::blank();
            if let Some(preset) = &selected {
                draft.apply_preset(preset);
            }
            let read = |name: &str| param(&route, name);
            let (target, upstream, max_input, max_output) = (
                read("target"),
                read("upstream"),
                read("max_input"),
                read("max_output"),
            );
            draft.apply_link(&ModelLink {
                target: target.as_deref(),
                upstream: upstream.as_deref(),
                max_input: max_input.as_deref(),
                max_output: max_output.as_deref(),
            });
            let onrestart = (!is_linked).then_some(EventHandler::new(move |_| {
                navigator().push(super::presets::preset_route(None));
            }));
            rsx! {
                ModelFields { key: "{draft.alias}", id: None, version: None, draft, preset: selected,
                    linked: is_linked, onrestart }
            }
        }
    };
    rsx! {
        PageHeader {
            title,
            crumbs,
            subtitle: if picking { Some("Start from a known model to fill its limits and list prices, or start blank.".to_string()) } else { None },
        }
        {body}
    }
}
