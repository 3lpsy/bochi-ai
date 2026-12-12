/// A detail page's tab in the URL, `?tab=<slug>`, where the slug is the lowercased label.
/// The first tab has no slug, so a plain detail link opens it.
pub fn tab_index(labels: &[&str], value: &str) -> usize {
    labels.iter().position(|l| slug(l) == value).unwrap_or(0)
}

/// The query value for the tab at `index`; empty for the first.
pub fn tab_value(labels: &[&str], index: usize) -> String {
    match labels.get(index) {
        Some(label) if index > 0 => slug(label),
        _ => String::new(),
    }
}

fn slug(label: &str) -> String {
    label.to_lowercase().replace(' ', "-")
}

#[cfg(test)]
mod tests {
    use super::{tab_index, tab_value};

    #[test]
    fn tabs_round_trip_through_their_slug() {
        let tabs = ["Members", "Routing preview", "Settings"];
        assert_eq!(tab_value(&tabs, 1), "routing-preview");
        assert_eq!(tab_index(&tabs, "routing-preview"), 1);
        assert_eq!(tab_value(&tabs, 0), "");
        assert_eq!(tab_index(&tabs, ""), 0);
        assert_eq!(tab_index(&tabs, "nonsense"), 0);
        assert_eq!(tab_value(&tabs, 9), "");
    }
}
