use crate::PageTitle;
use dioxus::prelude::*;

/// One breadcrumb. The last crumb is the current page and has no link.
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub label: String,
    pub to: Option<String>,
}
impl Crumb {
    pub fn link(label: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            to: Some(to.into()),
        }
    }
    pub fn here(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            to: None,
        }
    }
}

/// Breadcrumbs, title, an optional muted line and right-aligned actions. Also sets the browser title.
#[component]
pub fn PageHeader(
    title: String,
    #[props(default)] crumbs: Vec<Crumb>,
    subtitle: Option<String>,
    /// Shown beside the title, such as a status badge.
    aside: Option<Element>,
    actions: Option<Element>,
) -> Element {
    rsx! {
        PageTitle { text: title.clone() }
        header { class: "page-header",
            if !crumbs.is_empty() {
                nav { class: "crumbs", aria_label: "Breadcrumb",
                    ol {
                        for crumb in crumbs {
                            li { key: "{crumb.label}",
                                if let Some(to) = crumb.to {
                                    Link { to, "{crumb.label}" }
                                } else {
                                    span { aria_current: "page", "{crumb.label}" }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "page-title",
                div { class: "page-heading",
                    h1 { "{title}" }
                    {aside}
                }
                if let Some(actions) = actions {
                    div { class: "page-actions", {actions} }
                }
            }
            if let Some(text) = subtitle {
                p { class: "page-subtitle", "{text}" }
            }
        }
    }
}
