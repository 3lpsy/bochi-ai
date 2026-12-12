use sea_orm_migration::{
    prelude::*,
    sea_orm::{DbBackend, Statement},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

const INDEXES: &[(&str, &str)] = &[
    (
        "captures_team_time",
        "CREATE INDEX IF NOT EXISTS captures_team_time ON request_captures (team, captured_at DESC, id DESC)",
    ),
    (
        "captures_team_key_time",
        "CREATE INDEX IF NOT EXISTS captures_team_key_time ON request_captures (team, key, captured_at DESC, id DESC)",
    ),
    (
        "captures_key_time",
        "CREATE INDEX IF NOT EXISTS captures_key_time ON request_captures (key, captured_at DESC, id DESC)",
    ),
    (
        "captures_archived_time",
        "CREATE INDEX IF NOT EXISTS captures_archived_time ON request_captures (archived, captured_at DESC, id DESC)",
    ),
    (
        "capture_generations_touched",
        "CREATE INDEX IF NOT EXISTS capture_generations_touched ON capture_generations (touched)",
    ),
    (
        "audit_events_actor_id",
        "CREATE INDEX IF NOT EXISTS audit_events_actor_id ON audit_events (actor, id DESC)",
    ),
    (
        "audit_events_resource_id",
        "CREATE INDEX IF NOT EXISTS audit_events_resource_id ON audit_events (resource, id DESC)",
    ),
    (
        "audit_events_version_id",
        "CREATE INDEX IF NOT EXISTS audit_events_version_id ON audit_events (version, id DESC)",
    ),
    (
        "request_model_time",
        "CREATE INDEX IF NOT EXISTS request_model_time ON records (kind, json_extract(data, '$.model'), julianday(json_extract(data, '$.created_at')), id) WHERE kind = 'requests'",
    ),
    (
        "request_account_time",
        "CREATE INDEX IF NOT EXISTS request_account_time ON records (kind, json_extract(data, '$.account'), julianday(json_extract(data, '$.created_at')), id) WHERE kind = 'requests' AND json_extract(data, '$.account') IS NOT NULL",
    ),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for &(_, sql) in INDEXES {
            db.execute_raw(Statement::from_string(DbBackend::Sqlite, sql))
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for &(name, _) in INDEXES {
            db.execute_raw(Statement::from_string(
                DbBackend::Sqlite,
                format!("DROP INDEX IF EXISTS {name}"),
            ))
            .await?;
        }
        Ok(())
    }
}
