use sea_orm_migration::{
    prelude::*,
    sea_orm::{DbBackend, Statement},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

// Plans were free text and are now a closed set. Each legacy label maps by its words, and an
// unrecognised one takes the provider kind's base plan. Accounts and pools on one provider map
// the same label the same way, so every pool keeps its members.
const MAP_PLANS: &str = r#"
UPDATE records SET data = json_set(data, '$.plan', CASE
    WHEN lower(trim(json_extract(data, '$.plan'))) IN ('free','plus','pro','max_5x','max_20x','team','business','enterprise','edu') THEN lower(trim(json_extract(data, '$.plan')))
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%20x%' THEN 'max_20x'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%max%' THEN 'max_5x'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%enterprise%' THEN 'enterprise'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%business%' THEN 'business'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%team%' THEN 'team'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%edu%' THEN 'edu'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%plus%' THEN 'plus'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%free%' THEN 'free'
    WHEN lower(trim(json_extract(data, '$.plan'))) LIKE '%pro%' THEN 'pro'
    WHEN (SELECT json_extract(p.data, '$.kind') FROM records AS p
        WHERE p.kind = 'providers' AND p.id = json_extract(records.data, '$.provider')) = 'codex'
        THEN 'plus'
    ELSE 'pro'
END)
WHERE kind IN ('subscriptions', 'pools') AND json_type(data, '$.plan') = 'text'
"#;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_raw(Statement::from_string(DbBackend::Sqlite, MAP_PLANS))
            .await?;
        Ok(())
    }
    // The mapping is lossy; the enum values remain valid text for an older build.
    async fn down(&self, _: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
