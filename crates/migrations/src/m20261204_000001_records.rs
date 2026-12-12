use sea_orm_migration::prelude::*;
#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Records {
    Table,
    Kind,
    Id,
    Incarnation,
    Version,
    Data,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_table(
            Table::create()
                .table(Records::Table)
                .col(ColumnDef::new(Records::Kind).string().not_null())
                .col(ColumnDef::new(Records::Id).string().not_null())
                .col(ColumnDef::new(Records::Incarnation).string().not_null())
                .col(ColumnDef::new(Records::Version).big_integer().not_null())
                .col(ColumnDef::new(Records::Data).json().not_null())
                .primary_key(Index::create().col(Records::Kind).col(Records::Id))
                .to_owned(),
        )
        .await
    }
    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.drop_table(Table::drop().table(Records::Table).to_owned())
            .await
    }
}
