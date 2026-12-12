use super::labels::{auth_from_name, auth_name, id_problem, is_subscription, style};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_wire_providers::{
    ProviderAuthStyle, ProviderCatalogEntryData, ProviderConfigData, ProviderKind,
    is_provider_token,
};

/// What the operator typed on the provider form, as text, before it becomes a record.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ProviderDraft {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub base_url_required: bool,
    /// The catalog's URL shape for an endpoint that differs per customer; empty otherwise.
    #[serde(default)]
    pub base_url_template: String,
    pub auth: String,
    pub metered: bool,
    pub enabled: bool,
    /// Sent once after the record is created; editing sets keys from the detail page.
    #[serde(skip)]
    pub api_key: String,
    pub oauth_client_id: String,
    pub redirect_uri: String,
}

/// The checked draft: the record, plus the API key to store after creating it.
pub(crate) struct ProviderRequest {
    pub id: String,
    pub config: ProviderConfigData,
    pub api_key: Option<String>,
}

impl ProviderDraft {
    pub(crate) fn from_entry(entry: &ProviderCatalogEntryData) -> Self {
        Self {
            id: entry.id.clone(),
            name: entry.name.clone(),
            kind: entry.kind,
            base_url: entry.base_url.clone().unwrap_or_default(),
            base_url_required: entry.base_url_required,
            base_url_template: entry.base_url_template.clone().unwrap_or_default(),
            auth: auth_name(entry.auth).into(),
            metered: entry.metered,
            enabled: true,
            api_key: String::new(),
            oauth_client_id: String::new(),
            redirect_uri: String::new(),
        }
    }

    pub(crate) fn from_record(id: &str, p: &ProviderConfigData) -> Self {
        Self {
            id: id.into(),
            name: p.name.clone().unwrap_or_default(),
            kind: p.kind,
            base_url: p.base_url.clone().unwrap_or_default(),
            base_url_required: !is_subscription(p.kind),
            base_url_template: String::new(),
            auth: auth_name(p.auth).into(),
            metered: p.metered,
            enabled: p.enabled,
            api_key: String::new(),
            oauth_client_id: p.oauth_client_id.clone().unwrap_or_default(),
            redirect_uri: p.redirect_uri.clone().unwrap_or_default(),
        }
    }

    /// What the empty base URL field shows: the entry's template, else a generic endpoint.
    pub(crate) fn base_url_example(&self) -> &str {
        match self.base_url_template.as_str() {
            "" => "https://llm.example/v1",
            template => template,
        }
    }

    pub(crate) fn wants_key(&self) -> bool {
        auth_from_name(&self.auth)
            .is_some_and(|auth| style(self.kind, auth) == ProviderAuthStyle::ApiKey)
    }

    /// Checks every field and reports each problem on its wire field name.
    pub(crate) fn check(&self, editing: bool) -> Result<ProviderRequest, FieldErrors> {
        let mut errors = FieldErrors::default();
        if !editing && let Some(problem) = id_problem(self.id.trim()) {
            errors.insert("id", problem);
        }
        let name = self.name.trim();
        if name.len() > 128 || name.chars().any(char::is_control) {
            errors.insert("name", "Use up to 128 characters on one line.");
        }
        let subscription = is_subscription(self.kind);
        let base = self.base_url.trim().trim_end_matches('/');
        if !subscription {
            if base.is_empty() && self.base_url_required {
                errors.insert(
                    "base_url",
                    format!(
                        "Enter the endpoint, for example {}.",
                        self.base_url_example()
                    ),
                );
            } else if base.contains(['<', '>']) {
                errors.insert(
                    "base_url",
                    "Replace the part in angle brackets with your own.",
                );
            } else if !base.is_empty() && !is_https(base) {
                errors.insert(
                    "base_url",
                    "Use an https:// address with no user, query or fragment.",
                );
            }
        }
        let auth = auth_from_name(&self.auth).unwrap_or_default();
        let key = self.api_key.trim();
        if !editing && self.wants_key() && !key.is_empty() && !is_provider_token(key) {
            errors.insert("token", "Paste the key as one line with no spaces.");
        }
        let redirect = self.redirect_uri.trim();
        if subscription && !redirect.is_empty() && !is_redirect(redirect) {
            errors.insert(
                "redirect_uri",
                "Use an https:// address, or http://localhost.",
            );
        }
        let client = self.oauth_client_id.trim();
        if subscription && !client.is_empty() && !bochi_ai_wire_meta::is_catalog_id(client) {
            errors.insert(
                "oauth_client_id",
                "Use letters, digits, dashes or underscores.",
            );
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let some = |text: &str| Some(text.to_owned()).filter(|t| !t.is_empty());
        // Subscription kinds use fixed endpoints, so the gateway refuses a URL, auth or metering.
        let config = ProviderConfigData {
            name: some(name),
            kind: self.kind,
            base_url: if subscription { None } else { some(base) },
            enabled: self.enabled,
            auth: if subscription {
                Default::default()
            } else {
                auth
            },
            metered: !subscription && self.metered,
            oauth_client_id: if subscription { some(client) } else { None },
            redirect_uri: if subscription { some(redirect) } else { None },
        };
        Ok(ProviderRequest {
            id: self.id.trim().to_owned(),
            config,
            api_key: (!editing && self.wants_key())
                .then(|| key.to_owned())
                .filter(|k| !k.is_empty()),
        })
    }
}

fn is_https(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split('/').next().unwrap_or_default();
        !host.is_empty() && !host.contains('@') && !rest.contains(['?', '#', ' '])
    })
}

fn is_redirect(url: &str) -> bool {
    is_https(url)
        || ["http://localhost", "http://127.0.0.1", "http://[::1]"]
            .iter()
            .any(|origin| {
                url.strip_prefix(origin)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
            })
}

#[cfg(test)]
mod tests {
    use super::ProviderDraft;
    use bochi_ai_wire_providers::{ProviderAuth, ProviderKind};

    fn draft(kind: ProviderKind) -> ProviderDraft {
        ProviderDraft {
            id: "openai-api".into(),
            name: "OpenAI API".into(),
            kind,
            base_url: "https://api.openai.com/v1/".into(),
            base_url_required: true,
            base_url_template: String::new(),
            auth: "bearer".into(),
            metered: true,
            enabled: true,
            api_key: "sk-test".into(),
            oauth_client_id: String::new(),
            redirect_uri: String::new(),
        }
    }

    #[test]
    fn a_compatible_draft_keeps_its_key_and_trims_the_url() {
        let request = draft(ProviderKind::Compatible).check(false).ok().unwrap();
        assert_eq!(
            request.config.base_url.as_deref(),
            Some("https://api.openai.com/v1")
        );
        assert_eq!(request.config.auth, ProviderAuth::Bearer);
        assert_eq!(request.api_key.as_deref(), Some("sk-test"));
        assert!(
            draft(ProviderKind::Compatible)
                .check(true)
                .ok()
                .unwrap()
                .api_key
                .is_none()
        );
    }

    #[test]
    fn subscriptions_drop_url_auth_and_metering() {
        let request = draft(ProviderKind::Claude).check(false).ok().unwrap();
        assert_eq!(request.config.base_url, None);
        assert_eq!(request.config.auth, ProviderAuth::None);
        assert!(!request.config.metered && request.api_key.is_none());
    }

    #[test]
    fn each_bad_field_is_named() {
        let mut bad = draft(ProviderKind::Compatible);
        bad.id = "new".into();
        bad.base_url = "http://plain.example".into();
        bad.api_key = "two words".into();
        let errors = bad.check(false).err().unwrap();
        for field in ["id", "base_url", "token"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        let mut sub = draft(ProviderKind::Codex);
        sub.redirect_uri = "http://evil.example/cb".into();
        assert!(sub.check(true).err().unwrap().get("redirect_uri").is_some());
        sub.redirect_uri = "http://localhost:1455/auth/callback".into();
        assert!(sub.check(true).is_ok());
    }

    #[test]
    fn a_template_replaces_the_generic_example_and_is_never_a_value() {
        let mut blank = draft(ProviderKind::Compatible);
        blank.base_url = String::new();
        assert_eq!(blank.base_url_example(), "https://llm.example/v1");
        blank.base_url_template = "https://<workspace>.maas.example/v1".into();
        let errors = blank.check(false).err().unwrap();
        assert!(errors.get("base_url").unwrap().contains("<workspace>"));
        // Pasting the template unfilled is refused: it is not an address.
        blank.base_url = blank.base_url_template.clone();
        assert!(blank.check(false).err().unwrap().get("base_url").is_some());
    }
}
