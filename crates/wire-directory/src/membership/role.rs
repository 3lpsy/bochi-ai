use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamMemberRole {
    #[default]
    #[serde(alias = "user")]
    Member,
    #[serde(alias = "admin")]
    TeamAdmin,
}
