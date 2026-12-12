use super::resume::{Resume, Step};
use bochi_ai_wire_providers::{ProviderCatalogEntryData, SubscriptionPlan};
use bochi_ai_wire_subscriptions::{PlanSource, SubscriptionConnectData, SubscriptionConnectedData};

/// What the last two steps act on: the provider and plan the pool serves, and the account when
/// the wizard holds one. "Add models" from a provider's page arrives with a pool alone.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Seat {
    pub done: Option<SubscriptionConnectedData>,
    pub provider: String,
    pub plan: SubscriptionPlan,
}

impl Seat {
    pub(super) fn of(done: &SubscriptionConnectedData) -> Self {
        Self {
            provider: done.provider.clone(),
            plan: done.plan,
            done: Some(done.clone()),
        }
    }
    fn account(&self) -> Option<String> {
        self.done.as_ref().map(|d| d.account.clone())
    }
}

/// Where the wizard is. Sign-in creates the account, so later steps only adjust it.
#[derive(Clone, PartialEq)]
pub(super) enum Stage {
    Pick,
    SignIn(ProviderCatalogEntryData, SubscriptionConnectData),
    Plan(ProviderCatalogEntryData, SubscriptionConnectedData),
    Pool(ProviderCatalogEntryData, SubscriptionConnectedData),
    Models(ProviderCatalogEntryData, Seat, String),
    Done(Seat, Option<String>, Vec<String>),
    /// Re-entering from the query string: the step to load, or why the link cannot be used.
    Restore(Result<Resume, &'static str>),
}

impl Stage {
    /// After sign-in or an upload: confirm the plan only when the provider did not reveal it.
    pub(super) fn after_connect(
        entry: ProviderCatalogEntryData,
        done: SubscriptionConnectedData,
    ) -> Self {
        if done.plan_source == PlanSource::Default {
            Self::Plan(entry, done)
        } else {
            Self::Pool(entry, done)
        }
    }

    /// What the query string should say here, so a reload returns to this step. `None` leaves
    /// the address alone while a link is still being read.
    pub(super) fn resume(&self) -> Option<Resume> {
        let at = |account, pool, step| Resume {
            account,
            pool,
            step,
        };
        Some(match self {
            // No account exists before sign-in ends, so these steps start over.
            Self::Pick | Self::SignIn(..) => Resume::default(),
            Self::Plan(_, done) => at(Some(done.account.clone()), None, Some(Step::Plan)),
            Self::Pool(_, done) => at(Some(done.account.clone()), None, None),
            Self::Models(_, seat, pool) => at(seat.account(), Some(pool.clone()), None),
            Self::Done(seat, pool, _) => at(seat.account(), pool.clone(), Some(Step::Done)),
            Self::Restore(_) => return None,
        })
    }
}
