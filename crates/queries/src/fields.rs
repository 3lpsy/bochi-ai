use bochi_ai_orm::record;
use sea_orm::ExprTrait;
use sea_orm::sea_query::{Expr, Func};

pub(crate) fn field(path: &'static str) -> Expr {
    Func::cust("json_extract")
        .arg(Expr::col(record::Column::Data))
        .arg(Expr::Constant(path.into()))
        .into()
}

/// A stored boolean that is true; an absent field counts as false.
pub(crate) fn flag(path: &'static str) -> Expr {
    Expr::from(Func::coalesce([field(path), Expr::val(0)])).eq(1)
}

pub(crate) fn request_time() -> Expr {
    Func::cust("julianday").arg(field("$.created_at")).into()
}

pub(crate) fn contains_text(expr: Expr, text: &str) -> Expr {
    Expr::from(
        Func::cust("instr")
            .arg(Func::lower(expr))
            .arg(Func::lower(Expr::val(text))),
    )
    .gt(0)
}

/// The sum of a stored number, counting an absent field as zero.
pub(crate) fn sum(path: &'static str) -> Expr {
    Expr::from(Func::coalesce([field(path), Expr::val(0)])).sum()
}
