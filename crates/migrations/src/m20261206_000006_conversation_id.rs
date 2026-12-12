use sea_orm_migration::prelude::*;
use sha2::{Digest, Sha256};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(Copy, Clone, DeriveIden)]
enum RequestCaptures {
    Table,
    Id,
    Team,
    Key,
    SessionId,
    ConversationId,
    CapturedAt,
}
use RequestCaptures as C;

/// This migration's own hash. Stored rows carry its output, so it never follows the live function.
fn conversation_id(team: &str, key: &str, session: &str) -> String {
    let mut hash = Sha256::new();
    for part in [team, key, session] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hex::encode(hash.finalize())
}

const INDEX: &str = "captures_conversation_id_time";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager
            .has_column("request_captures", "conversation_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(C::Table)
                        .add_column(ColumnDef::new(C::ConversationId).string())
                        .to_owned(),
                )
                .await?;
        }
        let db = manager.get_connection();
        let mut after = 0_i64;
        loop {
            // Only read metadata. The old composite index can update all turns in a group at once.
            let batch = Query::select()
                .columns([C::Id, C::Team, C::Key, C::SessionId])
                .from(C::Table)
                .and_where(Expr::col(C::Id).gt(after))
                .and_where(Expr::col(C::SessionId).is_not_null())
                .and_where(Expr::col(C::ConversationId).is_null())
                .order_by(C::Id, Order::Asc)
                .limit(512)
                .to_owned();
            let rows = db.query_all(&batch).await?;
            let Some(last) = rows.last() else { break };
            after = last.try_get_by_index(0)?;
            let mut groups = std::collections::BTreeSet::<(String, String, String)>::new();
            for row in &rows {
                groups.insert((
                    row.try_get_by_index(1)?,
                    row.try_get_by_index(2)?,
                    row.try_get_by_index(3)?,
                ));
            }
            for (team, key, session) in groups {
                let id = conversation_id(&team, &key, &session);
                let update = Query::update()
                    .table(C::Table)
                    .value(C::ConversationId, id)
                    .and_where(Expr::col(C::Team).eq(team))
                    .and_where(Expr::col(C::Key).eq(key))
                    .and_where(Expr::col(C::SessionId).eq(session))
                    .to_owned();
                db.execute(&update).await?;
            }
        }
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name(INDEX)
                    .table(C::Table)
                    .col(C::ConversationId)
                    .col(C::CapturedAt)
                    .col(C::Id)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name(INDEX).table(C::Table).to_owned())
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(C::Table)
                    .drop_column(C::ConversationId)
                    .to_owned(),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::conversation_id;

    // Digests computed outside this crate. They are what deployed databases hold: never edit them.
    #[test]
    fn hash_matches_the_ids_stored_by_shipped_builds() {
        for (team, key, session, id) in [
            (
                "team",
                "key",
                "session",
                "f1d730613de27ad914787136e854309df8aced7ae202bbefeac0bf1852718448",
            ),
            (
                "",
                "",
                "",
                "709e80c88487a2411e1ee4dfb9f22a861492d20c4765150c0c794abd70f8147c",
            ),
            (
                "a",
                "b\0c",
                "d",
                "5853dca2993b8cc094f73a74a962ee9cc733a8f6b44cc771735c643b34634c2b",
            ),
            (
                "a\0b",
                "c",
                "d",
                "5853dca2993b8cc094f73a74a962ee9cc733a8f6b44cc771735c643b34634c2b",
            ),
            (
                "équipe",
                "clé-1",
                "séance ✓",
                "a3b1fc5986b0551fb84d0d19b8f5e9fa3e721732f39459da3ed7ab13cb679085",
            ),
            (
                "team",
                "key",
                "session-2",
                "3f31b74a282b794fef6ca9eb47ffbceb5c833f73f973bf8343ea8a94601dcd9d",
            ),
        ] {
            assert_eq!(conversation_id(team, key, session), id);
        }
    }
}
