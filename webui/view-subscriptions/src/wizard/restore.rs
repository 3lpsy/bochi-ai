use super::resume::{Resume, Step};
use super::stage::{Seat, Stage};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{models, pools, providers, subscriptions};
use bochi_ai_webui_kit_core::{EmptyState, ErrorState, IconName, Skeleton};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use bochi_ai_wire_subscriptions::{
    PlanSource, PoolMovesData, SubscriptionAccountConfigData, SubscriptionConnectedData,
};
use dioxus::prelude::*;

/// The step a link's records lead to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Plan,
    Pool,
    Models,
    Done,
}

/// Picks the step from the records the link names. A pool on another provider or plan cannot
/// route to the account, so that pair is refused; an account not yet in the pool goes back to
/// "Add to pool".
pub(super) fn target(
    step: Option<Step>,
    account: Option<(&str, &SubscriptionAccountConfigData)>,
    pool: Option<(&str, &SubscriptionPoolConfigData)>,
) -> Result<Target, String> {
    if let (Some((id, a)), Some((pool_id, p))) = (account, pool) {
        if a.provider != p.provider || a.plan != p.plan {
            return Err(format!(
                "Pool {pool_id} is on another provider or plan than account {id}."
            ));
        }
        if step.is_none() && !p.members.iter().any(|m| m.account == id) {
            return Ok(Target::Pool);
        }
    }
    Ok(match (step, account.is_some(), pool.is_some()) {
        (Some(Step::Done), _, _) => Target::Done,
        (Some(Step::Plan), _, _) => Target::Plan,
        (None, _, true) => Target::Models,
        (None, _, false) => Target::Pool,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Failure {
    /// The link names something that does not exist or does not fit; retrying cannot help.
    Unusable(String),
    Read(ApiError),
}

// A missing record is the link's fault; any other failure may pass.
fn found<T>(read: Result<T, ApiError>, missing: String) -> Result<T, Failure> {
    read.map_err(|error| match error {
        ApiError::Rejected(404, _) => Failure::Unusable(missing),
        other => Failure::Read(other),
    })
}

async fn load(resume: Resume) -> Result<Stage, Failure> {
    let account = match &resume.account {
        Some(id) => Some(found(
            subscriptions::get(id).await,
            format!("No subscription account has the ID {id}."),
        )?),
        None => None,
    };
    let pool = match &resume.pool {
        Some(id) => Some(found(
            pools::get(id).await,
            format!("No pool has the ID {id}."),
        )?),
        None => None,
    };
    let step = target(
        resume.step,
        account.as_ref().map(|a| (a.id.as_str(), &a.data)),
        pool.as_ref().map(|p| (p.id.as_str(), &p.data)),
    )
    .map_err(Failure::Unusable)?;
    let (provider, plan) = match (&account, &pool) {
        (Some(a), _) => (a.data.provider.clone(), a.data.plan),
        (None, Some(p)) => (p.data.provider.clone(), p.data.plan),
        (None, None) => return Err(Failure::Unusable("This link names no account.".into())),
    };
    let record = found(
        providers::get(&provider).await,
        format!("Provider {provider} no longer exists."),
    )?;
    let kind = record.data.kind;
    let entry = providers::catalog()
        .await
        .map_err(Failure::Read)?
        .into_iter()
        .find(|e| e.kind == kind && e.sign_in.is_some())
        .ok_or_else(|| Failure::Unusable(format!("Provider {provider} is not a subscription.")))?;
    let done = account.map(|a| SubscriptionConnectedData {
        account: a.id,
        provider: provider.clone(),
        created: false,
        email: a.data.email,
        plan,
        plan_source: PlanSource::Chosen,
        previous_plan: None,
        pool_moves: PoolMovesData::default(),
        expires_at: None,
    });
    let seat = Seat {
        done: done.clone(),
        provider,
        plan,
    };
    let pool = pool.map(|p| p.id);
    Ok(match (step, done, pool) {
        (Target::Plan, Some(done), _) => Stage::Plan(entry, done),
        (Target::Pool, Some(done), _) => Stage::Pool(entry, done),
        (Target::Models, _, Some(pool)) => Stage::Models(entry, seat, pool),
        (Target::Done, _, pool) => {
            // The summary lists what the pool serves now; the session's own list is gone.
            let here = pool.as_ref().map(|id| format!("pool:{id}"));
            let served = match &here {
                Some(here) => models::choices()
                    .await
                    .map_err(Failure::Read)?
                    .into_iter()
                    .filter(|m| m.data.target == *here)
                    .map(|m| m.id)
                    .collect(),
                None => Vec::new(),
            };
            Stage::Done(seat, pool, served)
        }
        _ => return Err(Failure::Unusable("This link names no account.".into())),
    })
}

/// Reads the records a reload or a "Finish setup" link names and hands back the step they
/// lead to. A link that cannot be used says why and offers a fresh start.
#[component]
pub(super) fn Restore(
    resume: Result<Resume, &'static str>,
    onloaded: EventHandler<Stage>,
    onrestart: EventHandler<()>,
) -> Element {
    let link = resume.clone();
    let mut loaded = use_resource(move || {
        let link = link.clone();
        async move {
            match link {
                Ok(resume) => load(resume).await,
                Err(problem) => Err(Failure::Unusable(problem.into())),
            }
        }
    });
    use_effect(move || {
        if let Some(Ok(stage)) = &*loaded.read() {
            onloaded.call(stage.clone());
        }
    });
    match &*loaded.read() {
        None | Some(Ok(_)) => {
            rsx! { Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } }
        }
        Some(Err(Failure::Read(error))) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |_| loaded.restart() }
        },
        Some(Err(Failure::Unusable(problem))) => rsx! {
            EmptyState { title: "Setup cannot resume", body: problem.clone(), icon: IconName::Alert,
                action: rsx! {
                    div { class: "page-actions",
                        Link { class: "button", to: Resource::Subscriptions.list(), "Back to subscriptions" }
                        button { r#type: "button", class: "button primary", onclick: move |_| onrestart.call(()), "Start over" }
                    }
                },
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, target};
    use crate::wizard::resume::Step;
    use bochi_ai_wire_pools::SubscriptionPoolConfigData;
    use bochi_ai_wire_subscriptions::SubscriptionAccountConfigData;
    use serde_json::json;

    fn account(plan: &str) -> SubscriptionAccountConfigData {
        serde_json::from_value(json!({"provider":"claude","plan":plan})).unwrap()
    }
    fn pool(provider: &str, plan: &str, members: &[&str]) -> SubscriptionPoolConfigData {
        let members: Vec<_> = members.iter().map(|m| json!({"account":m})).collect();
        serde_json::from_value(json!({"provider":provider,"plan":plan,"members":members})).unwrap()
    }

    #[test]
    fn the_records_pick_the_step_and_a_mismatched_pool_is_refused() {
        let a = account("max_20x");
        let joined = pool("claude", "max_20x", &["mine"]);
        let empty = pool("claude", "max_20x", &[]);
        let me = Some(("mine", &a));
        assert_eq!(target(None, me, None), Ok(Target::Pool));
        assert_eq!(target(Some(Step::Plan), me, None), Ok(Target::Plan));
        assert_eq!(target(None, me, Some(("p", &joined))), Ok(Target::Models));
        // Not a member yet: back to the pool step rather than adding models it cannot serve.
        assert_eq!(target(None, me, Some(("p", &empty))), Ok(Target::Pool));
        assert_eq!(target(None, None, Some(("p", &empty))), Ok(Target::Models));
        assert_eq!(
            target(Some(Step::Done), me, Some(("p", &joined))),
            Ok(Target::Done)
        );
        for other in [
            pool("claude", "pro", &["mine"]),
            pool("codex", "max_20x", &["mine"]),
        ] {
            let refused = target(None, me, Some(("p", &other))).unwrap_err();
            assert!(refused.contains("another provider or plan"), "{refused}");
        }
    }
}
