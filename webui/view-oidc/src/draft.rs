use bochi_ai_webui_client::FieldErrors;
use bochi_ai_wire_session::{
    ConsoleRole, OidcGroupMappingData, OidcIssuerConfigData, OidcIssuerConfigUpdateData,
};

/// One group mapping as typed. `team` is empty for gateway admins, who span every team.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MappingDraft {
    /// Stable UI key so removing a row never shifts sibling DOM state.
    #[serde(default)]
    pub id: u64,
    pub group: String,
    pub role: ConsoleRole,
    pub team: String,
}

/// The OIDC form as typed. `secret` is sent only when the operator enters a new one.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct OidcDraft {
    pub enabled: bool,
    pub display_name: String,
    pub issuer: String,
    pub client_id: String,
    #[serde(skip)]
    pub secret: String,
    pub scopes: String,
    pub ca_pem: String,
    pub groups_claim: String,
    pub organization: String,
    pub mappings: Vec<MappingDraft>,
}

pub(crate) const DISPLAY_NAME_MAX: usize = 40;

impl OidcDraft {
    pub(crate) fn from_config(config: OidcIssuerConfigData) -> Self {
        Self {
            enabled: config.enabled,
            display_name: config.display_name.unwrap_or_default(),
            issuer: config.issuer,
            client_id: config.client_id,
            secret: String::new(),
            scopes: config.scopes,
            ca_pem: config.ca_pem.unwrap_or_default(),
            groups_claim: config.groups_claim,
            organization: config.zitadel_organization_id.unwrap_or_default(),
            mappings: config
                .mappings
                .into_iter()
                .enumerate()
                .map(|(index, m)| MappingDraft {
                    id: index as u64 + 1,
                    group: m.group,
                    role: m.role,
                    team: m.team_id.unwrap_or_default(),
                })
                .collect(),
        }
    }

    /// True on initial save (`None`) or whenever `issuer` or `client_id` changed.
    pub(crate) fn is_secret_required(&self, saved_identity: Option<(&str, &str)>) -> bool {
        match saved_identity {
            None => true,
            Some((issuer, client_id)) => {
                self.issuer.trim() != issuer || self.client_id.trim() != client_id
            }
        }
    }

    /// Checks the fields the backend would refuse, keyed by wire field (`mappings.<n>.<field>`).
    pub(crate) fn check(
        &self,
        saved_identity: Option<(&str, &str)>,
    ) -> Result<OidcIssuerConfigUpdateData, FieldErrors> {
        let mut errors = FieldErrors::default();
        let text = |value: &str| value.trim().to_owned();
        let some = |value: &str| Some(value.trim().to_owned()).filter(|v| !v.is_empty());
        let name = self.display_name.trim();
        if name.chars().count() > DISPLAY_NAME_MAX || name.chars().any(char::is_control) {
            errors.insert(
                "display_name",
                format!("Use up to {DISPLAY_NAME_MAX} characters on one line."),
            );
        }
        let issuer = self.issuer.trim();
        if !issuer.starts_with("https://")
            || issuer.len() <= 8
            || issuer.contains(char::is_whitespace)
            || issuer.contains(['?', '#'])
        {
            errors.insert(
                "issuer",
                "Enter the issuer's https:// address, without a query.",
            );
        }
        if self.client_id.trim().is_empty() {
            errors.insert(
                "client_id",
                "Enter the client ID from the identity provider.",
            );
        }
        if self.is_secret_required(saved_identity) && self.secret.trim().is_empty() {
            errors.insert(
                "client_secret",
                if saved_identity.is_none() {
                    "Enter the client secret from the identity provider."
                } else {
                    "Re-enter the client secret after changing the issuer or client ID."
                },
            );
        }
        if !self.scopes.split_ascii_whitespace().any(|s| s == "openid") {
            errors.insert("scopes", "Include the openid scope.");
        }
        if self.groups_claim.trim().is_empty() {
            errors.insert(
                "groups_claim",
                "Name the claim that lists the user's groups.",
            );
        }
        for (index, mapping) in self.mappings.iter().enumerate() {
            if mapping.group.trim().is_empty() {
                errors.insert(format!("mappings.{index}.group"), "Enter the group name.");
            }
            if mapping.role != ConsoleRole::GatewayAdmin && mapping.team.is_empty() {
                errors.insert(
                    format!("mappings.{index}.team_id"),
                    "Members and team admins need a team.",
                );
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(OidcIssuerConfigUpdateData {
            config: OidcIssuerConfigData {
                enabled: self.enabled,
                display_name: some(name),
                issuer: issuer.to_owned(),
                client_id: text(&self.client_id),
                groups_claim: text(&self.groups_claim),
                zitadel_organization_id: some(&self.organization),
                ca_pem: some(&self.ca_pem),
                scopes: text(&self.scopes),
                mappings: self
                    .mappings
                    .iter()
                    .map(|m| OidcGroupMappingData {
                        group: text(&m.group),
                        team_id: (m.role != ConsoleRole::GatewayAdmin).then(|| m.team.clone()),
                        role: m.role.clone(),
                    })
                    .collect(),
            },
            client_secret: some(&self.secret),
        })
    }
}

/// Drops errors for a removed mapping row and shifts higher mapping indices down by one.
pub(crate) fn remap_mapping_errors(errors: &FieldErrors, removed: usize) -> FieldErrors {
    let mut next = FieldErrors::default();
    for (field, message) in errors.iter() {
        if let Some(rest) = field.strip_prefix("mappings.")
            && let Some((index, tail)) = rest.split_once('.')
            && let Ok(i) = index.parse::<usize>()
        {
            if i == removed {
                continue;
            }
            let shifted = if i > removed { i - 1 } else { i };
            next.insert(format!("mappings.{shifted}.{tail}"), message);
        } else {
            next.insert(field, message);
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::{MappingDraft, OidcDraft, remap_mapping_errors};
    use bochi_ai_webui_client::FieldErrors;
    use bochi_ai_wire_session::{ConsoleRole, OidcIssuerConfigData};

    #[test]
    fn checks_name_each_field_and_admins_drop_their_team() {
        let mut draft = OidcDraft::from_config(OidcIssuerConfigData::default());
        draft.issuer = "http://login.example".into();
        draft.display_name = "x".repeat(41);
        draft.mappings.push(MappingDraft {
            id: 1,
            group: " ".into(),
            role: ConsoleRole::Member,
            team: String::new(),
        });
        let errors = draft.check(None).err().unwrap();
        for field in [
            "issuer",
            "client_id",
            "client_secret",
            "display_name",
            "mappings.0.group",
            "mappings.0.team_id",
        ] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        draft.issuer = "https://login.example".into();
        draft.client_id = "console".into();
        draft.display_name = " Example ID ".into();
        draft.mappings[0] = MappingDraft {
            id: 1,
            group: "operators".into(),
            role: ConsoleRole::GatewayAdmin,
            team: "stale".into(),
        };
        let saved = Some(("https://login.example", "console"));
        let update = draft.check(saved).unwrap();
        assert_eq!(update.config.display_name.as_deref(), Some("Example ID"));
        assert_eq!(update.config.mappings[0].team_id, None);
        assert!(update.client_secret.is_none());
        // Changing issuer or client_id requires re-entering the secret.
        draft.client_id = "console-v2".into();
        let changed = draft.check(saved).err().unwrap();
        assert!(changed.get("client_secret").is_some());
        draft.secret = "top-secret".into();
        assert_eq!(
            draft.check(saved).unwrap().client_secret.as_deref(),
            Some("top-secret")
        );
    }

    #[test]
    fn removing_a_mapping_drops_its_errors_and_shifts_following_rows() {
        let mut errors = FieldErrors::default();
        for (k, v) in [
            ("issuer", "bad"),
            ("mappings.0.group", "g0"),
            ("mappings.1.group", "g1"),
            ("mappings.2.team_id", "t2"),
        ] {
            errors.insert(k, v);
        }
        let remapped = remap_mapping_errors(&errors, 1);
        assert_eq!(
            (remapped.get("issuer"), remapped.get("mappings.0.group")),
            (Some("bad"), Some("g0"))
        );
        assert_eq!(
            (
                remapped.get("mappings.1.team_id"),
                remapped.get("mappings.1.group")
            ),
            (Some("t2"), None)
        );
        assert_eq!(remapped.get("mappings.2.team_id"), None);
    }
}
