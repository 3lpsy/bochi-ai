use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::{count_text, parse_count};
use bochi_ai_wire_policy::TeamPolicyConfigData;

/// One numeric field: its wire name, label, unit, help and the range the backend accepts.
/// An optional field left empty is unlimited.
pub(crate) struct Limit {
    pub field: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub help: &'static str,
    pub min: u64,
    pub max: u64,
    pub optional: bool,
}

/// Ranges match the validators on `TeamPolicyConfigData`.
pub(crate) const LIMITS: [Limit; 4] = [
    Limit {
        field: "rpm",
        label: "Requests per minute",
        unit: "req/min",
        help: "Requests the whole team may start each minute. Empty means unlimited.",
        min: 1,
        max: 1_000_000,
        optional: true,
    },
    Limit {
        field: "tpm",
        label: "Tokens per minute",
        unit: "tok/min",
        help: "Input plus output tokens the team may use each minute. Empty means unlimited.",
        min: 1,
        max: 1_000_000_000,
        optional: true,
    },
    Limit {
        field: "concurrency",
        label: "Concurrent requests",
        unit: "at once",
        help: "Requests in flight at once across the team's keys. Empty means unlimited.",
        min: 1,
        max: 10_000,
        optional: true,
    },
    Limit {
        field: "retries",
        label: "Retries before first byte",
        unit: "retries",
        help: "Times the gateway tries another target before any output reaches the caller. 0 to 5.",
        min: 0,
        max: 5,
        optional: false,
    },
];

/// The policy form as typed: the four numbers as text, in `LIMITS` order, and the two switches.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PolicyDraft {
    pub team: String,
    pub limits: [String; 4],
    pub allow_hosted: bool,
    pub guard_credentials: bool,
}

impl PolicyDraft {
    pub(crate) fn from_config(team: &str, config: &TeamPolicyConfigData) -> Self {
        let text = |v: Option<u32>| v.map(count_text).unwrap_or_default();
        Self {
            team: team.to_owned(),
            limits: [
                text(config.rpm),
                text(config.tpm),
                text(config.concurrency),
                count_text(config.retries),
            ],
            allow_hosted: config.allow_hosted,
            guard_credentials: config.guard_credentials,
        }
    }

    /// Checks every field and reports each problem on its wire field name (`id` is the team).
    pub(crate) fn check(&self) -> Result<TeamPolicyConfigData, FieldErrors> {
        let mut errors = FieldErrors::default();
        if self.team.is_empty() {
            errors.insert("id", "Choose the team this policy applies to.");
        }
        let mut values = [None::<u64>; 4];
        for (index, limit) in LIMITS.iter().enumerate() {
            let text = self.limits[index].trim();
            if text.is_empty() && limit.optional {
                continue;
            }
            match parse_count(text) {
                Some(n) if (limit.min..=limit.max).contains(&n) => values[index] = Some(n),
                _ => errors.insert(
                    limit.field,
                    format!(
                        "Enter a whole number from {} to {}{}.",
                        limit.min,
                        bochi_ai_webui_format::number(limit.max as i64),
                        if limit.optional {
                            ", or leave it empty"
                        } else {
                            ""
                        }
                    ),
                ),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        // Each value is within its field's range, so the narrowing casts cannot truncate.
        let cap = |v: Option<u64>| v.map(|n| n as u32);
        Ok(TeamPolicyConfigData {
            rpm: cap(values[0]),
            tpm: cap(values[1]),
            concurrency: cap(values[2]),
            retries: values[3].unwrap_or(0) as u8,
            allow_hosted: self.allow_hosted,
            guard_credentials: self.guard_credentials,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PolicyDraft;
    use bochi_ai_wire_policy::TeamPolicyConfigData;

    #[test]
    fn each_limit_is_checked_against_its_range() {
        let mut draft = PolicyDraft::from_config("", &TeamPolicyConfigData::default());
        draft.limits = ["0".into(), "1,000,000,001".into(), "ten".into(), "6".into()];
        let errors = draft.check().err().unwrap();
        for field in ["id", "rpm", "tpm", "concurrency", "retries"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        draft.team = "search".into();
        draft.limits = ["120".into(), "1,000,000".into(), "4".into(), "0".into()];
        draft.guard_credentials = true;
        let config = draft.check().unwrap();
        assert_eq!(
            (config.rpm, config.tpm, config.concurrency, config.retries),
            (Some(120), Some(1_000_000), Some(4), 0)
        );
        assert!(config.guard_credentials && !config.allow_hosted);
    }

    #[test]
    fn empty_limits_are_unlimited_but_retries_stay_required() {
        let mut draft = PolicyDraft::from_config("search", &TeamPolicyConfigData::default());
        draft.limits = [" ".into(), String::new(), String::new(), "2".into()];
        let config = draft.check().unwrap();
        assert_eq!(
            (config.rpm, config.tpm, config.concurrency),
            (None, None, None)
        );
        assert_eq!(PolicyDraft::from_config("search", &config).limits[0], "");
        draft.limits[3] = String::new();
        assert!(draft.check().err().unwrap().get("retries").is_some());
    }
}
