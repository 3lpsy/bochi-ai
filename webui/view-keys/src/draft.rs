use super::expiry::Expiry;
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::parse_money;
use bochi_ai_wire_keys::native::{
    VirtualKeyData, VirtualKeyEditFields, VirtualKeyOptionsData, VirtualKeyStoreData,
};
use chrono::{DateTime, Utc};

/// What the operator typed on the key form, as text, before it becomes a request.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeyDraft {
    pub alias: String,
    pub team: String,
    pub owner: String,
    pub all_models: bool,
    pub models: Vec<String>,
    pub limit: String,
    pub budget: String,
    pub expiry: Expiry,
    pub expiry_date: String,
    /// The stored expiry day on an edit; leaving it untouched keeps the stored instant.
    pub kept_date: String,
}

/// The checked draft in wire types.
pub(crate) struct KeyRequest {
    pub team: String,
    pub models: Vec<String>,
    pub options: VirtualKeyOptionsData,
}

impl KeyDraft {
    pub(crate) fn blank() -> Self {
        Self {
            alias: String::new(),
            team: String::new(),
            owner: String::new(),
            all_models: true,
            models: Vec::new(),
            limit: String::new(),
            budget: String::new(),
            expiry: Expiry::Never,
            expiry_date: String::new(),
            kept_date: String::new(),
        }
    }

    pub(crate) fn from_key(key: &VirtualKeyData) -> Self {
        let all = key
            .models
            .iter()
            .any(|m| m == "*" || m == "all-team-models");
        Self {
            alias: key.key_alias.clone(),
            team: key.team_id.clone(),
            owner: key.user_id.clone().unwrap_or_default(),
            all_models: all,
            models: if all { Vec::new() } else { key.models.clone() },
            limit: key
                .max_budget_micros
                .map(bochi_ai_webui_format::usd_from_micros)
                .unwrap_or_default(),
            budget: key.budget_id.clone().unwrap_or_default(),
            expiry: if key.expires_at.is_some() {
                Expiry::Custom
            } else {
                Expiry::Never
            },
            expiry_date: day(key.expires_at),
            kept_date: day(key.expires_at),
        }
    }

    /// Checks every field and reports each problem on its wire field name.
    pub(crate) fn check(&self, now: DateTime<Utc>) -> Result<KeyRequest, FieldErrors> {
        let mut errors = FieldErrors::default();
        let alias = self.alias.trim();
        if alias.is_empty() {
            errors.insert("key_alias", "Name the key after the app that uses it.");
        } else if alias.len() > 256 || alias.chars().any(char::is_control) {
            errors.insert("key_alias", "Use up to 256 characters on one line.");
        }
        if self.team.is_empty() {
            errors.insert("team_id", "Choose the team this key belongs to.");
        }
        if !self.all_models && self.models.is_empty() {
            errors.insert(
                "models",
                "Pick at least one model, or allow all team models.",
            );
        }
        let limit = parse_money(&self.limit).unwrap_or_else(|message| {
            errors.insert("max_budget_micros", message);
            None
        });
        let kept = self.expiry == Expiry::Custom
            && !self.kept_date.is_empty()
            && self.expiry_date == self.kept_date;
        let expires = if kept {
            None
        } else {
            let resolved = self.expiry.resolve(&self.expiry_date, now);
            Some(resolved.unwrap_or_else(|message| {
                errors.insert("expires_at", message);
                None
            }))
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        let some = |text: &str| Some(Some(text.to_owned()).filter(|t| !t.is_empty()));
        Ok(KeyRequest {
            team: self.team.clone(),
            models: if self.all_models {
                vec!["*".into()]
            } else {
                self.models.clone()
            },
            options: VirtualKeyOptionsData {
                key_alias: Some(alias.to_owned()),
                max_budget_micros: Some(limit),
                user_id: some(&self.owner),
                blocked: None,
                budget_id: some(&self.budget),
                expires_at: expires,
            },
        })
    }
}

fn day(at: Option<DateTime<Utc>>) -> String {
    at.map(|at| at.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

impl KeyRequest {
    pub(crate) fn create(self) -> VirtualKeyStoreData {
        VirtualKeyStoreData {
            team_id: self.team,
            models: self.models,
            options: self.options,
        }
    }
    /// Edits keep the team; the rest is sent whole so the stored key matches the form.
    pub(crate) fn edit(self) -> VirtualKeyEditFields {
        VirtualKeyEditFields {
            team_id: None,
            models: Some(self.models),
            options: self.options,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::KeyDraft;
    use chrono::{TimeZone, Utc};

    #[test]
    fn a_blank_draft_names_each_missing_field() {
        let now = Utc.with_ymd_and_hms(2026, 12, 5, 0, 0, 0).unwrap();
        let mut draft = KeyDraft::blank();
        draft.all_models = false;
        draft.limit = "ten".into();
        let errors = draft.check(now).err().unwrap();
        for field in ["key_alias", "team_id", "models", "max_budget_micros"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        draft.alias = "workbench".into();
        draft.team = "engineering".into();
        draft.all_models = true;
        draft.limit = "60".into();
        let request = draft.check(now).ok().unwrap();
        assert_eq!(request.models, vec!["*".to_string()]);
        assert_eq!(request.options.max_budget_micros, Some(Some(60_000_000)));
        assert_eq!(request.options.user_id, Some(None));
    }
}
