use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag};

/// One piece of a parsed reply. Every string is shown as text, never as markup.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    Code(String),
    Break,
    Rule,
    Element(Kind, Vec<Node>),
}

/// The elements a reply may use. Anything else, raw HTML included, falls back to text.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Paragraph,
    Heading(u8),
    Quote,
    CodeBlock(Option<String>),
    List(Option<u64>),
    Item,
    Table,
    TableHead,
    TableRow,
    TableCell,
    Emphasis,
    Strong,
    Strike,
    /// Only `http`, `https` and `mailto` targets; another scheme makes the text plain.
    Link(String),
    /// A container with no element of its own, such as a link with an unsafe target.
    Span,
}

/// Parses CommonMark with tables and strikethrough into a tree the console renders safely.
pub fn parse(text: &str) -> Vec<Node> {
    let mut stack: Vec<(Kind, Vec<Node>)> = vec![(Kind::Span, Vec::new())];
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for event in Parser::new_ext(text, options) {
        let node = match event {
            Event::Start(tag) => {
                stack.push((kind(tag), Vec::new()));
                continue;
            }
            Event::End(_) => {
                if stack.len() < 2 {
                    continue;
                }
                let Some((kind, children)) = stack.pop() else {
                    continue;
                };
                Node::Element(kind, children)
            }
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => Node::Text(t.into_string()),
            Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                Node::Code(t.into_string())
            }
            Event::SoftBreak => Node::Text(" ".into()),
            Event::HardBreak => Node::Break,
            Event::Rule => Node::Rule,
            Event::TaskListMarker(done) => Node::Text(if done { "[x] " } else { "[ ] " }.into()),
            Event::FootnoteReference(t) => Node::Text(format!("[{t}]")),
        };
        if let Some((_, children)) = stack.last_mut() {
            children.push(node);
        }
    }
    // A stream cut mid-element still shows what arrived.
    while stack.len() > 1 {
        if let Some((kind, children)) = stack.pop()
            && let Some((_, parent)) = stack.last_mut()
        {
            parent.push(Node::Element(kind, children));
        }
    }
    stack.pop().map(|(_, nodes)| nodes).unwrap_or_default()
}

fn kind(tag: Tag) -> Kind {
    match tag {
        // A raw HTML block shows as a paragraph of its source text.
        Tag::Paragraph | Tag::HtmlBlock => Kind::Paragraph,
        Tag::Heading { level, .. } => Kind::Heading(match level {
            HeadingLevel::H1 => 1,
            HeadingLevel::H2 => 2,
            HeadingLevel::H3 => 3,
            _ => 4,
        }),
        Tag::BlockQuote(_) => Kind::Quote,
        Tag::CodeBlock(CodeBlockKind::Fenced(lang)) if !lang.is_empty() => {
            Kind::CodeBlock(Some(lang.chars().take(32).collect()))
        }
        Tag::CodeBlock(_) => Kind::CodeBlock(None),
        Tag::List(start) => Kind::List(start),
        Tag::Item => Kind::Item,
        Tag::Table(_) => Kind::Table,
        Tag::TableHead => Kind::TableHead,
        Tag::TableRow => Kind::TableRow,
        Tag::TableCell => Kind::TableCell,
        Tag::Emphasis => Kind::Emphasis,
        Tag::Strong => Kind::Strong,
        Tag::Strikethrough => Kind::Strike,
        // An image becomes a link to it, so a reply never loads a remote resource by itself.
        Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } if is_safe_href(&dest_url) => {
            Kind::Link(dest_url.into_string())
        }
        _ => Kind::Span,
    }
}

fn is_safe_href(href: &str) -> bool {
    let lower = href.trim_start().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

#[cfg(test)]
mod tests {
    use super::{Kind, Node, parse};

    fn text(s: &str) -> Node {
        Node::Text(s.into())
    }

    #[test]
    fn raw_html_stays_text() {
        let nodes = parse("<script>alert(1)</script>\n\nhi <b>there</b>");
        assert_eq!(
            nodes[0],
            Node::Element(Kind::Paragraph, vec![text("<script>alert(1)</script>\n")])
        );
        let Node::Element(Kind::Paragraph, inline) = &nodes[1] else {
            panic!("{nodes:?}")
        };
        assert!(inline.contains(&text("<b>")));
    }

    #[test]
    fn only_web_links_become_links() {
        let nodes = parse("[ok](https://example.com) [bad](javascript:alert(1)) ![img](data:x)");
        let Node::Element(Kind::Paragraph, inline) = &nodes[0] else {
            panic!("{nodes:?}")
        };
        assert_eq!(
            inline[0],
            Node::Element(Kind::Link("https://example.com".into()), vec![text("ok")])
        );
        assert_eq!(inline[2], Node::Element(Kind::Span, vec![text("bad")]));
        assert_eq!(inline[4], Node::Element(Kind::Span, vec![text("img")]));
    }

    #[test]
    fn code_blocks_keep_their_text_and_language() {
        let nodes = parse("```rust\nfn main() {}\n```\nand `x < y`");
        assert_eq!(
            nodes[0],
            Node::Element(
                Kind::CodeBlock(Some("rust".into())),
                vec![text("fn main() {}\n")]
            )
        );
        let Node::Element(Kind::Paragraph, inline) = &nodes[1] else {
            panic!("{nodes:?}")
        };
        assert_eq!(inline[1], Node::Code("x < y".into()));
    }

    #[test]
    fn an_unfinished_stream_still_renders() {
        let nodes = parse("```\npartial");
        assert_eq!(
            nodes,
            vec![Node::Element(Kind::CodeBlock(None), vec![text("partial")])]
        );
    }
}
