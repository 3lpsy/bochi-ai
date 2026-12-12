use crate::{Error, Ledger, meter::meter_id};
use chrono::Utc;
use std::collections::HashMap;

impl Ledger {
    /// Current-month spend for many scopes of one kind in one read; absent scopes spent nothing.
    pub async fn spent_many(
        &self,
        kind: &str,
        scopes: &[&str],
    ) -> Result<HashMap<String, i64>, Error> {
        let month = Utc::now().format("%Y-%m").to_string();
        let ids: Vec<String> = scopes
            .iter()
            .map(|scope| meter_id(kind, scope, &month))
            .collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let rows = self
            .store
            .get_many_in(self.store.db(), "meters", &refs)
            .await?;
        let by_id: HashMap<String, i64> = rows
            .into_iter()
            .map(|row| (row.id, row.data["spent"].as_i64().unwrap_or(0)))
            .collect();
        Ok(scopes
            .iter()
            .zip(&ids)
            .map(|(scope, id)| ((*scope).to_owned(), by_id.get(id).copied().unwrap_or(0)))
            .collect())
    }
}
