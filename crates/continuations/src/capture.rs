use crate::{
    Error, KIND, MAX_BYTES, Stored,
    archive::{Envelope, Owner},
    items,
};
use bochi_ai_record_store::RecordStore;
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use std::sync::Arc;

struct Snapshot {
    id: String,
    owner: Owner,
    input: Vec<Value>,
    previous: Option<String>,
    session_id: String,
    store: RecordStore,
}
#[derive(Clone)]
pub struct Capture(Arc<Snapshot>);

pub async fn prepare(
    store: &RecordStore,
    team: &str,
    key: &str,
    alias: &str,
    request: &mut Value,
    dedicated: bool,
    session_id: &mut Option<String>,
) -> Result<Option<Capture>, Error> {
    let persist = match request.get("store") {
        Some(Value::Bool(v)) => *v,
        Some(Value::Null) | None => false,
        _ => return Err(Error::Invalid),
    };
    let previous = match request.get("previous_response_id") {
        Some(Value::String(id)) if !id.is_empty() => Some(id.clone()),
        Some(Value::Null) | None => None,
        _ => return Err(Error::Invalid),
    };
    if request.get("previous_response_id") == Some(&Value::Null) {
        request
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("previous_response_id");
    }
    if previous.is_none() && !persist {
        return Ok(None);
    }
    if previous.as_deref().is_some_and(|v| !crate::is_local_id(v)) {
        if !dedicated {
            return Err(Error::Missing);
        }
        if persist {
            return Err(Error::Unsupported);
        }
        return Ok(None);
    }
    if request["background"] == true || !request["conversation"].is_null() {
        return Err(Error::Unsupported);
    }
    let mut input = items::input(request.get("input"))?;
    if let Some(p) = &previous {
        let parent = crate::get(store, team, key, p).await?;
        if parent.model != alias {
            return Err(Error::Missing);
        }
        // Only an owner-checked local parent can link later turns to its conversation.
        session_id.get_or_insert_with(|| parent.session_id.clone().unwrap_or_else(|| p.clone()));
        let mut history = items::replay(parent)?;
        history.append(&mut input);
        input = history;
        items::check(&input)?;
        let object = request.as_object_mut().ok_or(Error::Invalid)?;
        object.remove("previous_response_id");
        object.insert("input".into(), Value::Array(input.clone()));
    }
    if !persist {
        return Ok(None);
    }
    let owner = Owner::load(store, store.db(), team, key, alias).await?;
    let id = format!("resp_bochi_{}", uuid::Uuid::new_v4().simple());
    let session_id = session_id.get_or_insert_with(|| id.clone()).clone();
    request["store"] = json!(false);
    Ok(Some(Capture(Arc::new(Snapshot {
        id,
        owner,
        input,
        previous,
        session_id,
        store: store.clone(),
    }))))
}
impl Capture {
    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn rewrite(&self, value: &mut Value) {
        if !value.is_object() {
            return;
        }
        if value.get("type").is_none() && value["id"].is_string() {
            self.response(value);
        } else {
            if let Some(response) = value.get_mut("response").filter(|v| v.is_object()) {
                self.response(response);
            }
            if value.get("response_id").is_some() {
                value["response_id"] = json!(self.id())
            }
        }
    }
    fn response(&self, v: &mut Value) {
        v["id"] = json!(self.id());
        v["model"] = json!(self.0.owner.model);
        v["previous_response_id"] = json!(self.0.previous);
        v["store"] = json!(true);
    }
    pub async fn save(&self, response: &Value) -> Result<(), Error> {
        if response["id"].as_str() != Some(self.id())
            || !matches!(
                response["status"].as_str(),
                Some("completed" | "incomplete")
            )
            || !response["output"].is_array()
        {
            return Err(Error::Invalid);
        }
        let content = Stored {
            model: self.0.owner.model.clone(),
            response: response.clone(),
            input: self.0.input.clone(),
            session_id: Some(self.0.session_id.clone()),
        };
        let store = self.0.store.clone();
        let owner = self.0.owner.clone();
        let id = self.0.id.clone();
        let envelope_value = tokio::task::spawn_blocking(move || -> Result<Value, Error> {
            let output = content.response["output"]
                .as_array()
                .ok_or(Error::Invalid)?;
            items::check(output)?;
            let bytes = serde_json::to_vec(&content).map_err(|_| Error::Invalid)?;
            if bytes.len() > MAX_BYTES {
                return Err(Error::Limit);
            }
            let envelope = Envelope {
                owner: owner.clone(),
                expires: (Utc::now() + Duration::days(30)).timestamp(),
                ciphertext: store.seal(&owner.context(&id)?, &bytes)?,
            };
            serde_json::to_value(envelope).map_err(|_| Error::RecordStore)
        })
        .await
        .map_err(|_| Error::RecordStore)??;
        let store = &self.0.store;
        let owner = &self.0.owner;
        let tx = store.begin_write().await?;
        if Owner::load(store, &tx, &owner.team, &owner.key, &owner.model).await? != *owner {
            return Err(Error::Missing);
        }
        store
            .put_in(&tx, KIND, self.id(), envelope_value, None)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
