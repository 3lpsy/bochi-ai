use sea_orm_migration::{
    prelude::*,
    sea_orm::{DbBackend, Statement},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

// Trace export moved to the server's configuration; saved settings drop the old switch so
// they still parse.
const RETIRE: &str = "UPDATE records SET data = json_remove(data, '$.export_telemetry') \
    WHERE kind = 'settings' AND json_type(data, '$.export_telemetry') IS NOT NULL";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_raw(Statement::from_string(DbBackend::Sqlite, RETIRE))
            .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // A settings document without the switch reads as export off, which it was by default.
        Ok(())
    }
}
