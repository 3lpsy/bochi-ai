use bochi_ai_wire_providers::{
    ProviderAuth, ProviderAuthStyle, ProviderCatalogEntryData, ProviderConfigData, ProviderKind,
};

pub(crate) const AUTHS: [ProviderAuth; 4] = [
    ProviderAuth::None,
    ProviderAuth::Bearer,
    ProviderAuth::AnthropicApiKey,
    ProviderAuth::GoogleApiKey,
];

pub(crate) const fn kind_label(kind: ProviderKind) -> &'static str {
    match kind {
        ProviderKind::Compatible => "OpenAI-compatible",
        ProviderKind::Codex => "ChatGPT subscription",
        ProviderKind::Claude => "Claude subscription",
        ProviderKind::Antigravity => "Google Antigravity",
    }
}

pub(crate) const fn is_subscription(kind: ProviderKind) -> bool {
    kind.is_subscription()
}

pub(crate) const fn auth_name(auth: ProviderAuth) -> &'static str {
    match auth {
        ProviderAuth::None => "none",
        ProviderAuth::Bearer => "bearer",
        ProviderAuth::AnthropicApiKey => "anthropic_api_key",
        ProviderAuth::GoogleApiKey => "google_api_key",
    }
}

pub(crate) fn auth_from_name(name: &str) -> Option<ProviderAuth> {
    AUTHS.into_iter().find(|auth| auth_name(*auth) == name)
}

pub(crate) const fn auth_label(auth: ProviderAuth) -> &'static str {
    match auth {
        ProviderAuth::None => "No credential",
        ProviderAuth::Bearer => "Bearer token",
        ProviderAuth::AnthropicApiKey => "Anthropic API key",
        ProviderAuth::GoogleApiKey => "Google API key",
    }
}

/// How the operator gives the gateway access, as the list and detail pages say it.
pub(crate) const fn access_label(kind: ProviderKind, auth: ProviderAuth) -> &'static str {
    match style(kind, auth) {
        ProviderAuthStyle::Subscription => "Subscription sign-in",
        ProviderAuthStyle::ApiKey => "API key",
        ProviderAuthStyle::None => "No credential",
    }
}

pub(crate) const fn style(kind: ProviderKind, auth: ProviderAuth) -> ProviderAuthStyle {
    match auth {
        _ if kind.is_subscription() => ProviderAuthStyle::Subscription,
        ProviderAuth::None => ProviderAuthStyle::None,
        _ => ProviderAuthStyle::ApiKey,
    }
}

/// The catalog tile a record most likely came from: same kind and base URL. Records keep no
/// tile reference, so a compatible provider on a custom URL falls back to its kind's label.
pub(crate) fn catalog_label(
    provider: &ProviderConfigData,
    catalog: &[ProviderCatalogEntryData],
) -> String {
    let base = provider
        .base_url
        .as_deref()
        .map(|url| url.trim_end_matches('/'));
    catalog
        .iter()
        .find(|entry| {
            entry.kind == provider.kind
                && (is_subscription(entry.kind)
                    || (base.is_some() && entry.base_url.as_deref() == base))
        })
        .map_or_else(
            || kind_label(provider.kind).to_owned(),
            |entry| entry.name.clone(),
        )
}

/// Record IDs share the URL with `/providers/new` and the static server, so those are refused too.
pub(crate) fn id_problem(id: &str) -> Option<&'static str> {
    if id.is_empty() {
        Some("Give the provider an ID, for example openai-api.")
    } else if !bochi_ai_wire_meta::is_catalog_id(id) || id.contains('.') {
        Some("Use up to 128 letters, digits, dashes or underscores.")
    } else if id == "new" {
        Some("\"new\" is reserved. Pick another ID.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: ProviderKind, base: Option<&str>) -> ProviderCatalogEntryData {
        ProviderCatalogEntryData {
            id: id.into(),
            kind,
            name: format!("{id} tile"),
            description: String::new(),
            auth_style: ProviderAuthStyle::None,
            auth: ProviderAuth::None,
            base_url: base.map(Into::into),
            base_url_template: None,
            base_url_required: false,
            metered: false,
            lists_models: true,
            plans: Vec::new(),
            sign_in: None,
        }
    }

    fn provider(kind: ProviderKind, base: Option<&str>) -> ProviderConfigData {
        ProviderConfigData {
            name: None,
            kind,
            base_url: base.map(Into::into),
            enabled: true,
            auth: ProviderAuth::Bearer,
            metered: true,
            oauth_client_id: None,
            redirect_uri: None,
        }
    }

    #[test]
    fn records_find_their_tile_by_kind_and_url() {
        let catalog = [
            entry("claude", ProviderKind::Claude, None),
            entry(
                "openai",
                ProviderKind::Compatible,
                Some("https://api.openai.com/v1"),
            ),
        ];
        let label = |p| catalog_label(&p, &catalog);
        assert_eq!(label(provider(ProviderKind::Claude, None)), "claude tile");
        assert_eq!(
            label(provider(
                ProviderKind::Compatible,
                Some("https://api.openai.com/v1/")
            )),
            "openai tile"
        );
        assert_eq!(
            label(provider(
                ProviderKind::Compatible,
                Some("https://llm.example/v1")
            )),
            "OpenAI-compatible"
        );
    }

    #[test]
    fn ids_that_collide_with_routes_are_refused() {
        assert!(id_problem("openai-api").is_none());
        for bad in ["", "new", "a.b", "a:b", "a b"] {
            assert!(id_problem(bad).is_some(), "{bad}");
        }
        for auth in AUTHS {
            assert_eq!(auth_from_name(auth_name(auth)), Some(auth));
        }
    }
}
