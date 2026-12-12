use super::Tokens;
use crate::Gateway;
use bochi_ai_record_store::StoreError;
use serde_json::{Value, json};

pub(super) struct Receipt<'a> {
    pub request: &'a str,
    pub team: &'a str,
    pub key: &'a str,
    pub alias: &'a str,
    pub day: &'a str,
    pub charged: i64,
    pub tokens: Tokens,
    pub success: bool,
    pub plan: bool,
    pub reserved: bool,
}
impl Receipt<'_> {
    /// Settlement, metadata and the daily total commit together. A retry uses the first recorded amount.
    pub async fn persist(&self, g: &Gateway, data: &Value) -> Result<(), StoreError> {
        let store = &g.store;
        let tx = store.begin_write().await?;
        let old = store.get_in(&tx, "requests", self.request).await?;
        if self.reserved {
            let charged = match &old {
                Some(r) => r.data["spend_micros"]
                    .as_i64()
                    .filter(|n| *n >= 0)
                    .ok_or(StoreError::Invalid)?,
                None => self.charged,
            };
            g.access
                .settle_in(&tx, self.request, charged)
                .await
                .map_err(|_| StoreError::Database)?;
        }
        if old.is_some() {
            tx.commit().await?;
            return Ok(());
        }
        store
            .put_in(&tx, "requests", self.request, data.clone(), None)
            .await?;
        let (day, team, key, model) = (self.day, self.team, self.key, self.alias);
        let id = format!("{day}/{team}/{key}/{model}");
        let old = store.get_in(&tx, "usage", &id).await?;
        let mut usage = old
            .as_ref()
            .map(|r| r.data.clone())
            .unwrap_or_else(|| json!({"date":day,"team":team,"key":key,"model":model}));
        for (field, amount) in [
            ("requests", 1),
            ("successful", i64::from(self.success)),
            ("plan_requests", i64::from(self.plan)),
            ("input_tokens", self.tokens.input),
            ("output_tokens", self.tokens.output),
            ("cached_tokens", self.tokens.cached),
            ("spend_micros", self.charged),
        ] {
            usage[field] = json!(usage[field].as_i64().unwrap_or(0).saturating_add(amount));
        }
        store
            .put_in(&tx, "usage", &id, usage, old.map(|r| r.version))
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
