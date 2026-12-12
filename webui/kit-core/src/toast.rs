use dioxus::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct Toast {
    id: u64,
    message: String,
    error: bool,
}

/// Raises short notices in the console's toast region. Get it with `use_toaster()`.
#[derive(Clone, Copy)]
pub struct Toaster {
    items: Signal<Vec<Toast>>,
    next: Signal<u64>,
}

impl Toaster {
    pub fn success(self, message: impl Into<String>) {
        self.push(message.into(), false);
    }
    pub fn error(self, message: impl Into<String>) {
        self.push(message.into(), true);
    }
    fn push(mut self, message: String, error: bool) {
        let id = *self.next.peek();
        self.next.set(id + 1);
        let mut items = self.items;
        items.write().push(Toast { id, message, error });
        // Errors stay until dismissed; a notice clears itself even if its caller unmounts.
        if !error {
            dioxus::core::spawn_forever(async move {
                #[cfg(target_arch = "wasm32")]
                gloo_timers::future::TimeoutFuture::new(4_000).await;
                if let Ok(mut list) = items.try_write() {
                    list.retain(|toast| toast.id != id);
                }
            });
        }
    }
    fn dismiss(mut self, id: u64) {
        self.items.write().retain(|toast| toast.id != id);
    }
}

pub fn use_toaster() -> Toaster {
    use_context::<Toaster>()
}

/// Provides the `Toaster` to its children and renders the notices. The console shell mounts it once.
#[component]
pub fn ToastRegion(children: Element) -> Element {
    let toaster = use_context_provider(|| Toaster {
        items: Signal::new(Vec::new()),
        next: Signal::new(0),
    });
    let items = toaster.items.read().clone();
    rsx! {
        {children}
        div { class: "toasts", role: "status", aria_live: "polite",
            for toast in items {
                div { key: "{toast.id}", class: if toast.error { "toast error" } else { "toast" },
                    super::Icon { name: if toast.error { super::IconName::Alert } else { super::IconName::Check } }
                    span { "{toast.message}" }
                    button {
                        class: "icon-button",
                        r#type: "button",
                        aria_label: "Dismiss",
                        onclick: move |_| toaster.dismiss(toast.id),
                        super::Icon { name: super::IconName::Close, size: 14 }
                    }
                }
            }
        }
    }
}
