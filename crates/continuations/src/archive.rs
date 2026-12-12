use crate::{Error, KIND, MAX_BYTES};
use bochi_ai_record_store::RecordStore;
use chrono::Utc;
use sea_orm::ConnectionTrait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stored {
    pub model: String,
    pub response: Value,
    pub input: Vec<Value>,
    #[serde(default)]
    pub(crate) session_id: Option<String>,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Owner {
    pub(crate) key: String,
    pub(crate) team: String,
    pub(crate) model: String,
    incarnations: [String; 3],
}
impl Owner {
    pub(crate) async fn load<C: ConnectionTrait>(
        store: &RecordStore,
        db: &C,
        team: &str,
        key: &str,
        model: &str,
    ) -> Result<Self, Error> {
        let mut incarnations = [String::new(), String::new(), String::new()];
        for ((kind, id), slot) in [("teams", team), ("keys", key), ("models", model)]
            .into_iter()
            .zip(&mut incarnations)
        {
            *slot = store
                .get_in(db, kind, id)
                .await?
                .ok_or(Error::Missing)?
                .incarnation;
        }
        Ok(Self {
            key: key.into(),
            team: team.into(),
            model: model.into(),
            incarnations,
        })
    }
    pub(crate) fn context(&self, id: &str) -> Result<String, Error> {
        serde_json::to_string(&(KIND, id, self)).map_err(|_| Error::RecordStore)
    }
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Envelope {
    pub(crate) owner: Owner,
    pub(crate) expires: i64,
    pub(crate) ciphertext: String,
}
async fn read<C: ConnectionTrait>(
    store: &RecordStore,
    db: &C,
    team: &str,
    key: &str,
    id: &str,
) -> Result<(Envelope, i64), Error> {
    if !crate::is_local_id(id) || id.len() != 43 {
        return Err(Error::Missing);
    }
    let row = store.get_in(db, KIND, id).await?.ok_or(Error::Missing)?;
    let doc: Envelope = serde_json::from_value(row.data).map_err(|_| Error::RecordStore)?;
    if doc.expires <= Utc::now().timestamp() || doc.owner.key != key || doc.owner.team != team {
        return Err(Error::Missing);
    }
    let live = Owner::load(store, db, team, key, &doc.owner.model).await?;
    if doc.owner != live {
        return Err(Error::Missing);
    }
    Ok((doc, row.version))
}
pub async fn get(store: &RecordStore, team: &str, key: &str, id: &str) -> Result<Stored, Error> {
    let (doc, _) = read(store, store.db(), team, key, id).await?;
    let store = store.clone();
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || -> Result<Stored, Error> {
        let bytes = store.open(&doc.owner.context(&id)?, &doc.ciphertext)?;
        if bytes.len() > MAX_BYTES {
            return Err(Error::RecordStore);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::RecordStore)
    })
    .await
    .map_err(|_| Error::RecordStore)?
}
pub async fn remove(
    store: &RecordStore,
    team: &str,
    key: &str,
    id: &str,
    expected_model: &str,
) -> Result<(), Error> {
    let tx = store.begin_write().await?;
    let (doc, version) = read(store, &tx, team, key, id).await?;
    if doc.owner.model != expected_model {
        return Err(Error::Missing);
    }
    store.delete_in(&tx, KIND, id, version).await?;
    tx.commit().await?;
    Ok(())
}
