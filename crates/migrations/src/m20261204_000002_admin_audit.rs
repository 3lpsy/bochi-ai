use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum AuditEvents {
    Table,
    Id,
    OccurredAt,
    OperationId,
    Actor,
    Method,
    Route,
    Event,
    Resource,
    ResourceId,
    Version,
    Status,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(AuditEvents::Table)
                    .col(
                        ColumnDef::new(AuditEvents::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(AuditEvents::OccurredAt).string().not_null())
                    .col(ColumnDef::new(AuditEvents::OperationId).string().not_null())
                    .col(ColumnDef::new(AuditEvents::Actor).string().not_null())
                    .col(ColumnDef::new(AuditEvents::Method).string().not_null())
                    .col(ColumnDef::new(AuditEvents::Route).string().not_null())
                    .col(ColumnDef::new(AuditEvents::Event).string().not_null())
                    .col(ColumnDef::new(AuditEvents::Resource).string())
                    .col(ColumnDef::new(AuditEvents::ResourceId).string())
                    .col(ColumnDef::new(AuditEvents::Version).integer())
                    .col(ColumnDef::new(AuditEvents::Status).integer())
                    .to_owned(),
            )
            .await
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(AuditEvents::Table).to_owned())
            .await
    }
}
