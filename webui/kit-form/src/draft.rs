use super::browser;
use bochi_ai_webui_kit_core::{DraftOwner, use_toaster};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[derive(Serialize, Deserialize)]
struct StashEnvelope<T> {
    owner: String,
    value: T,
}

fn encode_stash<T: Serialize>(owner: &str, value: &T) -> Option<String> {
    if owner.is_empty() {
        return None;
    }
    serde_json::to_string(&StashEnvelope {
        owner: owner.to_owned(),
        value,
    })
    .ok()
}

fn decode_stash<T: DeserializeOwned>(owner: &str, text: &str) -> Option<T> {
    if owner.is_empty() {
        return None;
    }
    let stash: StashEnvelope<T> = serde_json::from_str(text).ok()?;
    (stash.owner == owner).then_some(stash.value)
}

/// What `FormPage` reads to guard unsaved changes: whether the draft changed and whether a save holds it.
#[derive(Clone, Copy, PartialEq)]
pub struct FormGuard {
    pub(crate) dirty: Memo<bool>,
    pub(crate) held: Signal<bool>,
}

impl FormGuard {
    pub(crate) fn is_blocking(&self) -> bool {
        (self.dirty)() && !(self.held)()
    }
}

/// A form's draft beside the value it started from. A draft that a save stashed before its session
/// ended replaces the seed once sign-in returns the same user to the same address.
pub struct FormDraft<T: 'static> {
    pub value: Signal<T>,
    initial: Signal<T>,
    owner: Signal<String>,
    held: Signal<bool>,
    dirty: Memo<bool>,
}

impl<T> Clone for FormDraft<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for FormDraft<T> {}

pub fn use_form_draft<T>(seed: impl FnOnce() -> T) -> FormDraft<T>
where
    T: Clone + PartialEq + Serialize + DeserializeOwned + 'static,
{
    let toaster = use_toaster();
    let draft_owner = try_use_context::<DraftOwner>()
        .map(|o| o.0)
        .unwrap_or_default();
    let owner = use_signal(move || draft_owner);
    let initial = use_signal(seed);
    let restored = use_hook(|| {
        let who = owner.peek().clone();
        browser::take_stash(&who).and_then(|text| decode_stash::<T>(&who, &text))
    });
    let was_restored = restored.is_some();
    let value = use_signal(|| restored.unwrap_or_else(|| initial.peek().clone()));
    use_hook(|| {
        if was_restored {
            spawn(
                async move { toaster.success("Your unsaved changes are back. Save to keep them.") },
            );
        }
    });
    let held = use_signal(|| false);
    let dirty = use_memo(move || *value.read() != *initial.read());
    FormDraft {
        value,
        initial,
        owner,
        held,
        dirty,
    }
}

impl<T: Clone + PartialEq + Serialize + 'static> FormDraft<T> {
    pub fn guard(&self) -> FormGuard {
        FormGuard {
            dirty: self.dirty,
            held: self.held,
        }
    }

    pub fn is_dirty(&self) -> bool {
        (self.dirty)()
    }

    /// Call before sending a save: keeps a copy for the sign-in round trip a 401 starts,
    /// and lifts the leave prompt while the request runs.
    pub fn hold(mut self) {
        let who = self.owner.peek().clone();
        if let Some(text) = encode_stash(&who, &*self.value.peek()) {
            browser::stash(&who, &text);
        }
        self.held.set(true);
    }

    /// Call with the save's outcome. A saved draft becomes the new baseline; after a 401 the stash
    /// stays and the prompt stays lifted, since the page is already leaving for sign-in.
    pub fn settle(mut self, saved: bool, signed_out: bool) {
        if signed_out {
            return;
        }
        browser::drop_stash(&self.owner.peek());
        if saved {
            let current = self.value.peek().clone();
            self.initial.set(current);
        }
        self.held.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_stash, encode_stash, use_form_draft};
    use bochi_ai_webui_kit_core::{DraftOwnerProvider, ToastRegion};
    use dioxus::prelude::*;

    #[test]
    fn stash_round_trips_only_for_the_same_owner() {
        let encoded = encode_stash("usr-1", &"draft text".to_string()).unwrap();
        assert_eq!(
            decode_stash::<String>("usr-1", &encoded).as_deref(),
            Some("draft text")
        );
        assert_eq!(decode_stash::<String>("usr-2", &encoded), None);
        assert_eq!(decode_stash::<String>("", &encoded), None);
        assert_eq!(encode_stash("", &"draft"), None);
        assert_eq!(decode_stash::<String>("usr-1", "\"unscoped\""), None);
    }

    #[test]
    fn use_form_draft_mounts_without_nesting_hooks() {
        #[component]
        fn Form() -> Element {
            let draft = use_form_draft(|| "initial".to_string());
            assert_eq!(draft.value.read().as_str(), "initial");
            assert_eq!(draft.owner.read().as_str(), "admin");
            rsx! { div { "{draft.value}" } }
        }

        let mut dom = VirtualDom::new(|| {
            rsx! {
                ToastRegion {
                    DraftOwnerProvider { owner: "admin".to_string(),
                        Form {}
                    }
                }
            }
        });
        dom.rebuild_in_place();
    }
}
