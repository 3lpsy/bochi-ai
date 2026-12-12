use bochi_ai_wire_directory::native::DirectoryPageData;
use bochi_ai_wire_keys::KeyStatus;
use bochi_ai_wire_keys::native::{
    VirtualKeyData, VirtualKeyInfoData, VirtualKeyIssuedData, VirtualKeyRowData,
};

use super::budgets::SAMPLE_BUDGET_ID;
use super::common::{record, ts};
use super::directory::SAMPLE_TEAM_ID;

pub const SAMPLE_KEY_ID: &str = "vk-3f9a8c21e0d4b7a1";
pub const SAMPLE_REVOKED_KEY_ID: &str = "vk-revoked-001";

fn workbench_key() -> VirtualKeyData {
    VirtualKeyData {
        key_id: SAMPLE_KEY_ID.to_owned(),
        key_alias: "workbench".to_owned(),
        team_id: "engineering".to_owned(),
        user_id: Some("ada".to_owned()),
        models: vec!["claude-opus-5-5".to_owned(), "codex-pro".to_owned()],
        max_budget_micros: Some(60_000_000),
        budget_id: Some(SAMPLE_BUDGET_ID.to_owned()),
        expires_at: Some(ts(2_332_800)),
        created_at: Some(ts(-2_592_000)),
        blocked: false,
        revoked: false,
        status: KeyStatus::Active,
        secret_hint: Some("sk-…91c2".to_owned()),
    }
}

pub fn keys_page() -> DirectoryPageData<VirtualKeyRowData> {
    let items = vec![
        record(
            SAMPLE_KEY_ID,
            2,
            VirtualKeyRowData {
                key: workbench_key(),
                spend_micros: 34_860_000,
                budget_limit_micros: Some(60_000_000),
                last_used_at: Some(ts(-240)),
            },
        ),
        record(
            "vk-91c2d07e5ab36f40",
            1,
            VirtualKeyRowData {
                key: VirtualKeyData {
                    key_id: "vk-91c2d07e5ab36f40".to_owned(),
                    key_alias: "label-reader".to_owned(),
                    team_id: "product".to_owned(),
                    user_id: Some("marie".to_owned()),
                    models: vec!["claude-sonnet-5-5".to_owned()],
                    max_budget_micros: None,
                    budget_id: None,
                    expires_at: None,
                    created_at: Some(ts(-1_728_000)),
                    blocked: false,
                    revoked: false,
                    status: KeyStatus::Active,
                    secret_hint: Some("sk-…0e7d".to_owned()),
                },
                spend_micros: 3_100_000,
                budget_limit_micros: None,
                last_used_at: Some(ts(-7_200)),
            },
        ),
        record(
            "vk-c5d9e0b1a7f24c33",
            1,
            VirtualKeyRowData {
                key: VirtualKeyData {
                    key_id: "vk-c5d9e0b1a7f24c33".to_owned(),
                    key_alias: "staging-agent".to_owned(),
                    team_id: "engineering".to_owned(),
                    user_id: Some("grace".to_owned()),
                    models: vec!["claude-sonnet-5-5".to_owned()],
                    max_budget_micros: Some(8_000_000),
                    budget_id: None,
                    expires_at: Some(ts(864_000)),
                    created_at: Some(ts(-3_456_000)),
                    blocked: true,
                    revoked: false,
                    status: KeyStatus::Disabled,
                    secret_hint: Some("sk-…b1c0".to_owned()),
                },
                spend_micros: 6_100_000,
                budget_limit_micros: Some(8_000_000),
                last_used_at: Some(ts(-518_400)),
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

pub fn key_info() -> VirtualKeyInfoData {
    VirtualKeyInfoData {
        credential_fingerprint: Some("sha256:91c2a0b4f8e1".to_owned()),
        version: 2,
        data: workbench_key(),
        spend_micros: 34_860_000,
    }
}

pub fn issued_virtual_key() -> VirtualKeyIssuedData {
    VirtualKeyIssuedData {
        key_id: "vk-new-20261205".to_owned(),
        version: 1,
        secret: "sk-bochi-fixture-issued-0123456789abcdef".to_owned(),
    }
}

pub fn rotated_virtual_key() -> VirtualKeyIssuedData {
    VirtualKeyIssuedData {
        key_id: SAMPLE_KEY_ID.to_owned(),
        version: 3,
        secret: "sk-bochi-fixture-rotated-fedcba9876543210".to_owned(),
    }
}

pub fn revoked_key_info() -> VirtualKeyInfoData {
    VirtualKeyInfoData {
        credential_fingerprint: Some("sha256:00deadbeef12".to_owned()),
        version: 4,
        data: VirtualKeyData {
            key_id: SAMPLE_REVOKED_KEY_ID.to_owned(),
            key_alias: "legacy-importer".to_owned(),
            team_id: SAMPLE_TEAM_ID.to_owned(),
            user_id: Some("ada".to_owned()),
            models: vec!["claude-sonnet-5-5".to_owned()],
            max_budget_micros: Some(15_000_000),
            budget_id: None,
            expires_at: None,
            created_at: Some(ts(-5_184_000)),
            blocked: false,
            revoked: true,
            status: KeyStatus::Revoked,
            secret_hint: Some("sk-…0012".to_owned()),
        },
        spend_micros: 1_250_000,
    }
}
