use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "audit_events")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub occurred_at: String,
    pub operation_id: String,
    pub actor: String,
    pub method: String,
    pub route: String,
    pub event: String,
    pub resource: Option<String>,
    pub resource_id: Option<String>,
    pub version: Option<i64>,
    pub status: Option<i32>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
