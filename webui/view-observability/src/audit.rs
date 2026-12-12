use super::audit_row::{AuditRow, columns, resource_noun};
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_client_usage::audit_events;
use bochi_ai_webui_kit_core::{EmptyState, IconName, PageHeader};
use bochi_ai_webui_kit_form::Switch;
use bochi_ai_webui_kit_table::{DataTable, FilterBar, FilterSelect, Pager, use_query_state};
use bochi_ai_wire_audit::{AUDITED_RESOURCES, AuditEventListParams};
use dioxus::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

const PAGE_SIZE: usize = 50;

async fn directory_actors() -> Vec<(String, String)> {
    lookups::users()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|user| {
            let label = user
                .data
                .name
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .or_else(|| user.data.email.as_deref().filter(|e| !e.trim().is_empty()))
                .unwrap_or(&user.id)
                .to_owned();
            (user.id, label)
        })
        .collect()
}

/// `/audit`: who changed what, newest first. The HTTP requests behind each change, refused ones
/// included, stay behind "Show requests" so a saved change and its transport never share a list.
#[component]
pub fn Audit() -> Element {
    let mut cursors = use_signal(Vec::<i64>::new);
    let mut actor = use_query_state("actor", String::new());
    let mut resource = use_query_state("resource", String::new());
    let mut requests = use_query_state("requests", false);
    let mut actors = use_signal(BTreeSet::<String>::new);
    let users = use_resource(directory_actors);
    let mut events = use_resource(move || {
        let params = AuditEventListParams {
            before: cursors.read().last().copied(),
            limit: Some(PAGE_SIZE as u32),
            actor: Some(actor()).filter(|a| !a.is_empty()),
            resource: Some(resource()).filter(|r| !r.is_empty()),
            changes_only: !requests(),
        };
        async move { audit_events(&params).await }
    });
    // Non-directory actors (such as recovery or deleted users) stay listed once seen.
    use_effect(move || {
        if let Some(Ok(page)) = &*events.read() {
            let seen = page.items.iter().map(|e| e.actor.clone());
            let missing = seen
                .filter(|a| !actors.peek().contains(a))
                .collect::<Vec<_>>();
            if !missing.is_empty() {
                actors.write().extend(missing);
            }
        }
    });
    let loaded = events.read().clone();
    let (rows, next, total, error) = match loaded {
        None => (None, None, 0, None),
        Some(Err(e)) => (None, None, 0, Some(e.to_string())),
        Some(Ok(page)) => (
            Some(
                page.items
                    .into_iter()
                    .map(AuditRow::from)
                    .collect::<Vec<_>>(),
            ),
            page.next_cursor,
            page.total,
            None,
        ),
    };
    let mut restart = move || cursors.write().clear();
    let kinds = AUDITED_RESOURCES
        .iter()
        .map(|k| (k.to_string(), capitalized(&resource_noun(k))))
        .collect::<Vec<_>>();
    let directory_users = users.read().clone().unwrap_or_default();
    let people = actor_options(&directory_users, &actors.read(), &actor());
    rsx! {
        PageHeader {
            title: "Audit log",
            subtitle: "Every change an administrator made, with who and when.",
        }
        FilterBar {
            FilterSelect { label: "Administrator", all: "All administrators", value: actor(), options: people,
                onchange: move |v| { restart(); actor.set(v); } }
            FilterSelect { label: "Resource", all: "All resources", value: resource(), options: kinds,
                onchange: move |v| { restart(); resource.set(v); } }
            Switch { label: "Show requests", checked: requests(), onchange: move |on| { restart(); requests.set(on); } }
        }
        DataTable {
            error,
            onretry: move |_| events.restart(),
            label: "Audit events",
            columns: columns(),
            rows,
            empty: rsx! { EmptyState { title: "No events", body: "Nothing matches these filters yet.", icon: IconName::Search } },
        }
        Pager {
            page: cursors.read().len() + 1,
            page_size: PAGE_SIZE,
            total,
            onpage: move |to: usize| {
                if to > cursors.read().len() + 1 {
                    if let Some(id) = next { cursors.write().push(id); }
                } else {
                    cursors.write().pop();
                }
            },
        }
    }
}

/// Combines directory users, observed actors and the active `?actor=` query so any actor can be selected.
fn actor_options(
    users: &[(String, String)],
    seen: &BTreeSet<String>,
    current: &str,
) -> Vec<(String, String)> {
    let mut map = BTreeMap::<String, String>::new();
    for (id, label) in users {
        map.insert(id.clone(), label.clone());
    }
    for actor in seen {
        map.entry(actor.clone()).or_insert_with(|| actor.clone());
    }
    if !current.is_empty() {
        map.entry(current.to_owned())
            .or_insert_with(|| current.to_owned());
    }
    map.into_iter().collect()
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::actor_options;
    use std::collections::BTreeSet;

    #[test]
    fn actor_filter_includes_directory_users_seen_actors_and_url_actor() {
        let users = vec![("u-ada".into(), "Ada Lovelace".into())];
        let seen = BTreeSet::from(["recovery".to_owned(), "u-ada".to_owned()]);
        let options = actor_options(&users, &seen, "deleted-admin");
        assert_eq!(
            options,
            vec![
                ("deleted-admin".into(), "deleted-admin".into()),
                ("recovery".into(), "recovery".into()),
                ("u-ada".into(), "Ada Lovelace".into()),
            ]
        );
    }
}
