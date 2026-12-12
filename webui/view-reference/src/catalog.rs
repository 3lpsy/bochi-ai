use bochi_ai_route_catalog::{BOCHI, MANAGEMENT, NATIVE, OPENAI};
use bochi_ai_webui_kit_table::TableRow;

/// A catalog entry: method, path and operation name.
type Endpoint = (&'static str, &'static str, &'static str);

/// The API families in the order the filter lists them.
pub(crate) const FAMILIES: &[(&str, &[Endpoint])] = &[
    ("Bochi", BOCHI),
    ("OpenAI v1", OPENAI),
    ("Provider-native", NATIVE),
    ("Compatibility", MANAGEMENT),
];

pub(crate) const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// One operation of the catalog as the table shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Operation {
    pub family: &'static str,
    pub method: &'static str,
    pub path: &'static str,
    pub resource: &'static str,
    pub label: String,
}

impl TableRow for Operation {
    fn key(&self) -> String {
        format!("{} {} {}", self.family, self.method, self.path)
    }
}

/// What the filter bar selects. Empty fields match everything.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Filter {
    pub text: String,
    pub family: String,
    pub resource: String,
    pub method: String,
}

impl Filter {
    fn is_match(&self, op: &Operation) -> bool {
        let needle = self.text.trim().to_lowercase();
        (self.family.is_empty() || self.family == op.family)
            && (self.resource.is_empty() || self.resource == op.resource)
            && (self.method.is_empty() || self.method == op.method)
            && (op.path.to_lowercase().contains(&needle)
                || op.label.to_lowercase().contains(&needle))
    }
}

/// Every operation, in catalog order.
pub(crate) fn operations() -> Vec<Operation> {
    FAMILIES
        .iter()
        .flat_map(|&(family, entries)| {
            entries.iter().map(move |&(method, path, name)| Operation {
                family,
                method,
                path,
                resource: resource(path),
                label: operation_label(name),
            })
        })
        .collect()
}

/// The operations the filter keeps, and the resources of the selected family for its dropdown.
pub(crate) fn select(all: &[Operation], filter: &Filter) -> (Vec<Operation>, Vec<&'static str>) {
    let mut resources = all
        .iter()
        .filter(|op| filter.family.is_empty() || filter.family == op.family)
        .map(|op| op.resource)
        .collect::<Vec<_>>();
    resources.sort_unstable();
    resources.dedup();
    let rows = all
        .iter()
        .filter(|op| filter.is_match(op))
        .cloned()
        .collect();
    (rows, resources)
}

/// "createChatCompletion" and "list_models" read as "Create chat completion" and "List models".
fn operation_label(name: &str) -> String {
    let mut label = String::new();
    for c in name.chars() {
        if matches!(c, '_' | '-') {
            label.push(' ');
            continue;
        }
        if c.is_uppercase() && label.ends_with(|last: char| last.is_ascii_lowercase()) {
            label.push(' ');
        }
        if label.is_empty() {
            label.extend(c.to_uppercase());
        } else {
            label.extend(c.to_lowercase());
        }
    }
    label
}

/// The first path segment that names a resource, skipping version and API prefixes.
fn resource(path: &'static str) -> &'static str {
    path.split('/')
        .find(|part| !matches!(*part, "" | "v1" | "v1beta" | "api" | "admin" | "records"))
        .unwrap_or("Other")
}

#[cfg(test)]
mod tests {
    use super::{Filter, operation_label, operations, resource, select};

    #[test]
    fn labels_and_resources_read_cleanly() {
        assert_eq!(
            operation_label("createChatCompletion"),
            "Create chat completion"
        );
        assert_eq!(operation_label("list_models"), "List models");
        assert_eq!(resource("/v1/chat/completions"), "chat");
    }

    #[test]
    fn filters_narrow_rows_and_resources() {
        let all = operations();
        let filter = Filter {
            family: "OpenAI v1".into(),
            method: "POST".into(),
            ..Filter::default()
        };
        let (rows, resources) = select(&all, &filter);
        assert!(!rows.is_empty());
        assert!(
            rows.iter()
                .all(|op| op.family == "OpenAI v1" && op.method == "POST")
        );
        assert!(resources.contains(&"chat"));
    }
}
