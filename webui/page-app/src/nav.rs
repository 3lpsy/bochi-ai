use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// One sidebar link: its path, label and the SVG path data of its 22px icon.
pub(crate) struct NavLink {
    pub to: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
}

const fn link(to: &'static str, label: &'static str, icon: &'static str) -> NavLink {
    NavLink { to, label, icon }
}

const OVERVIEW: &str = "M3 3h6v6H3zM13 3h6v10h-6zM3 13h6v6H3zM13 17h6";
const PLAYGROUND: &str = "m7 4 12 7-12 7z";
const MODELS: &str = "m3 7 8-4 8 4-8 4zM3 11l8 4 8-4M3 15l8 4 8-4";
const PROVIDERS: &str = "M7 3v5m8-5v5M5 8h12v2a6 6 0 0 1-6 6v4";
const SUBSCRIPTIONS: &str = "M4.5 4h13a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM5 15c.5-3 5.5-3 6 0m2-6h4m-4 4h4M8 7a2 2 0 1 1 0 4 2 2 0 0 1 0-4z";
const POOLS: &str = "M4 11h4c4 0 2-6 6-6h4m-3-3 3 3-3 3M8 11c4 0 2 6 6 6h4m-3-3 3 3-3 3";
const QUOTAS: &str = "M3 15a8 8 0 0 1 16 0M11 15l4-5M6 15h1m8 0h1";
const KEYS: &str = "M7.5 3.5a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9zM11 11l8 8 2-2-2-2-2 1-1-2";
const TEAMS: &str = "M8 5a3 3 0 1 1 0 6 3 3 0 0 1 0-6zM2 18v-1a6 6 0 0 1 12 0v1m0-13a3 3 0 0 1 0 6m2 2a5 5 0 0 1 4 5";
const USERS: &str = "M11 3.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7zM4 19v-1a7 7 0 0 1 14 0v1";
const BUDGETS: &str =
    "M5 5h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM3 9h16m-7 5h4";
const POLICIES: &str = "M3 5h16M3 11h16M3 17h16M7 3v4m7 2v4m-5 2v4";
const USAGE: &str = "M3 3v16h16M7 15V9m5 6V5m5 10v-4";
const REQUESTS: &str =
    "M5 3h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM7 7h8m-8 4h8m-8 4h5";
const AUDIT: &str = "M11 3a8 8 0 1 1 0 16 8 8 0 0 1 0-16zM11 7v4l3 2M3 11H1";
const OIDC: &str = "m11 2 7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V5zm-3 9 2 2 4-5";
const SETTINGS: &str = "m11 2 3 2 4 1 1 4 1 2-2 3-1 4-4 1-2 1-3-2-4-1-1-4-1-2 2-3 1-4 4-1zM11 8a3 3 0 1 1 0 6 3 3 0 0 1 0-6z";
const REFERENCE: &str =
    "M3 4h4c2 0 4 1 4 2 1-1 2-2 4-2h4v14h-4c-2 0-3 1-4 2-1-1-2-2-4-2H3zM11 6v13";
pub(crate) const COLLAPSE: &str =
    "M4 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 4v14m7-10-3 3 3 3";
pub(crate) const CLOSE: &str = "m5 5 12 12M17 5 5 17";

/// The sidebar: what happens (Observe), what is served (Models), who may call it (Access), then settings.
pub(crate) const NAV: &[(&str, &[NavLink])] = &[
    (
        "Observe",
        &[
            link("/", "Overview", OVERVIEW),
            link("/requests", Resource::Requests.plural(), REQUESTS),
            link("/usage", "Usage", USAGE),
            link("/audit", "Audit log", AUDIT),
        ],
    ),
    (
        "Models",
        &[
            link("/models", Resource::Models.plural(), MODELS),
            link("/providers", Resource::Providers.plural(), PROVIDERS),
            link(
                "/subscriptions",
                Resource::Subscriptions.plural(),
                SUBSCRIPTIONS,
            ),
            link("/pools", Resource::Pools.plural(), POOLS),
            link("/quotas", Resource::Quotas.plural(), QUOTAS),
            link("/playground", "Playground", PLAYGROUND),
        ],
    ),
    (
        "Access",
        &[
            link("/keys", Resource::Keys.plural(), KEYS),
            link("/teams", Resource::Teams.plural(), TEAMS),
            link("/users", Resource::Users.plural(), USERS),
            link("/budgets", Resource::Budgets.plural(), BUDGETS),
            link("/policies", Resource::Policies.plural(), POLICIES),
        ],
    ),
    (
        "Settings",
        &[
            link("/settings", "Gateway settings", SETTINGS),
            link("/oidc", "OIDC sign-in", OIDC),
            link("/reference", "API reference", REFERENCE),
        ],
    ),
];

/// A nav link is current on its own page and on every page beneath it, such as `/keys/new`.
pub(crate) fn is_current(path: &str, link: &str) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    path == link || (link != "/" && path.starts_with(link) && path[link.len()..].starts_with('/'))
}

/// A 22px stroke icon in `currentColor`, so the active link tints it without filters.
#[component]
pub(crate) fn NavIcon(d: &'static str) -> Element {
    rsx! {
        svg {
            view_box: "0 0 22 22",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.55",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d }
        }
    }
}

/// The grouped links. `onnavigate` closes the mobile drawer.
#[component]
pub(crate) fn SiteNav(onnavigate: EventHandler<()>) -> Element {
    let route = router().full_route_string();
    rsx! {
        nav { class: "site-nav", aria_label: "Gateway",
            for (group, items) in NAV.iter() {
                div { class: "nav-group", key: "{group}", role: "group", aria_label: "{group}",
                    div { class: "nav-caption", "{group}" }
                    for item in items.iter() {
                        Link {
                            key: "{item.to}",
                            to: item.to,
                            title: item.label,
                            onclick: move |_| onnavigate.call(()),
                            aria_current: is_current(&route, item.to).then_some(if route == item.to { "page" } else { "location" }),
                            NavIcon { d: item.icon }
                            span { class: "nav-text", "{item.label}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NAV, is_current};

    #[test]
    fn links_are_current_beneath_their_page_only() {
        assert!(is_current("/requests?tab=full", "/requests"));
        assert!(is_current("/keys/vk-1/edit", "/keys"));
        assert!(!is_current("/keysmith", "/keys"));
        assert!(!is_current("/keys", "/"));
        assert!(is_current("/", "/"));
    }

    #[test]
    fn every_link_appears_once() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, items) in NAV {
            for item in *items {
                assert!(seen.insert(item.to), "{} twice", item.to);
            }
        }
    }
}
