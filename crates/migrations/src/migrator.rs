use sea_orm_migration::prelude::*;
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(super::m20261204_000001_records::Migration),
            Box::new(super::m20261204_000002_admin_audit::Migration),
            Box::new(super::m20261204_000003_request_indexes::Migration),
            Box::new(super::m20261205_000004_subscription_plans::Migration),
            Box::new(super::m20261206_000005_request_captures::Migration),
            Box::new(super::m20261206_000006_conversation_id::Migration),
            Box::new(super::m20261208_000007_query_indexes::Migration),
            Box::new(super::m20261211_000008_retire_export_telemetry::Migration),
        ]
    }
}
