use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleRole {
    Member,
    TeamAdmin,
    GatewayAdmin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleSessionData {
    pub user_id: String,
    pub role: ConsoleRole,
    pub team_id: Option<String>,
    #[serde(default)]
    pub models: BTreeSet<String>,
}

impl std::fmt::Display for ConsoleRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Member => "member",
            Self::TeamAdmin => "team_admin",
            Self::GatewayAdmin => "gateway_admin",
        })
    }
}

impl bochi_ai_wire_meta::ResponsableData for ConsoleSessionData {}
