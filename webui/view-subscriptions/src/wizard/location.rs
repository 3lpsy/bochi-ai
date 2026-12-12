use super::{resume::Resume, stage::Stage};
use bochi_ai_webui_paths::{Resource, param, with_param};
use bochi_ai_wire_providers::ProviderCatalogEntryData;
use bochi_ai_wire_subscriptions::SubscriptionConnectData;
use dioxus::prelude::*;
use std::{cell::RefCell, rc::Rc};

type Authorization = (ProviderCatalogEntryData, SubscriptionConnectData);

#[derive(Clone, PartialEq)]
enum Position {
    Pick,
    Authorize,
    Callback,
    Saved(Result<Resume, &'static str>),
}

impl Position {
    fn parse(route: &str) -> Self {
        if param(route, "account").is_none() && param(route, "pool").is_none() {
            match param(route, "step").as_deref() {
                Some("signin") => return Self::Authorize,
                Some("callback") => return Self::Callback,
                _ => {}
            }
        }
        match Resume::parse(route) {
            Ok(None) => Self::Pick,
            Ok(Some(resume)) => Self::Saved(Ok(resume)),
            Err(problem) => Self::Saved(Err(problem)),
        }
    }

    fn stage(&self, authorization: Option<Authorization>) -> Stage {
        match self {
            Self::Pick => Stage::Pick,
            Self::Authorize | Self::Callback => match authorization {
                Some((entry, pending)) => Stage::SignIn(entry, pending),
                None => Stage::Restore(Err(
                    "This sign-in is no longer active in this page. Start over to get a fresh sign-in link.",
                )),
            },
            Self::Saved(record) => Stage::Restore(record.clone()),
        }
    }

    fn at(stage: &Stage, opened: bool) -> Option<Self> {
        match stage {
            Stage::Pick => Some(Self::Pick),
            Stage::SignIn(..) => Some(if opened {
                Self::Callback
            } else {
                Self::Authorize
            }),
            _ => stage.resume().map(|resume| Self::Saved(Ok(resume))),
        }
    }

    fn route(&self, route: &str) -> String {
        match self {
            Self::Pick => Resume::default().apply(route),
            Self::Authorize | Self::Callback => with_param(
                &Resume::default().apply(route),
                "step",
                Some(if self == &Self::Authorize {
                    "signin"
                } else {
                    "callback"
                }),
            ),
            Self::Saved(Ok(resume)) => resume.apply(route),
            Self::Saved(Err(_)) => route.to_owned(),
        }
    }
}

/// Only the wizard's position enters history. The OAuth handoff lives in this component's memory.
pub(super) fn use_wizard_route() -> (Signal<Stage>, Signal<bool>) {
    let initial = Position::parse(&history().current_route());
    let previous = use_hook(|| Rc::new(RefCell::new(initial.clone())));
    let mut stage = use_signal(|| initial.stage(None));
    let mut opened = use_signal(|| initial == Position::Callback);
    let mut authorization = use_signal(|| None::<Authorization>);
    use_effect(move || {
        let route = router().full_route_string();
        if route.split(['?', '#']).next() != Some(&Resource::Subscriptions.create()) {
            return;
        }
        let address = Position::parse(&route);
        let mut previous = previous.borrow_mut();
        if address != *previous {
            previous.clone_from(&address);
            opened.set(address == Position::Callback);
            let kind = param(&route, "kind");
            let handoff = authorization
                .peek()
                .clone()
                .filter(|(entry, _)| Some(entry.kind.name()) == kind.as_deref());
            stage.set(address.stage(handoff));
            return;
        }
        let stage = stage.read();
        if let Stage::SignIn(entry, pending) = &*stage {
            authorization.set(Some((entry.clone(), pending.clone())));
        } else if !matches!(*stage, Stage::Pick | Stage::Restore(_)) {
            authorization.set(None);
        }
        if let Some(next) = Position::at(&stage, opened())
            && next != address
        {
            let route = next.route(&route);
            *previous = next;
            navigator().push(route);
        }
    });
    (stage, opened)
}

#[cfg(test)]
mod tests {
    use super::Position;

    #[test]
    fn callback_and_authorization_locations_only_contain_public_step_information() {
        let start = "/subscriptions/new?kind=claude";
        let sign_in = Position::Authorize.route(start);
        assert_eq!(sign_in, "/subscriptions/new?kind=claude&step=signin");
        let callback = Position::Callback.route(&sign_in);
        assert_eq!(callback, "/subscriptions/new?kind=claude&step=callback");
        assert!(Position::parse(&callback) == Position::Callback);
        assert_eq!(Position::Pick.route(&callback), start);
    }
}
