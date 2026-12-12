use bochi_ai_orm::record;
use sea_orm::{DatabaseConnection, DbErr, PaginatorTrait, Select, TransactionTrait};

pub(super) async fn counted(
    db: &DatabaseConnection,
    ordered: Select<record::Entity>,
    page: usize,
    size: usize,
) -> Result<(Vec<record::Model>, u64), DbErr> {
    if !(1..=1_000_000).contains(&page) || !(1..=1000).contains(&size) {
        return Err(DbErr::Custom("pagination outside allowed range".into()));
    }
    let tx = db.begin().await?;
    let pages = ordered.paginate(&tx, size as u64);
    let total = pages.num_items().await?;
    let rows = pages.fetch_page((page - 1) as u64).await?;
    tx.commit().await?;
    Ok((rows, total))
}
