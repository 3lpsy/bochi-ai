use bochi_ai_orm::audit_event;
use bochi_ai_wire_audit::{AuditEventData, AuditEventListData, AuditEventListParams};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DbErr, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect, Select, TransactionTrait,
};

/// The rows that match the filters, before any cursor.
fn filtered(params: &AuditEventListParams) -> Select<audit_event::Entity> {
    let mut query = audit_event::Entity::find();
    if let Some(actor) = &params.actor {
        query = query.filter(audit_event::Column::Actor.eq(actor));
    }
    if let Some(kind) = &params.resource {
        query = query.filter(audit_event::Column::Resource.eq(kind));
    }
    if params.changes_only {
        query = query.filter(audit_event::Column::Version.is_not_null());
    }
    query
}

/// Newest first, `limit` rows before the cursor, and how many match in all. The caller validates `params`.
pub async fn audit_events(
    db: &DatabaseConnection,
    params: &AuditEventListParams,
) -> Result<AuditEventListData, DbErr> {
    let limit = params.limit.unwrap_or(50);
    let tx = db.begin().await?;
    let total = filtered(params).count(&tx).await?;
    let mut query = filtered(params);
    if let Some(cursor) = params.before {
        query = query.filter(audit_event::Column::Id.lt(cursor));
    }
    let mut rows = query
        .order_by_desc(audit_event::Column::Id)
        .limit(u64::from(limit) + 1)
        .all(&tx)
        .await?;
    tx.commit().await?;
    let next_cursor = if rows.len() > limit as usize {
        rows.pop();
        rows.last().map(|r| r.id)
    } else {
        None
    };
    let items = rows
        .into_iter()
        .map(|r| AuditEventData {
            id: r.id,
            occurred_at: r.occurred_at,
            operation_id: r.operation_id,
            actor: r.actor,
            method: r.method,
            route: r.route,
            event: r.event,
            resource: r.resource,
            resource_id: r.resource_id,
            version: r.version,
            status: r.status.and_then(|s| u16::try_from(s).ok()),
        })
        .collect();
    Ok(AuditEventListData {
        items,
        next_cursor,
        total,
    })
}
