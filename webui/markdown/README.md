# bochi-ai-webui-markdown

Renders a model's reply as markdown without trusting it. `parse` turns CommonMark (with tables and strikethrough) into a small closed tree, `Node` and `Kind`; `Markdown { text }` renders that tree as Dioxus elements.

Nothing in a reply becomes markup: raw HTML shows as text, only `http`, `https` and `mailto` links survive, and images become links, so a reply cannot run script or load a remote resource. A stream cut mid-element still renders what arrived.

Callers: the playground transcript in [view-playground](../view-playground).
