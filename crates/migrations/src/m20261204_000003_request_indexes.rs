use sea_orm_migration::{
    prelude::*,
    sea_orm::{DbBackend, Statement},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

const HISTORY_INDEXES: &[(&str, &str, &str)] = &[
    ("request_time", "", ""),
    ("request_team_time", "json_extract(data, '$.team'),", ""),
    ("request_key_time", "json_extract(data, '$.key'),", ""),
    (
        "request_session_time",
        "json_extract(data, '$.session_id'),",
        "AND json_extract(data, '$.session_id') IS NOT NULL",
    ),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        // SQLite expression indexes require literal JSON paths in both the DDL and the report query.
        for &(name, scope, predicate) in HISTORY_INDEXES {
            let sql = format!(
                "CREATE INDEX {name} ON records (kind, {scope} julianday(json_extract(data, '$.created_at')), id) WHERE kind = 'requests' {predicate}"
            );
            db.execute_raw(Statement::from_string(DbBackend::Sqlite, sql))
                .await?;
        }
        db.execute_raw(Statement::from_string(DbBackend::Sqlite,
            "CREATE INDEX unsettled_reservations ON records(kind, id) WHERE kind = 'reservations' AND json_extract(data, '$.settled') IS NULL"
        )).await?;
        Ok(())
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for name in HISTORY_INDEXES
            .iter()
            .map(|(name, _, _)| *name)
            .chain(["unsettled_reservations"])
        {
            manager
                .drop_index(Index::drop().name(name).to_owned())
                .await?;
        }
        Ok(())
    }
}
