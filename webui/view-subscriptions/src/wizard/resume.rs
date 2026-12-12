use bochi_ai_webui_paths::{Resource, param, with_param};
use bochi_ai_wire_meta::is_valid_id;

/// The steps a pair of IDs cannot tell apart on their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Confirm the plan, before the account joins a pool.
    Plan,
    /// The summary after the last step.
    Done,
}

impl Step {
    const fn name(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Done => "done",
        }
    }
}

/// Where the wizard stands, as its query string says it: `account`, `pool` and `step`. A reload
/// or a "Finish setup" link re-enters the wizard from these, so they are untrusted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Resume {
    pub account: Option<String>,
    pub pool: Option<String>,
    pub step: Option<Step>,
}

impl Resume {
    /// The step a route names: `None` for a fresh wizard, an error for values that are not IDs
    /// or that name no step together.
    pub(super) fn parse(route: &str) -> Result<Option<Self>, &'static str> {
        let id = |key: &str, problem: &'static str| match param(route, key) {
            Some(value) if is_valid_id(&value) => Ok(Some(value)),
            Some(_) => Err(problem),
            None => Ok(None),
        };
        let account = id("account", "The account in this link is not a valid ID.")?;
        let pool = id("pool", "The pool in this link is not a valid ID.")?;
        let step = match param(route, "step").as_deref() {
            None => None,
            Some("plan") => Some(Step::Plan),
            Some("done") => Some(Step::Done),
            Some(_) => return Err("This link names a step the wizard does not have."),
        };
        match (&account, &pool, step) {
            (None, None, None) => Ok(None),
            (None, None, Some(_)) => Err("This link names a step but no account or pool."),
            // The plan is confirmed before any pool is chosen.
            (_, Some(_), Some(Step::Plan)) => {
                Err("This link names a step the wizard does not have.")
            }
            _ => Ok(Some(Self {
                account,
                pool,
                step,
            })),
        }
    }

    /// `route` with this position written into its query; other parameters stay.
    pub(super) fn apply(&self, route: &str) -> String {
        let route = with_param(route, "account", self.account.as_deref());
        let route = with_param(&route, "pool", self.pool.as_deref());
        with_param(&route, "step", self.step.map(Step::name))
    }
}

/// The wizard at "Add to pool" for an account that is in none.
pub(crate) fn finish_setup(account: &str) -> String {
    Resume {
        account: Some(account.to_owned()),
        ..Resume::default()
    }
    .apply(&Resource::Subscriptions.create())
}

#[cfg(test)]
mod tests {
    use super::{Resume, Step, finish_setup};

    fn at(account: Option<&str>, pool: Option<&str>, step: Option<Step>) -> Resume {
        Resume {
            account: account.map(Into::into),
            pool: pool.map(Into::into),
            step,
        }
    }

    #[test]
    fn each_step_round_trips_through_the_query_and_keeps_other_parameters() {
        assert_eq!(Resume::parse("/subscriptions/new"), Ok(None));
        assert_eq!(Resume::parse("/subscriptions/new?kind=claude"), Ok(None));
        for resume in [
            at(Some("claude-a"), None, Some(Step::Plan)),
            at(Some("claude-a"), None, None),
            at(Some("claude-a"), Some("claude-max-20x"), None),
            at(Some("claude-a"), Some("claude-max-20x"), Some(Step::Done)),
            at(Some("claude-a"), None, Some(Step::Done)),
            at(None, Some("claude-max-20x"), None),
        ] {
            let route = resume.apply("/subscriptions/new?kind=claude");
            assert!(route.contains("kind=claude"), "{route}");
            assert_eq!(Resume::parse(&route), Ok(Some(resume)), "{route}");
        }
        let cleared = Resume::default().apply("/subscriptions/new?account=a&pool=p&step=done");
        assert_eq!(cleared, "/subscriptions/new");
        assert_eq!(finish_setup("a.b"), "/subscriptions/new?account=a.b");
    }

    #[test]
    fn values_that_are_not_ids_or_name_no_step_are_refused() {
        for route in [
            "/subscriptions/new?account=a%2Fb",
            "/subscriptions/new?account=a+b&pool=p",
            "/subscriptions/new?pool=..",
            "/subscriptions/new?account=a&pool=%3Cscript%3E",
            "/subscriptions/new?account=a&step=models",
            "/subscriptions/new?step=done",
            "/subscriptions/new?pool=p&step=plan",
            "/subscriptions/new?account=a&pool=p&step=plan",
        ] {
            assert!(Resume::parse(route).is_err(), "{route}");
        }
        let long = format!("/subscriptions/new?account={}", "a".repeat(129));
        assert!(Resume::parse(&long).is_err());
    }
}
