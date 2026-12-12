use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{lookups, models};
use bochi_ai_webui_kit_form::Choice;
use std::collections::BTreeMap;

/// Team ID to name, for list cells and the detail header.
pub(crate) async fn team_names() -> Result<BTreeMap<String, String>, ApiError> {
    Ok(lookups::teams()
        .await?
        .into_iter()
        .map(|team| (team.id, team.data.name))
        .collect())
}

/// Active teams with their model grants, for the key form.
/// When editing a key, `keep` retains its team even if archived so grants still resolve.
pub(crate) async fn teams(keep: Option<String>) -> Result<Vec<(Choice, Vec<String>)>, ApiError> {
    Ok(lookups::teams()
        .await?
        .into_iter()
        .filter(|team| !team.data.blocked || keep.as_deref() == Some(team.id.as_str()))
        .map(|team| {
            (
                Choice::new(team.id.clone(), team.data.name).hint(team.id),
                team.data.models,
            )
        })
        .collect())
}

pub(crate) async fn users() -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::users()
        .await?
        .into_iter()
        .filter(|user| !user.data.disabled)
        .map(|user| {
            let label = user
                .data
                .name
                .clone()
                .or(user.data.email.clone())
                .unwrap_or_else(|| user.id.clone());
            let hint = user
                .data
                .email
                .filter(|e| *e != label)
                .unwrap_or(user.id.clone());
            Choice::new(user.id.clone(), label).hint(hint)
        })
        .collect())
}

/// Budgets by name, with the monthly cap as the hint.
pub(crate) async fn budgets() -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::budgets()
        .await?
        .into_iter()
        .filter(|budget| !budget.data.archived)
        .map(|budget| {
            let limit = budget
                .data
                .max_budget_micros
                .map_or_else(|| "No limit".into(), bochi_ai_webui_format::money);
            let name = budget
                .data
                .name
                .clone()
                .unwrap_or_else(|| budget.id.clone());
            Choice::new(budget.id.clone(), name).hint(format!("{limit} a month · {}", budget.id))
        })
        .collect())
}

/// A budget a key cites: its name (else ID) and monthly cap.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BudgetFacts {
    pub id: String,
    pub name: String,
    pub cap: Option<i64>,
}

/// Budget ID to its name and cap; unnamed budgets show their ID.
pub(crate) async fn budget_facts() -> Result<BTreeMap<String, BudgetFacts>, ApiError> {
    Ok(lookups::budgets()
        .await?
        .into_iter()
        .map(|budget| {
            let facts = BudgetFacts {
                name: budget.data.name.unwrap_or_else(|| budget.id.clone()),
                cap: budget.data.max_budget_micros,
                id: budget.id.clone(),
            };
            (budget.id, facts)
        })
        .collect())
}

/// Model aliases the gateway serves.
pub(crate) async fn model_aliases() -> Result<Vec<String>, ApiError> {
    Ok(models::choices()
        .await?
        .into_iter()
        .map(|model| model.id)
        .collect())
}

/// Resolves model choices for the picker. Wildcard teams wait for the catalog instead of offering `*`.
pub(crate) fn resolve_model_choices(
    team: &str,
    grants: Option<&[String]>,
    catalog: Option<&[String]>,
) -> Option<Vec<Choice>> {
    match (grants, catalog) {
        (Some(granted), Some(all)) if granted.iter().any(|m| m == "*") => Some(
            all.iter()
                .map(|m| Choice::new(m.clone(), m.clone()))
                .collect(),
        ),
        (Some(granted), None) if granted.iter().any(|m| m == "*") => None,
        (Some(granted), _) => Some(
            granted
                .iter()
                .map(|m| Choice::new(m.clone(), m.clone()))
                .collect(),
        ),
        // No team yet: an empty list that says why, rather than a list still loading.
        (None, _) if team.is_empty() => Some(Vec::new()),
        (None, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_model_choices;

    #[test]
    fn wildcard_team_never_offers_literal_star_without_catalog() {
        let star = vec!["*".to_owned()];
        assert_eq!(resolve_model_choices("t1", Some(&star), None), None);
        let catalog = vec!["opus".to_owned(), "sonnet".to_owned()];
        let choices = resolve_model_choices("t1", Some(&star), Some(&catalog)).unwrap();
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].value, "opus");
        let explicit = vec!["sonnet".to_owned()];
        let direct = resolve_model_choices("t1", Some(&explicit), None).unwrap();
        assert_eq!(direct.len(), 1);
        assert_eq!(direct[0].value, "sonnet");
        assert_eq!(resolve_model_choices("", None, None), Some(Vec::new()));
    }
}
