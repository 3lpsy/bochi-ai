use sea_orm::entity::prelude::*;

#[derive(Clone, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "request_captures")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    #[sea_orm(unique)]
    pub request_id: String,
    pub team: String,
    pub key: String,
    pub user_id: Option<String>,
    pub model: String,
    pub path: String,
    pub session_id: Option<String>,
    pub conversation_id: Option<String>,
    pub status: i32,
    pub captured_at: i64,
    pub archive_days: i32,
    pub archive_at: i64,
    pub prune_at: i64,
    pub archived: bool,
    pub stored_bytes: i64,
    pub generation: String,
    pub active_since: i64,
    pub request_bytes: i64,
    pub response_bytes: i64,
    pub request_text: bool,
    pub response_text: bool,
    pub request_truncated: bool,
    pub response_truncated: bool,
    pub request_note: Option<String>,
    pub response_note: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}

impl std::fmt::Debug for Model {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("RequestCapture")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Session IDs are caller-chosen. Include the owning team and key when naming a conversation.
pub fn conversation_id(team: &str, key: &str, session: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for part in [team, key, session] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hex::encode(hash.finalize())
}
