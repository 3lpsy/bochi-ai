use bochi_ai_webui_client_records::{lookups, models, pools, providers, subscriptions};
use bochi_ai_webui_paths::Resource;
use std::collections::BTreeMap;

/// What kind of record a request was routed through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RouteKind {
    Account,
    Provider,
    Pool,
}

/// A subscription account, provider or pool a request log names by ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub kind: RouteKind,
    pub name: String,
}

impl Route {
    /// The record's detail page.
    pub(crate) fn detail(&self, id: &str) -> String {
        match self.kind {
            RouteKind::Account => Resource::Subscriptions.detail(id),
            RouteKind::Provider => Resource::Providers.detail(id),
            RouteKind::Pool => Resource::Pools.detail(id),
        }
    }
}

/// Display names for IDs in log and usage rows: team names, key aliases, model IDs and routes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Names {
    pub teams: BTreeMap<String, String>,
    pub keys: BTreeMap<String, String>,
    pub models: Vec<String>,
    /// Accounts, providers and pools by ID. An account wins an ID shared with another kind.
    pub routes: BTreeMap<String, Route>,
    /// The lookups that failed, such as "teams", so the page can say so and offer Retry.
    pub failed: Vec<&'static str>,
    /// True once the lookup pass completed, so drawers know whether `routes` has settled.
    pub loaded: bool,
}

impl Names {
    pub(crate) fn team(&self, id: &str) -> String {
        self.teams.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }
    pub(crate) fn key(&self, id: &str) -> String {
        self.keys.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }
    /// The served-by record's name, or the ID when the lookup failed or the record is gone.
    pub(crate) fn route(&self, id: &str) -> String {
        self.routes
            .get(id)
            .map_or_else(|| id.to_owned(), |route| route.name.clone())
    }
    /// "Could not load teams and keys." when lookups failed, so names and filters are incomplete.
    pub(crate) fn failure(&self) -> Option<String> {
        let (last, rest) = self.failed.split_last()?;
        Some(if rest.is_empty() {
            format!("Could not load {last}.")
        } else {
            format!("Could not load {} and {last}.", rest.join(", "))
        })
    }
    pub(crate) fn key_options(&self) -> Vec<(String, String)> {
        self.keys
            .iter()
            .map(|(id, alias)| (id.clone(), alias.clone()))
            .collect()
    }
    pub(crate) fn model_options(&self) -> Vec<(String, String)> {
        self.models.iter().map(|m| (m.clone(), m.clone())).collect()
    }
    pub(crate) fn team_options(&self) -> Vec<(String, String)> {
        self.teams
            .iter()
            .map(|(id, name)| (id.clone(), name.clone()))
            .collect()
    }
}

/// A record's name, or its ID when it has none.
fn named(id: &str, name: Option<String>) -> String {
    name.filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| id.to_owned())
}

/// Loads every lookup; a failed one leaves its map empty and its noun in `failed`, so the page
/// still shows IDs and says what is missing.
pub(crate) async fn names() -> Names {
    let (teams, keys, models, accounts, providers, pools) = futures_util::join!(
        lookups::teams(),
        lookups::all_keys(None),
        models::choices(),
        subscriptions::choices(),
        providers::choices(),
        pools::choices()
    );
    let mut names = Names {
        loaded: true,
        ..Names::default()
    };
    match teams {
        Ok(rows) => names.teams = rows.into_iter().map(|t| (t.id, t.data.name)).collect(),
        Err(_) => names.failed.push("teams"),
    }
    match keys {
        Ok(rows) => {
            names.keys = rows
                .into_iter()
                .map(|k| (k.data.key.key_id, k.data.key.key_alias))
                .collect();
        }
        Err(_) => names.failed.push("keys"),
    }
    match models {
        Ok(rows) => names.models = rows.into_iter().map(|m| m.id).collect(),
        Err(_) => names.failed.push("models"),
    }
    // Inserted least specific first, so an account's name wins a shared ID.
    let mut add = |id: String, kind: RouteKind, name: String| {
        names.routes.insert(id, Route { kind, name });
    };
    let mut missing = Vec::new();
    match pools {
        Ok(rows) => rows.into_iter().for_each(|p| {
            let name = named(&p.id, p.data.name);
            add(p.id, RouteKind::Pool, name);
        }),
        Err(_) => missing.push("pools"),
    }
    match providers {
        Ok(rows) => rows.into_iter().for_each(|p| {
            let name = named(&p.id, p.data.name);
            add(p.id, RouteKind::Provider, name);
        }),
        Err(_) => missing.push("providers"),
    }
    match accounts {
        Ok(rows) => rows.into_iter().for_each(|a| {
            let name = named(&a.id, a.data.name.or(a.data.email));
            add(a.id, RouteKind::Account, name);
        }),
        Err(_) => missing.push("accounts"),
    }
    names.failed.extend(missing);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_falls_back_to_its_id() {
        let mut names = Names::default();
        let route = Route {
            kind: RouteKind::Account,
            name: "Research Max".into(),
        };
        names.routes.insert("acct-1".into(), route);
        assert_eq!(names.route("acct-1"), "Research Max");
        assert_eq!(names.route("acct-gone"), "acct-gone");
        assert_eq!(named("p", Some("  ".into())), "p");
    }

    #[test]
    fn failed_lookups_read_as_one_sentence() {
        let mut names = Names::default();
        assert_eq!(names.failure(), None);
        names.failed = vec!["teams"];
        assert_eq!(names.failure().as_deref(), Some("Could not load teams."));
        names.failed = vec!["teams", "keys", "accounts"];
        assert_eq!(
            names.failure().as_deref(),
            Some("Could not load teams, keys and accounts.")
        );
    }
}
