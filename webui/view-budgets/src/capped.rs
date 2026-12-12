use bochi_ai_webui_client_records::teams;
use bochi_ai_webui_kit_core::{EmptyState, Id, SpendMeter};
use bochi_ai_webui_kit_table::{Column, DataTable, Pager, TableRow, use_query_state};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::DirectoryPageParams;
use dioxus::prelude::*;

const PAGE_SIZE: usize = 50;

#[derive(Clone, Debug, PartialEq)]
struct Capped {
    id: String,
    name: String,
    spend: i64,
    limit: Option<i64>,
}
impl TableRow for Capped {
    fn key(&self) -> String {
        self.id.clone()
    }
}

/// Teams that cite a budget, each with this month's spend against the tighter of its caps.
#[component]
pub(crate) fn CappedTeams(budget_id: String, cap: Option<i64>) -> Element {
    let mut page = use_query_state("teams_page", 1_usize);
    let budget = use_signal(|| budget_id.clone());
    let mut list = use_resource(move || {
        let params = DirectoryPageParams {
            page: page(),
            page_size: PAGE_SIZE,
            budget_id: Some(budget()),
            ..Default::default()
        };
        async move { teams::list(&params).await }
    });
    let (total, error, rows) = match &*list.read() {
        None => (0, None, None),
        Some(Err(e)) => (0, Some(e.to_string()), None),
        Some(Ok(found)) => {
            let rows = found
                .items
                .iter()
                .map(|r| Capped {
                    id: r.id.clone(),
                    name: if r.data.team.name.trim().is_empty() {
                        r.id.clone()
                    } else {
                        r.data.team.name.clone()
                    },
                    spend: r.data.spend_micros,
                    limit: [r.data.team.max_budget_micros, cap]
                        .into_iter()
                        .flatten()
                        .min(),
                })
                .collect::<Vec<_>>();
            (found.total, None, Some(rows))
        }
    };
    rsx! {
        DataTable {
            error,
            onretry: move |_| list.restart(),
            label: "Teams on this budget",
            columns: vec![
                Column::new("team", "Team", |t: &Capped| rsx! {
                    div { class: "cell-stack",
                        Link { class: "row-title", to: Resource::Teams.detail(&t.id), "{t.name}" }
                        Id { value: t.id.clone() }
                    }
                }),
                Column::new("spend", "Spend this month", |t: &Capped| rsx! { SpendMeter { used: t.spend, limit: t.limit } }),
            ],
            rows,
            onopen: move |t: Capped| { navigator().push(Resource::Teams.detail(&t.id)); },
            empty: rsx! { EmptyState { title: "No teams on this budget", body: "Pick this budget on a team's edit page to cap it." } },
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
    }
}
