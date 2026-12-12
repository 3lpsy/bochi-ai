use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipRole {
    Member,
    TeamAdmin,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipVersions {
    pub team_version: i64,
    pub user_version: i64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipChangeData {
    #[serde(flatten)]
    pub versions: MembershipVersions,
    pub role: MembershipRole,
}
