use bochi_ai_wire_directory::TeamMemberData;
use bochi_ai_wire_directory::native::{DirectoryPageData, TeamData, TeamRowData, UserData};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_session::ConsoleRole;

use super::budgets::SAMPLE_BUDGET_ID;
use super::common::{record, ts};

pub const SAMPLE_TEAM_ID: &str = "engineering";
pub const SAMPLE_USER_ID: &str = "ada";

pub fn teams_page() -> DirectoryPageData<TeamRowData> {
    let items = vec![
        team_detail(),
        record(
            "product",
            2,
            TeamRowData {
                team: TeamData {
                    name: "Product".to_owned(),
                    models: vec!["claude-sonnet-5-5".to_owned(), "qwen3.8-27b".to_owned()],
                    max_budget_micros: Some(50_000_000),
                    budget_id: Some("product-monthly".to_owned()),
                    blocked: false,
                    members: vec![TeamMemberData {
                        user_id: "marie".to_owned(),
                        role: ConsoleRole::TeamAdmin,
                    }],
                },
                spend_micros: 3_100_000,
            },
        ),
        record(
            "search",
            1,
            TeamRowData {
                team: TeamData {
                    name: "Search".to_owned(),
                    models: vec!["claude-haiku-5-5".to_owned(), "qwen3.8-27b".to_owned()],
                    max_budget_micros: Some(25_000_000),
                    budget_id: Some("search-monthly".to_owned()),
                    blocked: false,
                    members: vec![TeamMemberData {
                        user_id: "ravi".to_owned(),
                        role: ConsoleRole::TeamAdmin,
                    }],
                },
                spend_micros: 7_420_000,
            },
        ),
    ];
    let total = items.len() as u64;
    DirectoryPageData {
        items,
        page: 1,
        page_size: 50,
        total,
    }
}

pub fn team_detail() -> RecordData<TeamRowData> {
    record(
        SAMPLE_TEAM_ID,
        3,
        TeamRowData {
            team: TeamData {
                name: "Engineering".to_owned(),
                models: vec![
                    "claude-opus-5-5".to_owned(),
                    "claude-sonnet-5-5".to_owned(),
                    "codex-pro".to_owned(),
                    "qwen3.8-27b".to_owned(),
                ],
                max_budget_micros: Some(60_000_000),
                budget_id: Some(SAMPLE_BUDGET_ID.to_owned()),
                blocked: false,
                members: vec![
                    TeamMemberData {
                        user_id: "ada".to_owned(),
                        role: ConsoleRole::GatewayAdmin,
                    },
                    TeamMemberData {
                        user_id: "grace".to_owned(),
                        role: ConsoleRole::TeamAdmin,
                    },
                    TeamMemberData {
                        user_id: "linus".to_owned(),
                        role: ConsoleRole::Member,
                    },
                ],
            },
            spend_micros: 40_960_000,
        },
    )
}

pub fn users_page() -> DirectoryPageData<UserData> {
    let items = vec![
        user_detail(),
        record(
            "grace",
            1,
            UserData {
                role: ConsoleRole::TeamAdmin,
                team_id: Some("engineering".to_owned()),
                disabled: false,
                email: Some("grace@example.com".to_owned()),
                name: Some("Grace".to_owned()),
                last_sign_in_at: Some(ts(-3_600)),
            },
        ),
        record(
            "linus",
            1,
            UserData {
                role: ConsoleRole::Member,
                team_id: Some("engineering".to_owned()),
                disabled: false,
                email: Some("linus@example.com".to_owned()),
                name: Some("Linus".to_owned()),
                last_sign_in_at: Some(ts(-86_400)),
            },
        ),
        record(
            "marie",
            1,
            UserData {
                role: ConsoleRole::TeamAdmin,
                team_id: Some("product".to_owned()),
                disabled: false,
                email: Some("marie@example.com".to_owned()),
                name: Some("Marie".to_owned()),
                last_sign_in_at: Some(ts(-10_800)),
            },
        ),
        // Unassigned user so the team "Add member" modal shows an active candidate.
        record(
            "kofi",
            1,
            UserData {
                role: ConsoleRole::Member,
                team_id: None,
                disabled: false,
                email: Some("kofi@example.com".to_owned()),
                name: Some("Kofi".to_owned()),
                last_sign_in_at: Some(ts(-14_400)),
            },
        ),
    ];
    let total = items.len() as u64;
    DirectoryPageData {
        items,
        page: 1,
        page_size: 50,
        total,
    }
}

pub fn user_detail() -> RecordData<UserData> {
    record(
        SAMPLE_USER_ID,
        2,
        UserData {
            role: ConsoleRole::GatewayAdmin,
            team_id: Some("engineering".to_owned()),
            disabled: false,
            email: Some("ada@example.com".to_owned()),
            name: Some("Ada".to_owned()),
            last_sign_in_at: Some(ts(-120)),
        },
    )
}
