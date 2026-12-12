use crate::fields::{field, flag};
use bochi_ai_wire_keys::KeyStatus;
use sea_orm::sea_query::{Func, SimpleExpr};
use sea_orm::{Condition, ExprTrait};

// SQL mirror of `KeyStatus::derive`: revoked, then expired, then disabled.
pub(crate) fn condition(status: KeyStatus, now: &str) -> Condition {
    let expired = Condition::all().add(field("$.expires").is_not_null()).add(
        SimpleExpr::from(Func::cust("julianday").arg(field("$.expires")))
            .lte(SimpleExpr::from(Func::cust("julianday").arg(now))),
    );
    let live = Condition::all().add(flag("$.revoked").not());
    match status {
        KeyStatus::Revoked => Condition::all().add(flag("$.revoked")),
        KeyStatus::Expired => live.add(expired),
        KeyStatus::Disabled => live.add(expired.not()).add(flag("$.blocked")),
        KeyStatus::Active => live.add(expired.not()).add(flag("$.blocked").not()),
    }
}
