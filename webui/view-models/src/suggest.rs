use crate::lookups::Destinations;
use crate::target::Target;
use bochi_ai_wire_providers::{ProviderCatalogEntryData, ProviderKind};

/// The target a preset suggests: for its first route the operator has set up, a pool of that
/// subscription kind or a provider matching that catalog entry. `None` when the first such
/// route has several candidates, so the operator picks.
pub(crate) fn suggest(
    routes: &[String],
    catalog: &[ProviderCatalogEntryData],
    have: &Destinations,
) -> Option<Target> {
    for route in routes {
        let Some(entry) = catalog.iter().find(|e| e.id == *route) else {
            continue;
        };
        let found: Vec<Target> = if entry.kind == ProviderKind::Compatible {
            have.direct_providers()
                .filter(|d| {
                    is_entry(
                        entry,
                        d.choice.value.as_str(),
                        d.choice.label.as_str(),
                        d.base_url.as_deref(),
                    )
                })
                .map(|d| Target::Provider(d.choice.value.clone()))
                .collect()
        } else {
            have.pools
                .iter()
                .filter(|d| d.kind == Some(entry.kind))
                .map(|d| Target::Pool(d.choice.value.clone()))
                .collect()
        };
        match found.len() {
            0 => continue,
            1 => return found.into_iter().next(),
            _ => return None,
        }
    }
    None
}

// A provider matches an entry by its endpoint when the entry has a fixed one, else by ID or name.
fn is_entry(
    entry: &ProviderCatalogEntryData,
    id: &str,
    name: &str,
    base_url: Option<&str>,
) -> bool {
    match (&entry.base_url, base_url) {
        (Some(fixed), Some(url)) => url.trim_end_matches('/') == fixed.trim_end_matches('/'),
        (Some(_), None) => false,
        (None, _) => id == entry.id || name.eq_ignore_ascii_case(&entry.name),
    }
}

/// "a Claude subscription pool or Anthropic API", naming each route for the help line.
pub(crate) fn describe(routes: &[String], catalog: &[ProviderCatalogEntryData]) -> Option<String> {
    let names = routes
        .iter()
        .filter_map(|r| catalog.iter().find(|e| e.id == *r))
        .map(|e| match e.kind {
            _ if e.id == "compatible" => "any OpenAI-compatible provider".to_owned(),
            ProviderKind::Compatible => e.name.clone(),
            _ => format!("a {} pool", e.name),
        })
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| names.join(" or "))
}

#[cfg(test)]
mod tests {
    use super::suggest;
    use crate::lookups::{Destination, Destinations};
    use crate::target::Target;
    use bochi_ai_webui_kit_form::Choice;
    use bochi_ai_wire_providers::ProviderKind;

    fn place(id: &str, kind: ProviderKind, base_url: Option<&str>) -> Destination {
        Destination {
            choice: Choice::new(id, id),
            provider: id.into(),
            kind: Some(kind),
            base_url: base_url.map(Into::into),
            ready: None,
            members: 0,
            fallback: None,
            enabled: true,
        }
    }

    #[test]
    fn a_claude_preset_prefers_the_one_claude_pool_then_the_anthropic_api() {
        let catalog = entries();
        let routes = vec!["claude".to_owned(), "anthropic-api".to_owned()];
        let api = place(
            "anthropic",
            ProviderKind::Compatible,
            Some("https://api.anthropic.com/v1"),
        );
        let mut have = Destinations {
            providers: vec![api, place("claude", ProviderKind::Claude, None)],
            pools: vec![],
            loaded: true,
        };
        assert_eq!(
            suggest(&routes, &catalog, &have),
            Some(Target::Provider("anthropic".into()))
        );
        have.pools
            .push(place("claude-max", ProviderKind::Claude, None));
        assert_eq!(
            suggest(&routes, &catalog, &have),
            Some(Target::Pool("claude-max".into()))
        );
        have.pools
            .push(place("claude-pro", ProviderKind::Claude, None));
        assert_eq!(suggest(&routes, &catalog, &have), None);
    }

    fn entries() -> Vec<bochi_ai_wire_providers::ProviderCatalogEntryData> {
        use bochi_ai_wire_providers::{ProviderAuth, ProviderAuthStyle, ProviderCatalogEntryData};
        let entry = |id: &str, kind, base_url: Option<&str>| ProviderCatalogEntryData {
            id: id.into(),
            kind,
            name: id.into(),
            description: String::new(),
            auth_style: ProviderAuthStyle::None,
            auth: ProviderAuth::None,
            base_url: base_url.map(Into::into),
            base_url_template: None,
            base_url_required: false,
            metered: false,
            lists_models: true,
            plans: vec![],
            sign_in: None,
        };
        vec![
            entry("claude", ProviderKind::Claude, None),
            entry(
                "anthropic-api",
                ProviderKind::Compatible,
                Some("https://api.anthropic.com/v1"),
            ),
        ]
    }
}
