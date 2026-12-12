use crate::lookups::Names;
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_kit_table::{FilterSelect, SearchInput};
use bochi_ai_wire_request_captures::RequestCaptureSearchData;
use dioxus::prelude::*;
use std::collections::BTreeMap;

pub(super) type Owners = BTreeMap<String, String>;

pub(super) async fn owners() -> Owners {
    lookups::users()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|u| {
            let name = u.data.name.or(u.data.email).unwrap_or_else(|| u.id.clone());
            (u.id, name)
        })
        .collect()
}

#[component]
pub(super) fn CaptureFilters(
    mut draft: Signal<RequestCaptureSearchData>,
    conversation: bool,
    names: Names,
    users: Owners,
    onsearch: EventHandler<RequestCaptureSearchData>,
) -> Element {
    let mut invalid = use_signal(|| false);
    let query = draft.read();
    let value = |id: &Option<String>| id.clone().unwrap_or_default();
    let storage = query
        .archived
        .map_or("", |a| if a { "archived" } else { "current" });
    rsx! {
        form { class: "capture-filters", onsubmit: move |event| {
            event.prevent_default();
            let mut q = draft.peek().clone();
            q.search = q.search.trim().to_owned();
            invalid.set(!q.is_valid());
            if q.is_valid() { onsearch.call(q); }
        },
            SearchInput { label: if conversation { "Search this conversation" } else { "Search prompts and responses" }, value: query.search.clone(),
                oninput: move |v| draft.write().search = v }
            IdFilter { label: "Model", value: value(&query.model), options: names.model_options(),
                onchange: move |v| draft.write().model = v }
            IdFilter { label: "User", value: value(&query.user_id), options: users.into_iter().collect::<Vec<_>>(),
                onchange: move |v| draft.write().user_id = v }
            IdFilter { label: "Team", value: value(&query.team), options: names.team_options(),
                onchange: move |v| draft.write().team = v }
            IdFilter { label: "Key", value: value(&query.key), options: names.key_options(),
                onchange: move |v| draft.write().key = v }
            FilterSelect { label: "Storage", all: "Any storage", value: storage, options: vec![
                ("current".into(), "Current".into()), ("archived".into(), "Archived".into())],
                onchange: move |v: String| draft.write().archived = match v.as_str() { "current" => Some(false), "archived" => Some(true), _ => None } }
            button { class: "button primary", r#type: "submit", "Search" }
            if invalid() {
                p { role: "alert", class: "field-error", "Use a valid ID for each filter and up to 128 bytes of single-line search text." }
            }
        }
    }
}

#[component]
fn IdFilter(
    label: &'static str,
    value: String,
    options: Vec<(String, String)>,
    onchange: EventHandler<Option<String>>,
) -> Element {
    // A deleted model, user or key can still own retained captures.
    let list = format!("capture-{}", label.to_lowercase());
    let placeholder = format!("All {}s", label.to_lowercase());
    rsx! {
        input { r#type: "text", aria_label: label, placeholder, list: "{list}", value, maxlength: 128,
            oninput: move |e| { let v = e.value(); onchange.call((!v.is_empty()).then_some(v)); } }
        datalist { id: list, for (id, name) in options { option { key: "{id}", value: id, "{name}" } } }
    }
}
