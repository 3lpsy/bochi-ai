use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{lookups, models};
use bochi_ai_webui_kit_form::Choice;
use bochi_ai_wire_directory::native::UserData;
use bochi_ai_wire_meta::RecordData;
use std::collections::BTreeMap;

/// Every user with the revision a membership change must name.
pub(crate) async fn users() -> Result<Vec<RecordData<UserData>>, ApiError> {
    lookups::users().await
}

/// A user's display name, then email, then ID.
pub(crate) fn person(user: &RecordData<UserData>) -> (String, Option<String>) {
    let name = user.data.name.clone().filter(|n| !n.trim().is_empty());
    let email = user.data.email.clone().filter(|e| !e.trim().is_empty());
    match (name, email) {
        (Some(name), email) => (name, email),
        (None, Some(email)) => (email, None),
        (None, None) => (user.id.clone(), None),
    }
}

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

/// A budget a team cites: its display name (else ID) and monthly cap.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BudgetFacts {
    pub id: String,
    pub name: String,
    pub cap: Option<i64>,
}

pub(crate) async fn budget_facts() -> Result<BTreeMap<String, BudgetFacts>, ApiError> {
    Ok(lookups::budgets()
        .await?
        .into_iter()
        .map(|b| {
            let facts = BudgetFacts {
                name: b.data.name.unwrap_or_else(|| b.id.clone()),
                cap: b.data.max_budget_micros,
                id: b.id.clone(),
            };
            (b.id, facts)
        })
        .collect())
}

/// Model aliases a team can be granted, with "All models" first.
pub(crate) async fn models() -> Result<Vec<Choice>, ApiError> {
    let mut choices =
        vec![Choice::new("*", "All models").hint("Every model the gateway serves, now and later")];
    choices.extend(
        models::choices()
            .await?
            .into_iter()
            .map(|model| Choice::new(model.id.clone(), model.id)),
    );
    Ok(choices)
}
