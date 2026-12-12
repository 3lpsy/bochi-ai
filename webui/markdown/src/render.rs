use super::{Kind, Node, parse};
use dioxus::prelude::*;

/// A model reply rendered as markdown. Raw HTML in the reply shows as text and links open in a
/// new tab without the console as referrer, so a reply cannot script or restyle the page.
#[component]
pub fn Markdown(text: String) -> Element {
    let nodes = parse(&text);
    rsx! {
        div { class: "markdown",
            for (i, node) in nodes.iter().enumerate() {
                Fragment { key: "{i}", {render(node)} }
            }
        }
    }
}

fn render(node: &Node) -> Element {
    match node {
        Node::Text(text) => rsx! { "{text}" },
        Node::Code(text) => rsx! { code { "{text}" } },
        Node::Break => rsx! { br {} },
        Node::Rule => rsx! { hr {} },
        Node::Element(kind, children) => element(kind, children),
    }
}

fn element(kind: &Kind, children: &[Node]) -> Element {
    let inner = rsx! {
        for (i, child) in children.iter().enumerate() {
            Fragment { key: "{i}", {render(child)} }
        }
    };
    match kind {
        Kind::Paragraph => rsx! { p { {inner} } },
        Kind::Heading(1 | 2) => rsx! { h3 { {inner} } },
        Kind::Heading(_) => rsx! { h4 { {inner} } },
        Kind::Quote => rsx! { blockquote { {inner} } },
        Kind::CodeBlock(lang) => rsx! {
            pre { "data-lang": lang.clone().unwrap_or_default(), code { {inner} } }
        },
        Kind::List(None) => rsx! { ul { {inner} } },
        Kind::List(Some(start)) => rsx! { ol { start: "{start}", {inner} } },
        Kind::Item => rsx! { li { {inner} } },
        Kind::Table => rsx! { div { class: "markdown-table", table { {inner} } } },
        Kind::TableHead => rsx! { thead { tr { {inner} } } },
        Kind::TableRow => rsx! { tr { {inner} } },
        Kind::TableCell => rsx! { td { {inner} } },
        Kind::Emphasis => rsx! { em { {inner} } },
        Kind::Strong => rsx! { strong { {inner} } },
        Kind::Strike => rsx! { s { {inner} } },
        Kind::Link(href) => rsx! {
            a { href: "{href}", target: "_blank", rel: "noopener noreferrer nofollow", {inner} }
        },
        Kind::Span => inner,
    }
}
