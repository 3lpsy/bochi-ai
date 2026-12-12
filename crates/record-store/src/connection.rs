use crate::{StoreError, error::log_db_error};
use bochi_ai_trace_context::{Operation, operation_result};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305};
use sea_orm::sqlx::{
    ConnectOptions,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use sea_orm::{
    DatabaseConnection, DatabaseTransaction, SqliteTransactionMode, SqlxSqliteConnector,
    TransactionOptions, TransactionTrait,
};
use sea_orm_migration::MigratorTrait;
use std::{path::Path, sync::Arc, time::Duration};

#[derive(Clone)]
pub struct RecordStore {
    pub(crate) db: DatabaseConnection,
    directory: Arc<Path>,
    pub(crate) cipher: Arc<XChaCha20Poly1305>,
}
impl RecordStore {
    pub async fn connect(path: &Path, key: &[u8; 32]) -> Result<Self, StoreError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .busy_timeout(Duration::from_secs(15))
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .disable_statement_logging();
        let pool = SqlitePoolOptions::new()
            .max_connections(16)
            .connect_with(options)
            .await
            .map_err(|error| {
                log_db_error(&error);
                StoreError::Database
            })?;
        let mut db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
        // Timing only: a slow statement is warned about and traced, never quoted.
        db.set_metric_callback(|info| bochi_ai_trace_context::database_query(info.elapsed));
        operation_result(
            Operation::StartupMigrations,
            bochi_ai_migrations::Migrator::up(&db, None),
        )
        .await?;
        Ok(Self {
            db,
            directory: path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .into(),
            cipher: Arc::new(XChaCha20Poly1305::new(key.into())),
        })
    }
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn db(&self) -> &DatabaseConnection {
        &self.db
    }
    pub async fn begin_write(&self) -> Result<DatabaseTransaction, StoreError> {
        // Acquire the writer before a read so a concurrent commit cannot invalidate a grant or balance.
        Ok(self
            .db
            .begin_with_options(TransactionOptions {
                sqlite_transaction_mode: Some(SqliteTransactionMode::Immediate),
                ..Default::default()
            })
            .await?)
    }
}
