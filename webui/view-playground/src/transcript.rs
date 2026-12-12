use super::reply_facts::ReplyFacts;
use bochi_ai_webui_kit_core::{Icon, IconName, StatusBadge, copy_text, use_toaster};
use bochi_ai_webui_markdown::Markdown;
use bochi_ai_webui_provider_playground::{Message, Role, RunState};
use dioxus::prelude::*;

/// The conversation, newest last, with the composer under it and Copy as curl above.
#[component]
pub(crate) fn Transcript(
    messages: Vec<Message>,
    state: RunState,
    elapsed_ms: Option<i64>,
    draft: String,
    ondraft: EventHandler<String>,
    ready: bool,
    /// What the empty composer says, such as why it cannot send yet.
    placeholder: String,
    running: bool,
    curl: Callback<(), String>,
    onsend: EventHandler<()>,
    onstop: EventHandler<()>,
    onnew: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let (tone, label) = state.badge();
    let can_send = ready && !running && !draft.trim().is_empty();
    rsx! {
        section { class: "panel play-panel play-chat", aria_label: "Chat",
            header { class: "play-head",
                h2 { "Chat" }
                StatusBadge { tone, label }
                if let Some(ms) = elapsed_ms {
                    span { class: "muted", "{bochi_ai_webui_format::number(ms)} ms" }
                }
                div { class: "play-head-actions",
                    button { class: "button", r#type: "button", onclick: move |_| onnew.call(()),
                        Icon { name: IconName::Plus } "New session"
                    }
                    button { class: "button", r#type: "button",
                        onclick: move |_| {
                            let command = curl.call(());
                            async move {
                                if copy_text(&command).await {
                                    toaster.success("Copied as curl");
                                } else {
                                    toaster.error("The browser blocked the clipboard.");
                                }
                            }
                        },
                        Icon { name: IconName::Copy } "Copy as curl"
                    }
                }
            }
            div { class: "chat-log", role: "log", aria_live: "polite",
                if messages.is_empty() {
                    p { class: "chat-empty muted", "Choose a model and a key, then send a message." }
                }
                for (i, message) in messages.iter().enumerate() {
                    div { key: "{i}", class: bubble_class(message),
                        div { class: "chat-role",
                            "{message.role.label()}"
                            if let Some(model) = &message.model { span { class: "muted", " · {model}" } }
                        }
                        if message.content.is_empty() && running && i + 1 == messages.len() {
                            div { class: "chat-text muted", "Thinking…" }
                        } else if message.role == Role::Assistant && !message.failed {
                            div { class: "chat-text", Markdown { text: message.content.clone() } }
                        } else {
                            div { class: "chat-text plain", "{message.content}" }
                        }
                        if let Some(id) = &message.request_id {
                            ReplyFacts { key: "{id}", request_id: id.clone() }
                        }
                    }
                }
            }
            form { class: "chat-composer",
                onsubmit: move |event| {
                    event.prevent_default();
                    if can_send { onsend.call(()); }
                },
                label { class: "visually-hidden", r#for: "play-message", "Message" }
                textarea {
                    id: "play-message",
                    class: "control",
                    rows: 3,
                    maxlength: 100000,
                    placeholder,
                    value: "{draft}",
                    oninput: move |e| ondraft.call(e.value()),
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Enter && !e.modifiers().shift() {
                            e.prevent_default();
                            if can_send { onsend.call(()); }
                        }
                    },
                }
                if running {
                    button { class: "button", r#type: "button", onclick: move |_| onstop.call(()), Icon { name: IconName::Stop } "Stop" }
                } else {
                    button { class: "button primary", r#type: "submit", disabled: !can_send, Icon { name: IconName::Play } "Send" }
                }
            }
        }
    }
}

fn bubble_class(message: &Message) -> &'static str {
    match (message.role, message.failed) {
        (_, true) => "chat-message failed",
        (Role::User, _) => "chat-message user",
        (Role::Assistant, _) => "chat-message assistant",
    }
}
