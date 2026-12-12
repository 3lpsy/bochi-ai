use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::parse_money;
use bochi_ai_webui_paths::id_problem;
use bochi_ai_wire_directory::native::{BudgetData, BudgetEditData, BudgetStoreData};

/// What the operator typed on the budget form, before it becomes a request.
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct BudgetDraft {
    pub id: String,
    pub name: String,
    pub cap: String,
    pub alert: String,
}

impl BudgetDraft {
    pub(crate) fn from_budget(id: &str, budget: &BudgetData) -> Self {
        let text = |m: Option<i64>| {
            m.map(bochi_ai_webui_format::usd_from_micros)
                .unwrap_or_default()
        };
        Self {
            id: id.to_owned(),
            name: budget.name.clone().unwrap_or_default(),
            cap: text(budget.max_budget_micros),
            alert: text(budget.soft_budget_micros),
        }
    }

    /// Checks every field and reports each problem on its wire field name.
    pub(crate) fn check(&self, creating: bool) -> Result<(String, BudgetEditData), FieldErrors> {
        let mut errors = FieldErrors::default();
        let id = self.id.trim();
        if creating && let Some(problem) = id_problem(id) {
            errors.insert("id", problem);
        }
        let name = self.name.trim();
        if name.is_empty() {
            errors.insert("name", "Name the budget, for example Research monthly.");
        } else if name.len() > 256 || name.chars().any(char::is_control) {
            errors.insert("name", "Use up to 256 characters on one line.");
        }
        let mut money = |text: &str, field: &str| {
            parse_money(text).unwrap_or_else(|message| {
                errors.insert(field, message);
                None
            })
        };
        let cap = money(&self.cap, "max_budget_micros");
        let alert = money(&self.alert, "soft_budget_micros");
        if cap.is_none() && alert.is_none() && errors.get("max_budget_micros").is_none() {
            errors.insert(
                "max_budget_micros",
                "Set a cap, an alert threshold or both.",
            );
        }
        if let (Some(cap), Some(alert)) = (cap, alert)
            && alert > cap
        {
            errors.insert("soft_budget_micros", "The alert must not be above the cap.");
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok((
            id.to_owned(),
            BudgetEditData {
                name: Some(Some(name.to_owned())),
                max_budget_micros: Some(cap),
                soft_budget_micros: Some(alert),
                archived: None,
            },
        ))
    }
}

pub(crate) fn create(id: String, data: BudgetEditData) -> BudgetStoreData {
    BudgetStoreData { id, data }
}

#[cfg(test)]
mod tests {
    use super::BudgetDraft;

    #[test]
    fn drafts_need_a_name_a_limit_and_an_alert_under_the_cap() {
        let draft = BudgetDraft {
            id: "new".into(),
            ..Default::default()
        };
        let errors = draft.check(true).err().unwrap();
        for field in ["id", "name", "max_budget_micros"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        let draft = BudgetDraft {
            id: "research".into(),
            name: "Research".into(),
            cap: "50".into(),
            alert: "80".into(),
        };
        assert!(
            draft
                .check(true)
                .err()
                .unwrap()
                .get("soft_budget_micros")
                .is_some()
        );
        let draft = BudgetDraft {
            alert: "40".into(),
            ..draft
        };
        let (_, edit) = draft.check(true).ok().unwrap();
        assert_eq!(edit.max_budget_micros, Some(Some(50_000_000)));
        assert_eq!(edit.soft_budget_micros, Some(Some(40_000_000)));
    }
}
