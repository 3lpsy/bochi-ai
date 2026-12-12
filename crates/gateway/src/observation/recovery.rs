use super::{Tokens, receipt::Receipt};
use crate::Gateway;
use bochi_ai_record_store::StoreError;
use bochi_ai_wire_meta::RecordData;
use chrono::{DateTime, Utc};
use serde_json::json;

impl Gateway {
    /// Recover under the service's exclusive database file lock, before accepting requests.
    pub async fn recover_interrupted(&self) -> Result<u64, StoreError> {
        let mut count = 0;
        let mut cursor = None;
        loop {
            let rows = bochi_ai_queries::unsettled(self.store.db(), cursor.as_deref(), 128)
                .await
                .map_err(|_| StoreError::Database)?;
            if rows.is_empty() {
                return Ok(count);
            }
            for row in rows {
                self.recover_reservation(&row).await?;
                cursor = Some(row.id);
                count += 1;
            }
        }
    }
    async fn recover_reservation(&self, row: &RecordData) -> Result<(), StoreError> {
        let data = &row.data;
        let required = |name: &str| {
            data[name]
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or(StoreError::Invalid)
        };
        let key = required("key")?;
        let team = required("team")?;
        let charged = data["reserved"]
            .as_i64()
            .filter(|n| *n >= 0)
            .ok_or(StoreError::Invalid)?;
        let alias = data["alias"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("unknown");
        let created_at = data["created_at"]
            .as_str()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
            .or_else(|| {
                row.id
                    .strip_prefix("req_")?
                    .split_once('_')?
                    .0
                    .parse()
                    .ok()
                    .and_then(DateTime::from_timestamp_millis)
            })
            .unwrap_or_else(Utc::now);
        let day = created_at.format("%F").to_string();
        let receipt = Receipt {
            request: &row.id,
            team,
            key,
            alias,
            day: &day,
            charged,
            tokens: Tokens::default(),
            success: false,
            plan: false,
            reserved: true,
        };
        let log = json!({"model":alias,"key":key,"team":team,"session_id":null,"path":null,
            "status":503,"input_tokens":0,"output_tokens":0,"cached_tokens":0,"spend_micros":charged,
            "estimated_charge":true,"duration_ms":null,"account":null,"decisions":["settled outstanding reservation after restart"],
            "created_at":created_at.to_rfc3339(),"outcome":"Interrupted by restart"});
        receipt.persist(self, &log).await
    }
}
