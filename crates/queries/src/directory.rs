use crate::{fields::field, paging::counted};
use bochi_ai_orm::record;
use bochi_ai_wire_meta::RecordData;
use sea_orm::Condition;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ColumnTrait, DatabaseConnection, DbErr, EntityTrait, ExprTrait, QueryFilter, QueryOrder,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryKind {
    Keys,
    Teams,
    Users,
    Budgets,
}
impl DirectoryKind {
    pub fn collection(self) -> &'static str {
        match self {
            Self::Keys => "keys",
            Self::Teams => "teams",
            Self::Users => "users",
            Self::Budgets => "budgets",
        }
    }
    /// The stored flag that takes a record out of service.
    fn inactive_flag(self) -> &'static str {
        match self {
            Self::Keys | Self::Teams => "$.blocked",
            Self::Users => "$.disabled",
            Self::Budgets => "$.archived",
        }
    }
}
#[derive(Default)]
pub struct DirectoryFilter<'a> {
    pub team_id: Option<&'a str>,
    pub user_id: Option<&'a str>,
    pub key_alias: Option<&'a str>,
    pub budget_id: Option<&'a str>,
    /// `Some(true)` keeps records in service, `Some(false)` only blocked, disabled or archived ones.
    pub active: Option<bool>,
    pub search: Option<&'a str>,
    /// Keys only: the status to match and the RFC 3339 instant that decides expiry.
    pub key_status: Option<(bochi_ai_wire_keys::KeyStatus, &'a str)>,
}
pub struct DirectoryPage {
    pub records: Vec<RecordData>,
    pub total: u64,
}
pub async fn directory(
    db: &DatabaseConnection,
    kind: DirectoryKind,
    f: DirectoryFilter<'_>,
    page: usize,
    size: usize,
) -> Result<DirectoryPage, DbErr> {
    let mut query = record::Entity::find().filter(record::Column::Kind.eq(kind.collection()));
    for (path, id) in [
        ("$.team_id", f.team_id),
        ("$.user_id", f.user_id),
        ("$.key_alias", f.key_alias),
        ("$.budget_id", f.budget_id),
    ] {
        if let Some(id) = id {
            query = query.filter(field(path).eq(id));
        }
    }
    if let Some(active) = f.active {
        let set = crate::fields::flag(kind.inactive_flag());
        query = query.filter(if active { set.not() } else { set });
    }
    if let Some((status, now)) = f.key_status {
        query = query.filter(crate::key_status::condition(status, now));
    }
    if let Some(text) = f.search.filter(|value| !value.is_empty()) {
        let paths: &[&str] = match kind {
            DirectoryKind::Teams => &["$.team_alias", "$.models", "$.budget_id"],
            DirectoryKind::Keys => &["$.key_alias", "$.team_id", "$.user_id", "$.models"],
            DirectoryKind::Users => &["$.team_id", "$.user_role", "$.user_email", "$.user_alias"],
            DirectoryKind::Budgets => &["$.budget_alias"],
        };
        let mut condition = Condition::any().add(crate::fields::contains_text(
            Expr::col(record::Column::Id),
            text,
        ));
        for path in paths {
            condition = condition.add(crate::fields::contains_text(field(path), text));
        }
        query = query.filter(condition);
    }
    let (rows, total) = counted(db, query.order_by_asc(record::Column::Id), page, size).await?;
    Ok(DirectoryPage {
        records: rows.into_iter().map(RecordData::from).collect(),
        total,
    })
}
