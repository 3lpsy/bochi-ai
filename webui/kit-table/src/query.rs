use bochi_ai_webui_paths::{param, with_param};
use dioxus::prelude::*;
use std::{any::Any, cell::RefCell, fmt::Display, rc::Rc, str::FromStr};

const MAX_PAGE: usize = 1_000_000;

thread_local! {
    static URL_SYNCED: RefCell<Vec<Signal<String>>> = const { RefCell::new(Vec::new()) };
}

fn mark_url_sync<T: 'static>(signal: &Signal<T>) {
    if let Some(signal) = (signal as &dyn Any).downcast_ref::<Signal<String>>() {
        URL_SYNCED.with(|list| {
            let mut list = list.borrow_mut();
            if !list.contains(signal) {
                list.push(*signal);
            }
        });
    }
}

fn clear_url_sync<T: 'static>(signal: &Signal<T>) {
    if let Some(signal) = (signal as &dyn Any).downcast_ref::<Signal<String>>() {
        URL_SYNCED.with(|list| list.borrow_mut().retain(|item| item != signal));
    }
}

/// Returns `true` when `signal` was just updated from a URL/history change rather than user input.
pub(crate) fn take_url_sync(signal: &Signal<String>) -> bool {
    URL_SYNCED.with(|list| {
        let mut list = list.borrow_mut();
        if let Some(pos) = list.iter().position(|item| item == signal) {
            list.swap_remove(pos);
            true
        } else {
            false
        }
    })
}

fn parse_param<T>(route: &str, key: &str, default: &T) -> T
where
    T: FromStr + Clone + 'static,
{
    let mut parsed = param(route, key)
        .and_then(|text| text.parse::<T>().ok())
        .unwrap_or_else(|| default.clone());
    // One-based page params (default 1) stay within 1..=1_000_000 so page=0 is never requested.
    if let Some(page) = (&mut parsed as &mut dyn Any).downcast_mut::<usize>()
        && (default as &dyn Any).downcast_ref::<usize>() == Some(&1)
    {
        *page = (*page).clamp(1, MAX_PAGE);
    }
    parsed
}

/// Mirrors one field between its control and the current history entry, including Back and Forward.
pub fn use_query_state<T>(key: &'static str, default: T) -> Signal<T>
where
    T: FromStr + Display + Clone + PartialEq + 'static,
{
    use_field(key, default, false)
}

/// Page-sized detail tabs get their own Back/Forward entries.
pub fn use_tab_route() -> Signal<String> {
    use_field("tab", String::new(), true)
}

fn use_field<T>(key: &'static str, default: T, push: bool) -> Signal<T>
where
    T: FromStr + Display + Clone + PartialEq + 'static,
{
    let route = history().current_route();
    let path = use_hook(|| {
        route
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_owned()
    });
    let fallback = default.clone();
    let decode = move |route: &str| parse_param(route, key, &fallback);
    let mut value = use_signal(|| decode(&route));
    use_drop(move || clear_url_sync(&value));
    let synced = use_hook(|| Rc::new(RefCell::new(value.peek().clone())));
    use_effect(move || {
        let route = router().full_route_string();
        if route.split(['?', '#']).next() != Some(&path) {
            return;
        }
        let address = decode(&route);
        let current = value();
        let mut previous = synced.borrow_mut();
        if address != *previous {
            previous.clone_from(&address);
            if current != address {
                mark_url_sync(&value);
                value.set(address);
            }
        } else if current != *previous {
            clear_url_sync(&value);
            let text = (current != default).then(|| current.to_string());
            *previous = current;
            let next = with_param(&route, key, text.as_deref());
            if next != route {
                if push {
                    navigator().push(next);
                } else {
                    navigator().replace(next);
                }
            }
        }
    });
    value
}

#[cfg(test)]
mod tests {
    use super::parse_param;

    #[test]
    fn page_params_clamp_to_valid_one_based_bounds() {
        assert_eq!(parse_param("/users?page=0", "page", &1_usize), 1);
        assert_eq!(parse_param("/users?page=3", "page", &1_usize), 3);
        assert_eq!(
            parse_param("/users?page=9999999", "page", &1_usize),
            1_000_000
        );
        assert_eq!(parse_param("/users?page=abc", "page", &1_usize), 1);
        assert_eq!(parse_param("/users?page=2#content", "page", &1_usize), 2);
        assert_eq!(parse_param("/users?offset=0", "offset", &0_usize), 0);
    }
}
