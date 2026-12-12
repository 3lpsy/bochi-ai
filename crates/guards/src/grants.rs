use bochi_ai_wire_session::{ConsoleRole, ConsoleSessionData};
use std::collections::BTreeSet;

pub fn is_administrator(principal: &ConsoleSessionData) -> bool {
    principal.role == ConsoleRole::GatewayAdmin
}

pub fn is_model_allowed(grants: &[String], alias: &str) -> bool {
    grants.iter().any(|grant| grant == "*" || grant == alias)
}

pub fn effective_models(key: &[String], team: &[String]) -> Vec<String> {
    let left: BTreeSet<_> = key.iter().cloned().collect();
    let right: BTreeSet<_> = team.iter().cloned().collect();
    if left.contains("*") || left.contains("all-team-models") {
        return right.into_iter().collect();
    }
    if right.contains("*") {
        return left.into_iter().collect();
    }
    left.intersection(&right).cloned().collect()
}
