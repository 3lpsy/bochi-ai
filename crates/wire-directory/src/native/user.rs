use bochi_ai_wire_meta::deserialize_present;
use bochi_ai_wire_session::ConsoleRole;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserData {
    pub role: ConsoleRole,
    pub team_id: Option<String>,
    pub disabled: bool,
    /// Filled from the identity provider at sign-in, or set by an admin.
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// Stamped by each console sign-in; never set through the API.
    #[serde(default)]
    pub last_sign_in_at: Option<DateTime<Utc>>,
}
impl bochi_ai_wire_meta::RecordFields for UserData {}
impl bochi_ai_wire_meta::ResponsableData for UserData {}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserEditData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub role: Option<ConsoleRole>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub team_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub disabled: Option<bool>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub email: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<Option<String>>,
}

pub type UserStoreData = bochi_ai_wire_meta::RecordStoreData<UserEditData>;
pub type UserUpdateData = bochi_ai_wire_meta::RecordUpdateData<UserEditData>;
