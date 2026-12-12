use super::ids::account_id;
use crate::catalog::Kind;

#[test]
fn account_ids_come_from_the_email_and_stay_catalog_ids() {
    assert_eq!(
        account_id(Kind::Claude, Some("Ada.L@Example.test")),
        "claude-ada-l-example-test"
    );
    let anonymous = account_id(Kind::Codex, None);
    assert!(anonymous.starts_with("codex-") && anonymous.len() == 14);
    assert!(bochi_ai_wire_meta::is_catalog_id(&account_id(
        Kind::Codex,
        Some(&"x".repeat(300))
    )));
}
