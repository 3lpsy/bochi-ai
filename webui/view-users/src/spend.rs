use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::keys;
use bochi_ai_webui_format::{count, money};
use bochi_ai_webui_kit_core::Skeleton;
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_wire_keys::native::VirtualKeyListParams;
use dioxus::prelude::*;

const PAGE_SIZE: usize = 100;
/// More pages than any person's keys need; stops a runaway loop on a bad total.
const MAX_PAGES: usize = 20;

/// What a user's keys spent this calendar month (UTC), and the caps that bound it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnedSpend {
    pub spent_micros: i64,
    pub keys: usize,
    /// The sum of the keys' caps; `None` when any key has no cap, so nothing bounds the total.
    pub limit_micros: Option<i64>,
}

impl OwnedSpend {
    /// Adds one key's month spend and its cap, the tighter of its own and its budget's.
    fn add(&mut self, spent_micros: i64, limit_micros: Option<i64>) {
        self.limit_micros = if self.keys == 0 {
            limit_micros
        } else {
            self.limit_micros
                .zip(limit_micros)
                .map(|(sum, cap)| sum.saturating_add(cap))
        };
        self.spent_micros = self.spent_micros.saturating_add(spent_micros);
        self.keys += 1;
    }

    /// "of $60.00 across 2 keys", "2 keys, no limit", or "No keys".
    pub(crate) fn note(&self) -> String {
        let keys = count(self.keys as i64, "key", "keys");
        match (self.keys, self.limit_micros) {
            (0, _) => "No keys".into(),
            (_, Some(limit)) => format!("of {} across {keys}", money(limit)),
            (_, None) => format!("{keys}, no limit"),
        }
    }
}

/// Sums every key the user owns. The key list answers only with keys the caller may read.
async fn owned_spend(user_id: String) -> Result<OwnedSpend, ApiError> {
    let mut total = OwnedSpend::default();
    for page in 1..=MAX_PAGES {
        let params = VirtualKeyListParams {
            page,
            page_size: PAGE_SIZE,
            user_id: Some(user_id.clone()),
            ..Default::default()
        };
        let found = keys::list(&params).await?;
        let last = found.items.len() < PAGE_SIZE;
        for row in found.items {
            total.add(row.data.spend_micros, row.data.budget_limit_micros);
        }
        if last {
            break;
        }
    }
    Ok(total)
}

/// The "Spend this month" fact on a user's page: the month's spend of the keys they own.
#[component]
pub(crate) fn SpendFact(user_id: String) -> Element {
    let mut spend = use_resource(use_reactive!(|user_id| owned_spend(user_id)));
    let read = spend.read();
    rsx! {
        div {
            dt { "Spend this month" }
            match &*read {
                None => rsx! { dd { Skeleton {} } },
                Some(Err(_)) => rsx! {
                    dd { LookupRetry { error: "Could not load spend.".to_string(), shown: true, onretry: move |_| spend.restart() } }
                },
                Some(Ok(total)) => rsx! {
                    dd { "{money(total.spent_micros)}" }
                    dd { class: "muted", "{total.note()}" }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedSpend;

    #[test]
    fn capped_keys_sum_to_one_limit() {
        let mut total = OwnedSpend::default();
        total.add(12_400_000, Some(40_000_000));
        total.add(600_000, Some(20_000_000));
        assert_eq!((total.spent_micros, total.keys), (13_000_000, 2));
        assert_eq!(total.limit_micros, Some(60_000_000));
        assert_eq!(total.note(), "of $60.00 across 2 keys");
    }

    #[test]
    fn one_uncapped_key_removes_the_limit() {
        let mut total = OwnedSpend::default();
        total.add(1_000_000, Some(5_000_000));
        total.add(2_000_000, None);
        total.add(0, Some(5_000_000));
        assert_eq!(total.limit_micros, None);
        assert_eq!(total.note(), "3 keys, no limit");
        assert_eq!(OwnedSpend::default().note(), "No keys");
    }
}
