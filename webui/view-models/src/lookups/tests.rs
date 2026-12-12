use super::{Destination, Destinations, Health};
use crate::target::{Target, TargetKind};
use bochi_ai_webui_kit_form::Choice;

fn place(id: &str, ready: Option<usize>, enabled: bool) -> Destination {
    Destination {
        choice: Choice::new(id, id),
        provider: id.into(),
        kind: None,
        base_url: None,
        ready,
        members: 2,
        fallback: None,
        enabled,
    }
}

#[test]
fn health_names_the_target_problem_once_the_lists_are_read() {
    let mut names = Destinations {
        providers: vec![place("local", None, true), place("paused", None, false)],
        pools: vec![place("max", Some(0), true), place("pro", Some(2), true)],
        loaded: true,
    };
    let at = |names: &Destinations, t: Target, on| names.health(Some(&t), on, true);
    assert_eq!(
        at(&names, Target::Pool("max".into()), true),
        Health::NoReadyAccount(false)
    );
    assert_eq!(
        at(&names, Target::Pool("pro".into()), true),
        Health::Serving
    );
    assert_eq!(
        at(&names, Target::Pool("gone".into()), true),
        Health::Missing(TargetKind::Pool)
    );
    assert_eq!(
        at(&names, Target::Provider("paused".into()), true),
        Health::ProviderOff
    );
    assert_eq!(
        at(&names, Target::Provider("local".into()), false),
        Health::Off
    );
    names.loaded = false;
    assert_eq!(
        at(&names, Target::Pool("gone".into()), true),
        Health::Serving
    );
}

#[test]
fn an_unpriced_model_behind_a_fallback_needs_prices() {
    let mut pool = place("max", Some(1), true);
    pool.fallback = Some("hosted".into());
    let names = Destinations {
        providers: Vec::new(),
        pools: vec![pool.clone()],
        loaded: true,
    };
    let max = Target::Pool("max".into());
    assert_eq!(names.health(Some(&max), true, false), Health::NeedsPrices);
    assert_eq!(names.health(Some(&max), true, true), Health::Serving);
    pool.ready = Some(0);
    let names = Destinations {
        pools: vec![pool],
        ..names
    };
    // The fallback refuses an unpriced model, so nothing serves it.
    assert_eq!(
        names.health(Some(&max), true, false),
        Health::NoReadyAccount(false)
    );
    assert_eq!(
        names.health(Some(&max), true, true),
        Health::NoReadyAccount(true)
    );
}
