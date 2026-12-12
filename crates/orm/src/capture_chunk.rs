use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "capture_chunks")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub generation: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub side: i32,
    #[sea_orm(primary_key, auto_increment = false)]
    pub part: i64,
    pub payload: Vec<u8>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
impl ActiveModelBehavior for ActiveModel {}
