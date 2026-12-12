use super::{RecordStore, StoreError};
use bochi_ai_orm::record as row;
use bochi_ai_wire_meta::RecordData;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, QueryFilter,
    QueryOrder, Set,
};
use serde_json::Value;

impl RecordStore {
    pub async fn get(&self, kind: &str, id: &str) -> Result<Option<RecordData>, StoreError> {
        self.get_in(&self.db, kind, id).await
    }
    pub async fn get_in<C: ConnectionTrait>(
        &self,
        db: &C,
        kind: &str,
        id: &str,
    ) -> Result<Option<RecordData>, StoreError> {
        Ok(row::Entity::find_by_id((kind.to_owned(), id.to_owned()))
            .one(db)
            .await?
            .map(RecordData::from))
    }
    pub async fn get_many_in(
        &self,
        db: &impl ConnectionTrait,
        kind: &str,
        ids: &[&str],
    ) -> Result<Vec<RecordData>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = row::Entity::find()
            .filter(row::Column::Kind.eq(kind))
            .filter(row::Column::Id.is_in(ids.iter().copied()))
            .all(db)
            .await?;
        Ok(rows.into_iter().map(RecordData::from).collect())
    }
    pub async fn list(&self, kind: &str) -> Result<Vec<RecordData>, StoreError> {
        self.list_in(&self.db, kind).await
    }
    pub async fn list_in<C: ConnectionTrait>(
        &self,
        db: &C,
        kind: &str,
    ) -> Result<Vec<RecordData>, StoreError> {
        Ok(row::Entity::find()
            .filter(row::Column::Kind.eq(kind))
            .order_by_asc(row::Column::Id)
            .all(db)
            .await?
            .into_iter()
            .map(RecordData::from)
            .collect())
    }
    pub async fn put(
        &self,
        kind: &str,
        id: &str,
        data: Value,
        expected: Option<i64>,
    ) -> Result<RecordData, StoreError> {
        let tx = self.begin_write().await?;
        let result = self.put_in(&tx, kind, id, data, expected).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn put_in(
        &self,
        tx: &DatabaseTransaction,
        kind: &str,
        id: &str,
        data: Value,
        expected: Option<i64>,
    ) -> Result<RecordData, StoreError> {
        if id.is_empty() || id.len() > 1024 || kind.is_empty() || kind.len() > 96 {
            return Err(StoreError::Invalid);
        }
        let old = self.get_in(tx, kind, id).await?;
        if old.as_ref().map(|r| r.version) != expected {
            return Err(StoreError::Conflict);
        }
        let incarnation = old
            .as_ref()
            .map(|r| r.incarnation.clone())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        // Revisions survive deletion so an old browser edit cannot overwrite a recreated ID.
        let seq = self.get_in(tx, "@store", "revision").await?;
        let version = seq
            .as_ref()
            .map_or(0, |r| r.version)
            .checked_add(1)
            .ok_or(StoreError::Conflict)?;
        let counter = row::ActiveModel {
            kind: Set("@store".into()),
            id: Set("revision".into()),
            incarnation: Set("counter".into()),
            version: Set(version),
            data: Set(Value::Null),
        };
        if seq.is_some() {
            counter.update(tx).await?;
        } else {
            counter.insert(tx).await?;
        }
        let model = row::ActiveModel {
            kind: Set(kind.to_string()),
            id: Set(id.to_string()),
            incarnation: Set(incarnation),
            version: Set(version),
            data: Set(data),
        };
        let (row, event) = if old.is_some() {
            (model.update(tx).await?, "updated")
        } else {
            (model.insert(tx).await?, "created")
        };
        bochi_ai_admin_audit::record_change(tx, kind, id, event, version).await?;
        Ok(RecordData::from(row))
    }
    pub async fn delete(&self, kind: &str, id: &str, expected: i64) -> Result<(), StoreError> {
        let tx = self.begin_write().await?;
        self.delete_in(&tx, kind, id, expected).await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn delete_in(
        &self,
        tx: &DatabaseTransaction,
        kind: &str,
        id: &str,
        expected: i64,
    ) -> Result<(), StoreError> {
        let n = row::Entity::delete_by_id((kind.to_owned(), id.to_owned()))
            .filter(row::Column::Version.eq(expected))
            .exec(tx)
            .await?;
        if n.rows_affected != 1 {
            return Err(StoreError::Conflict);
        }
        bochi_ai_admin_audit::record_change(tx, kind, id, "deleted", expected).await?;
        Ok(())
    }
}
