use super::lookups::{Names, Route};

/// One routing step split for display: the account, pool or provider it names, then the rest.
#[derive(Debug, PartialEq)]
pub(crate) struct Decision<'a> {
    /// The named record, when the step starts with the ID of one the console knows.
    pub subject: Option<(&'a str, &'a Route)>,
    /// The step's text after the subject, or all of it when nothing is linked.
    pub text: &'a str,
}

/// The gateway writes most steps as `<record id>: <reason>`. Only an exact, known ID becomes a
/// link, so free text that happens to hold a colon stays as written.
pub(crate) fn parse<'a>(step: &'a str, names: &'a Names) -> Decision<'a> {
    let named = step
        .split_once(": ")
        .and_then(|(id, rest)| Some((id, names.routes.get(id)?, rest)));
    match named {
        Some((id, route, rest)) => Decision {
            subject: Some((id, route)),
            text: rest,
        },
        None => Decision {
            subject: None,
            text: step,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lookups::RouteKind;

    fn names() -> Names {
        let mut names = Names::default();
        for (id, kind, name) in [
            ("acct-1", RouteKind::Account, "Research Max"),
            ("openrouter", RouteKind::Provider, "OpenRouter"),
            ("a:b", RouteKind::Account, "Colon ID"),
        ] {
            let route = Route {
                kind,
                name: name.into(),
            };
            names.routes.insert(id.into(), route);
        }
        names
    }

    #[test]
    fn a_known_id_becomes_the_subject() {
        let names = names();
        let step = parse("acct-1: selected by most remaining quota", &names);
        let (id, route) = step.subject.unwrap();
        assert_eq!((id, route.name.as_str()), ("acct-1", "Research Max"));
        assert_eq!(step.text, "selected by most remaining quota");
        let fallback = parse("openrouter: metered fallback permitted", &names);
        assert_eq!(fallback.subject.unwrap().1.kind, RouteKind::Provider);
    }

    #[test]
    fn an_id_holding_a_colon_still_matches_whole() {
        let names = names();
        let step = parse("a:b: upstream returned 429", &names);
        assert_eq!(step.subject.unwrap().0, "a:b");
        assert_eq!(step.text, "upstream returned 429");
    }

    #[test]
    fn unknown_or_unstructured_text_stays_whole() {
        let names = names();
        for text in [
            "WebSocket account pinned",
            "settled outstanding reservation after restart",
            "gone-account: account missing",
            "note: acct-1: selected",
            "acct-1:no space",
            "<a href=x>acct-1</a>: selected",
            "",
        ] {
            let step = parse(text, &names);
            assert_eq!((step.subject, step.text), (None, text));
        }
    }
}
