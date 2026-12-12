use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::parse_money;
use bochi_ai_webui_paths::id_problem;
use bochi_ai_wire_directory::native::{
    TeamData, TeamEditData, TeamOptionsData, TeamStoreData, TeamStoreFields,
};

/// What the operator typed on the team form, before it becomes a request.
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct TeamDraft {
    pub id: String,
    pub name: String,
    pub models: Vec<String>,
    pub limit: String,
    pub budget: String,
}

/// The checked draft: grants and options in wire types.
pub(crate) struct TeamRequest {
    pub id: String,
    pub models: Vec<String>,
    pub options: TeamOptionsData,
}

impl TeamDraft {
    pub(crate) fn from_team(id: &str, team: &TeamData) -> Self {
        Self {
            id: id.to_owned(),
            name: team.name.clone(),
            models: team.models.clone(),
            limit: team
                .max_budget_micros
                .map(bochi_ai_webui_format::usd_from_micros)
                .unwrap_or_default(),
            budget: team.budget_id.clone().unwrap_or_default(),
        }
    }

    /// Checks every field and reports each problem on its wire field name.
    pub(crate) fn check(&self, creating: bool) -> Result<TeamRequest, FieldErrors> {
        let mut errors = FieldErrors::default();
        let id = self.id.trim();
        if creating && let Some(problem) = id_problem(id) {
            errors.insert("id", problem);
        }
        let name = self.name.trim();
        if name.is_empty() {
            errors.insert("name", "Name the team.");
        } else if name.len() > 256 || name.chars().any(char::is_control) {
            errors.insert("name", "Use up to 256 characters on one line.");
        }
        if self.models.is_empty() {
            errors.insert("models", "Grant at least one model, or All models.");
        }
        let limit = parse_money(&self.limit).unwrap_or_else(|message| {
            errors.insert("max_budget_micros", message);
            None
        });
        if !errors.is_empty() {
            return Err(errors);
        }
        let models = if self.models.iter().any(|m| m == "*") {
            vec!["*".to_owned()]
        } else {
            self.models.clone()
        };
        Ok(TeamRequest {
            id: id.to_owned(),
            models,
            options: TeamOptionsData {
                name: Some(name.to_owned()),
                max_budget_micros: Some(limit),
                budget_id: Some(Some(self.budget.clone()).filter(|b| !b.is_empty())),
                blocked: None,
            },
        })
    }
}

impl TeamRequest {
    pub(crate) fn create(self) -> TeamStoreData {
        TeamStoreData {
            id: self.id,
            data: TeamStoreFields {
                models: self.models,
                options: self.options,
            },
        }
    }
    pub(crate) fn edit(self) -> TeamEditData {
        TeamEditData {
            models: Some(self.models),
            options: self.options,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TeamDraft;

    #[test]
    fn drafts_name_each_problem_and_fold_wildcards() {
        let draft = TeamDraft {
            id: "new".into(),
            limit: "ten".into(),
            ..Default::default()
        };
        let errors = draft.check(true).err().unwrap();
        for field in ["id", "name", "models", "max_budget_micros"] {
            assert!(errors.get(field).is_some(), "{field}");
        }
        assert!(draft.check(false).err().unwrap().get("id").is_none());
        let draft = TeamDraft {
            id: "research".into(),
            name: " Research ".into(),
            models: vec!["qwen3.8-27b".into(), "*".into()],
            limit: "$40".into(),
            budget: String::new(),
        };
        let request = draft.check(true).ok().unwrap();
        assert_eq!(request.models, ["*"]);
        assert_eq!(request.options.name.as_deref(), Some("Research"));
        assert_eq!(request.options.max_budget_micros, Some(Some(40_000_000)));
        assert_eq!(request.options.budget_id, Some(None));
    }
}
