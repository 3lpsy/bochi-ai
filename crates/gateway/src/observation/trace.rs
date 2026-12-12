use super::{Tokens, price_observed, receipt::Receipt};
use crate::state::Gateway;
use bochi_ai_trace_context::{Carried, Operation, Unit};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use chrono::Utc;
use serde_json::json;
use std::time::{Duration, Instant};

pub(crate) struct Trace {
    pub _lifetime: tokio_util::task::task_tracker::TaskTrackerToken,
    pub content: Option<crate::capture::Exchange>,
    pub gateway: Gateway,
    pub request: String,
    pub key: String,
    pub team: String,
    pub session_id: Option<String>,
    pub alias: String,
    pub path: String,
    pub start: Instant,
    pub account: String,
    pub decisions: Vec<String>,
    pub model: ModelDeploymentConfigData,
    pub estimate: i64,
    pub reserved: bool,
    pub metered: bool,
    /// The model name sent to the provider, which may differ from the alias.
    pub upstream_model: String,
    /// A subscription account served the request, so its plan covers the cost.
    pub plan: bool,
    pub client: Option<String>,
    pub first_token: Option<Instant>,
    /// The request's trace, which settlement and capture continue after the reply moved on.
    pub parent: Carried,
}
impl Trace {
    pub async fn finish(mut self, status: u16, outcome: &str, tokens: Tokens, dispatched: bool) {
        let content = self.content.take();
        let parent = self.parent.clone();
        let log = async {
            if let Some(content) = content {
                content.save(&self, status, outcome).await;
            }
        };
        let settle = self.account(status, outcome, tokens, dispatched);
        parent.run(async { tokio::join!(settle, log) }).await;
    }
    /// Settles the charge and writes the request's log row and daily total, as `usage.settle`.
    pub(super) async fn account(
        &self,
        status: u16,
        outcome: &str,
        tokens: Tokens,
        dispatched: bool,
    ) {
        let settle = Unit::new(Operation::UsageSettle)
            .with_team(&self.team)
            .with_model(&self.upstream_model)
            .run(self.settle(status, outcome, tokens, dispatched));
        self.parent.run(settle).await;
    }
    async fn settle(&self, status: u16, outcome: &str, tokens: Tokens, dispatched: bool) {
        let success = outcome == "Succeeded";
        let billed = self.metered && dispatched;
        let estimate = billed && (!success || !tokens.is_complete(&self.path));
        let observed = price_observed(
            &self.model,
            tokens.input as u64,
            tokens.cached as u64,
            tokens.output as u64,
        );
        let charged = if !billed {
            0
        } else if estimate {
            self.estimate.max(observed)
        } else {
            observed
        };
        let now = Utc::now();
        let day = now.format("%F").to_string();
        let data = json!({"model":self.alias,"key":self.key,"team":self.team,"session_id":self.session_id,"path":self.path,"status":status,"input_tokens":tokens.input,
            "output_tokens":tokens.output,"cached_tokens":tokens.cached,"spend_micros":charged,"estimated_charge":estimate,
            "duration_ms":self.start.elapsed().as_millis() as u64,"account":self.account,"decisions":self.decisions,
            "created_at":now.to_rfc3339(),"outcome":outcome,"served_by_plan":self.plan && dispatched,
            "upstream_model":self.upstream_model,"client":self.client,
            "ttft_ms":self.first_token.map(|t| t.saturating_duration_since(self.start).as_millis() as u64)});
        let receipt = Receipt {
            request: &self.request,
            key: &self.key,
            team: &self.team,
            alias: &self.alias,
            day: &day,
            charged,
            tokens,
            success,
            plan: self.plan && dispatched,
            reserved: self.reserved,
        };
        for delay in [0, 25, 100, 400, 1000] {
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            if receipt.persist(&self.gateway, &data).await.is_ok() {
                return;
            }
        }
        tracing::error!(request_id=%self.request,"request accounting unavailable");
    }
}
