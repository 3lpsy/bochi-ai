use super::finish::Finished;
use super::restore::Restore;
use super::resume::Resume;
use super::stage::{Seat, Stage};
use super::stepper::{STEPS, Stepper};
use super::{models::AddModels, pick::Pick, plan::ConfirmPlan, pool::AddToPool, waiting::Waiting};
use bochi_ai_webui_kit_core::{Crumb, PageHeader};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_providers::ProviderCatalogEntryData;
use bochi_ai_wire_subscriptions::{PlanSource, SubscriptionConnectedData};
use dioxus::prelude::*;

/// `/subscriptions/new`: choose, sign in, paste the callback URL, confirm the plan, pool it, add models.
/// Once the account exists the step lives in the query string, so a reload resumes it.
#[component]
pub(crate) fn Connect() -> Element {
    let (mut stage, mut opened) = super::location::use_wizard_route();
    let mut skipped = use_signal(|| false);
    // True once the wizard was re-entered from a link: nobody signed in during this visit.
    let mut resumed = use_signal(|| false);
    // Polling and the paste can both report success; only the first moves the wizard on.
    let mut connected = move |state: String, done: SubscriptionConnectedData| {
        let next = match &*stage.peek() {
            Stage::SignIn(entry, session) if session.state == state => {
                skipped.set(done.plan_source != PlanSource::Default);
                Stage::after_connect(entry.clone(), done)
            }
            _ => return,
        };
        stage.set(next);
    };
    let mut restart = move || {
        resumed.set(false);
        skipped.set(false);
        stage.set(Stage::Pick);
    };
    let active = match &*stage.read() {
        Stage::Pick => 0,
        Stage::SignIn(..) => 1 + usize::from(opened()),
        Stage::Plan(..) => 3,
        Stage::Pool(..) => 4,
        Stage::Models(..) => 5,
        Stage::Done(..) => STEPS.len(),
        // The step is unknown until the link's records are read.
        Stage::Restore(_) => 0,
    };
    rsx! {
        PageHeader {
            title: "Connect subscription",
            crumbs: vec![Crumb::link("Subscriptions", Resource::Subscriptions.list()), Crumb::here("Connect")],
            subtitle: "Sign in with a Claude, ChatGPT or Google plan. Bochi creates the account, pools it and adds its models.",
        }
        if !matches!(&*stage.read(), Stage::Restore(_)) {
            Stepper { active, skipped: skipped() }
        }
        div { class: "wizard",
            match stage() {
                Stage::Restore(resume) => rsx! {
                    Restore {
                        key: "{resume:?}", resume,
                        onloaded: move |next| { resumed.set(true); stage.set(next); },
                        onrestart: move |_| restart(),
                    }
                },
                Stage::Pick => rsx! {
                    Pick {
                        onstart: move |(entry, session)| { opened.set(false); stage.set(Stage::SignIn(entry, session)); },
                        onimported: move |(entry, done): (ProviderCatalogEntryData, SubscriptionConnectedData)| {
                            skipped.set(done.plan_source != PlanSource::Default);
                            stage.set(Stage::after_connect(entry, done));
                        },
                    }
                },
                Stage::SignIn(entry, session) => rsx! {
                    Waiting {
                        key: "{session.state}",
                        entry,
                        session: session.clone(),
                        opened: opened(),
                        onopen: move |_| opened.set(true),
                        onconnected: move |done| connected(session.state.clone(), done),
                        onrestart: move |_| restart(),
                    }
                },
                Stage::Plan(entry, done) => rsx! {
                    ConfirmPlan {
                        entry: entry.clone(),
                        done: done.clone(),
                        resumed: resumed(),
                        onsaved: move |plan| {
                            let mut done = done.clone();
                            done.plan = plan;
                            stage.set(Stage::Pool(entry.clone(), done));
                        },
                    }
                },
                Stage::Pool(entry, done) => rsx! {
                    AddToPool {
                        done: done.clone(),
                        resumed: resumed(),
                        onpooled: move |pool: Option<String>| stage.set(match pool {
                            Some(pool) => Stage::Models(entry.clone(), Seat::of(&done), pool),
                            None => Stage::Done(Seat::of(&done), None, Vec::new()),
                        }),
                    }
                },
                Stage::Models(entry, seat, pool) => rsx! {
                    AddModels {
                        kind: entry.kind,
                        provider: seat.provider.clone(),
                        pool: pool.clone(),
                        plan: seat.plan,
                        onfinish: move |models| stage.set(Stage::Done(seat.clone(), Some(pool.clone()), models)),
                    }
                },
                Stage::Done(seat, pool, models) => rsx! {
                    Finished {
                        done: seat.done.clone(),
                        pool,
                        models,
                        resumed: resumed(),
                        onpool: move |_| {
                            let account = seat.done.as_ref().map(|d| d.account.clone());
                            stage.set(Stage::Restore(Ok(Resume { account, ..Resume::default() })));
                        },
                    }
                },
            }
        }
    }
}
