use super::{Billing, MissingPrice, billing};

#[test]
fn an_unpriced_model_closes_the_fallback_so_a_plan_account_serves_it() {
    let mut fallback = Some("hosted".to_owned());
    assert_eq!(
        billing(false, &mut fallback, false, true),
        Ok(Billing::Free)
    );
    assert_eq!(fallback, None);
}

#[test]
fn a_metered_destination_still_needs_prices() {
    let mut fallback = Some("hosted".to_owned());
    assert_eq!(billing(true, &mut fallback, false, true), Err(MissingPrice));
    assert_eq!(billing(true, &mut None, false, false), Err(MissingPrice));
}

#[test]
fn a_priced_model_keeps_its_fallback_and_bills_when_the_team_allows_it() {
    let mut fallback = Some("hosted".to_owned());
    assert_eq!(
        billing(false, &mut fallback, true, true),
        Ok(Billing::Fallback)
    );
    assert_eq!(fallback.as_deref(), Some("hosted"));
    assert_eq!(
        billing(false, &mut fallback, true, false),
        Ok(Billing::Free)
    );
}

#[test]
fn only_a_metered_destination_holds_its_estimate_before_dispatch() {
    let mut fallback = Some("hosted".to_owned());
    let plan = billing(false, &mut fallback, true, true).unwrap();
    assert_eq!(plan.upfront(9_000), 0);
    let metered = billing(true, &mut None, true, false).unwrap();
    assert_eq!(
        (metered, Billing::Metered.upfront(9_000)),
        (Billing::Metered, 9_000)
    );
    assert_eq!(Billing::Free.upfront(9_000), 0);
}
