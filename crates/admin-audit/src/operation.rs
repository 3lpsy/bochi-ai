use bochi_ai_orm::audit_event::ActiveModel;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbErr, Set};
use std::future::Future;

tokio::task_local! { static ACTIVE: AuditOperation; }

#[derive(Clone)]
pub struct AuditOperation {
    id: String,
    actor: String,
    method: String,
    route: String,
}
impl AuditOperation {
    pub fn new(actor: &str, method: &str, route: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            actor: actor.into(),
            method: method.into(),
            route: route.into(),
        }
    }
    pub fn id(&self) -> &str {
        &self.id
    }

    pub async fn scope<F: Future>(&self, work: F) -> F::Output {
        ACTIVE.scope(self.clone(), work).await
    }
    fn event(&self, event: &str) -> ActiveModel {
        ActiveModel {
            occurred_at: Set(chrono::Utc::now().to_rfc3339()),
            operation_id: Set(self.id.clone()),
            actor: Set(self.actor.clone()),
            method: Set(self.method.clone()),
            route: Set(self.route.clone()),
            event: Set(event.into()),
            ..Default::default()
        }
    }
    pub async fn start(&self, db: &impl ConnectionTrait) -> Result<(), DbErr> {
        self.event("started").insert(db).await?;
        Ok(())
    }
    pub async fn finish(&self, db: &impl ConnectionTrait, status: u16) -> Result<(), DbErr> {
        let mut row = self.event("finished");
        row.status = Set(Some(i32::from(status)));
        row.insert(db).await?;
        Ok(())
    }
}

pub async fn record_change(
    db: &impl ConnectionTrait,
    kind: &str,
    id: &str,
    event: &str,
    version: i64,
) -> Result<(), DbErr> {
    if !matches!(
        kind,
        "teams"
            | "users"
            | "keys"
            | "budgets"
            | "models"
            | "providers"
            | "subscriptions"
            | "pools"
            | "policies"
            | "settings"
            | "oidc"
    ) {
        return Ok(());
    }
    let Ok(mut row) = ACTIVE.try_with(|operation| operation.event(event)) else {
        return Ok(());
    };
    row.resource = Set(Some(kind.into()));
    row.resource_id = Set(Some(id.into()));
    row.version = Set(Some(version));
    row.insert(db).await?;
    Ok(())
}

pub async fn record_capture_access(
    db: &impl ConnectionTrait,
    id: &str,
    event: &str,
) -> Result<(), DbErr> {
    let mut row = ACTIVE
        .try_with(|operation| operation.event(event))
        .map_err(|_| DbErr::Custom("administrator audit context required".into()))?;
    row.resource = Set(Some("request_captures".into()));
    row.resource_id = Set(Some(id.into()));
    row.insert(db).await?;
    Ok(())
}
