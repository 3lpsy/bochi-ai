use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(Copy, Clone, DeriveIden)]
enum RequestCaptures {
    Table,
    Id,
    RequestId,
    Team,
    Key,
    UserId,
    Model,
    Path,
    SessionId,
    Status,
    CapturedAt,
    ArchiveDays,
    ArchiveAt,
    PruneAt,
    Archived,
    StoredBytes,
    Generation,
    ActiveSince,
    RequestBytes,
    ResponseBytes,
    RequestText,
    ResponseText,
    RequestTruncated,
    ResponseTruncated,
    RequestNote,
    ResponseNote,
}

#[derive(Copy, Clone, DeriveIden)]
enum CaptureGenerations {
    Table,
    Id,
    Touched,
}

#[derive(Copy, Clone, DeriveIden)]
enum CaptureChunks {
    Table,
    Generation,
    Side,
    Part,
    Payload,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        use CaptureChunks as C;
        use CaptureGenerations as G;
        use RequestCaptures::*;
        manager
            .create_table(
                TableCreateStatement::new()
                    .table(G::Table)
                    .col(ColumnDef::new(G::Id).string().primary_key().not_null())
                    .col(ColumnDef::new(G::Touched).big_integer().not_null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                TableCreateStatement::new()
                    .table(C::Table)
                    .col(ColumnDef::new(C::Generation).string().not_null())
                    .col(ColumnDef::new(C::Side).integer().not_null())
                    .col(ColumnDef::new(C::Part).big_integer().not_null())
                    .col(ColumnDef::new(C::Payload).binary().not_null())
                    .primary_key(Index::create().col(C::Generation).col(C::Side).col(C::Part))
                    .foreign_key(
                        ForeignKey::create()
                            .from(C::Table, C::Generation)
                            .to(G::Table, G::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                TableCreateStatement::new()
                    .table(Table)
                    .col(
                        ColumnDef::new(Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(RequestId).string().not_null().unique_key())
                    .col(ColumnDef::new(Team).string().not_null())
                    .col(ColumnDef::new(Key).string().not_null())
                    .col(ColumnDef::new(UserId).string())
                    .col(ColumnDef::new(Model).string().not_null())
                    .col(ColumnDef::new(Path).string().not_null())
                    .col(ColumnDef::new(SessionId).string())
                    .col(ColumnDef::new(Status).integer().not_null())
                    .col(ColumnDef::new(CapturedAt).big_integer().not_null())
                    .col(ColumnDef::new(ArchiveDays).integer().not_null())
                    .col(ColumnDef::new(ArchiveAt).big_integer().not_null())
                    .col(ColumnDef::new(PruneAt).big_integer().not_null())
                    .col(ColumnDef::new(Archived).boolean().not_null())
                    .col(ColumnDef::new(StoredBytes).big_integer().not_null())
                    .col(ColumnDef::new(Generation).string().unique_key().not_null())
                    .col(ColumnDef::new(ActiveSince).big_integer().not_null())
                    .col(ColumnDef::new(RequestBytes).big_integer().not_null())
                    .col(ColumnDef::new(ResponseBytes).big_integer().not_null())
                    .col(ColumnDef::new(RequestText).boolean().not_null())
                    .col(ColumnDef::new(ResponseText).boolean().not_null())
                    .col(ColumnDef::new(RequestTruncated).boolean().not_null())
                    .col(ColumnDef::new(ResponseTruncated).boolean().not_null())
                    .col(ColumnDef::new(RequestNote).string())
                    .col(ColumnDef::new(ResponseNote).string())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Table, Generation)
                            .to(G::Table, G::Id),
                    )
                    .to_owned(),
            )
            .await?;
        for (name, columns) in [
            (
                "captures_conversation",
                &[Team, Key, SessionId, CapturedAt, Id][..],
            ),
            ("captures_time", &[CapturedAt, Id]),
            ("captures_user", &[UserId, CapturedAt, Id]),
            ("captures_model", &[Model, CapturedAt, Id]),
            ("captures_archive", &[Archived, ArchiveAt]),
            ("captures_prune", &[PruneAt]),
        ] {
            let mut index = Index::create();
            index.name(name).table(Table);
            for col in columns {
                index.col(*col);
            }
            manager.create_index(index.to_owned()).await?;
        }
        Ok(())
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(RequestCaptures::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(CaptureChunks::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(CaptureGenerations::Table).to_owned())
            .await
    }
}
