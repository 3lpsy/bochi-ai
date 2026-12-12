use crate::{
    SubscriptionError, accounts, candidates,
    catalog::{ProviderConfigData, now},
    credentials::{self, Tokens},
    links::validate_provider_links_in,
    monitor, quotas, remote, resolve, rotation,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscription_balancing::Candidate;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use serde_json::json;
use std::path::PathBuf;

struct TempStore {
    store: RecordStore,
    dir: PathBuf,
}

impl TempStore {
    async fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("bochi-sub-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = RecordStore::connect(&dir.join("db.sqlite"), &[7u8; 32])
            .await
            .unwrap();
        Self { store, dir }
    }
}

impl Drop for TempStore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sample_tokens(access: &str, expires_at: Option<i64>) -> Tokens {
    Tokens {
        generation: uuid::Uuid::new_v4().to_string(),
        access: access.into(),
        refresh: Some("ref-1".into()),
        expires_at,
        account_id: Some("acct-1".into()),
    }
}

#[test]
fn oauth_token_403_is_transient_while_api_403_stays_unauthorized() {
    assert!(matches!(
        remote::status_error(403, false),
        SubscriptionError::Upstream
    ));
    assert!(matches!(
        remote::status_error(401, false),
        SubscriptionError::Unauthorized
    ));
    assert!(matches!(
        remote::status_error(400, false),
        SubscriptionError::Unauthorized
    ));
    assert!(matches!(
        remote::status_error(403, true),
        SubscriptionError::Unauthorized
    ));
}

#[tokio::test]
async fn refresh_save_survives_unrelated_metadata_edits_on_account_and_provider() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let provider = store
        .put(
            "providers",
            "codex",
            json!({"kind": "codex", "name": "Codex"}),
            None,
        )
        .await
        .unwrap();
    let account = store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro", "name": "Original"}),
            None,
        )
        .await
        .unwrap();
    let tokens = sample_tokens("access-1", Some(now() + 3600));
    let tx = store.begin_write().await.unwrap();
    credentials::save_in(store, &tx, &account, &provider, &tokens, None)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut loaded = credentials::load(store, &account, &provider)
        .await
        .unwrap()
        .unwrap();
    let lease_version = loaded
        .claim_refresh(store, &account, &provider)
        .await
        .unwrap();

    // Unrelated metadata edits bump both versions while the OAuth refresh is in flight.
    store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro", "name": "Renamed"}),
            Some(account.version),
        )
        .await
        .unwrap();
    store
        .put(
            "providers",
            "codex",
            json!({"kind": "codex", "name": "Codex Renamed"}),
            Some(provider.version),
        )
        .await
        .unwrap();

    let mut rotated = tokens.clone();
    rotated.access = "access-2".into();
    rotated.refresh = Some("ref-2".into());
    credentials::save(store, &account, &provider, &rotated, Some(lease_version))
        .await
        .unwrap();

    let after = credentials::load(store, &account, &provider)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.tokens.access, "access-2");
    assert_eq!(after.tokens.refresh.as_deref(), Some("ref-2"));
}

#[tokio::test]
async fn note_failure_401_marks_refresh_needed_and_clear_refresh_error_clears_cooldown() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let provider = store
        .put("providers", "codex", json!({"kind": "codex"}), None)
        .await
        .unwrap();
    let account = store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "pools",
            "pool-1",
            json!({"provider": "codex", "plan": "pro", "stale": "last_resort", "members": [{"account": "acc-1", "weight": 1}]}),
            None,
        )
        .await
        .unwrap();
    let tokens = sample_tokens("access-1", Some(now() + 7200));
    let tx = store.begin_write().await.unwrap();
    credentials::save_in(store, &tx, &account, &provider, &tokens, None)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let dst = resolve(store, "pool:pool-1", "gpt-5", None).await.unwrap();
    quotas::note_failure(store, &dst, 401, Some(300))
        .await
        .unwrap();
    let a = accounts::account(store, "acc-1").await.unwrap();
    let obs = quotas::read(store, &a, &tokens.generation).await.unwrap();
    assert!(obs.refresh_needed);
    assert!(obs.cooldown_until > now());

    quotas::clear_refresh_error(store, &a, &tokens)
        .await
        .unwrap();
    let cleared = quotas::read(store, &a, &tokens.generation).await.unwrap();
    assert!(!cleared.refresh_needed);
    assert_eq!(cleared.cooldown_until, 0);
}

#[tokio::test]
async fn candidate_ranking_reads_vault_metadata_without_decrypting_non_selected_members() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let provider_row = store
        .put("providers", "codex", json!({"kind": "codex"}), None)
        .await
        .unwrap();
    let provider: ProviderConfigData = serde_json::from_value(provider_row.data.clone()).unwrap();
    let a1 = store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    let a2 = store
        .put(
            "subscriptions",
            "acc-2",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    let pool_row = store
        .put(
            "pools",
            "pool-1",
            json!({
                "provider": "codex",
                "plan": "pro",
                "strategy": "priority",
                "stale": "last_resort",
                "members": [{"account": "acc-1", "weight": 1}, {"account": "acc-2", "weight": 1}]
            }),
            None,
        )
        .await
        .unwrap();
    let pool: SubscriptionPoolConfigData = serde_json::from_value(pool_row.data.clone()).unwrap();
    let tx = store.begin_write().await.unwrap();
    credentials::save_in(
        store,
        &tx,
        &a1,
        &provider_row,
        &sample_tokens("ok", Some(now() + 3600)),
        None,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // Write valid metadata with intentionally undecryptable ciphertext on the second member.
    let scope = format!(
        "subscription/{}/{}/codex/",
        a2.incarnation, provider_row.incarnation
    );
    store
        .put(
            "sub_secret",
            &a2.incarnation,
            json!({
                "sealed": "not-valid-ciphertext",
                "provider": scope,
                "lease_until": 0,
                "generation": "gen-2",
                "expires_at": now() + 3600
            }),
            None,
        )
        .await
        .unwrap();

    let rows = candidates::members(store, &pool, &provider_row, &provider)
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|c| c.unavailable.is_none()));
}

#[tokio::test]
async fn rotation_skips_pool_pin_write_while_existing_pin_is_fresh() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let pool_row = store
        .put(
            "pools",
            "pool-1",
            json!({
                "provider": "codex",
                "plan": "pro",
                "strategy": "priority",
                "stale": "last_resort",
                "affinity": true,
                "members": [{"account": "acc-1", "weight": 1}]
            }),
            None,
        )
        .await
        .unwrap();
    let pool: SubscriptionPoolConfigData = serde_json::from_value(pool_row.data.clone()).unwrap();
    let rows = vec![Candidate {
        account: "acc-1".into(),
        unavailable: None,
        checked_at: Some(now()),
        windows: vec![],
    }];

    let first = rotation::select(
        store,
        &pool_row,
        &pool,
        &rows,
        "gpt-5",
        Some("sess-1"),
        true,
    )
    .await
    .unwrap();
    assert_eq!(first.account.as_deref(), Some("acc-1"));
    let pins = store.list("pool_pin").await.unwrap();
    assert_eq!(pins.len(), 1);
    let initial_version = pins[0].version;

    // A second sticky selection within half TTL must not rewrite the pin record.
    let second = rotation::select(
        store,
        &pool_row,
        &pool,
        &rows,
        "gpt-5",
        Some("sess-1"),
        true,
    )
    .await
    .unwrap();
    assert_eq!(second.account.as_deref(), Some("acc-1"));
    let pins_after = store.list("pool_pin").await.unwrap();
    assert_eq!(pins_after[0].version, initial_version);
}

#[tokio::test]
async fn pick_retries_remaining_member_when_first_selected_account_cannot_open() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let provider_row = store
        .put("providers", "codex", json!({"kind": "codex"}), None)
        .await
        .unwrap();
    let a1 = store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    let a2 = store
        .put(
            "subscriptions",
            "acc-2",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "pools",
            "pool-1",
            json!({
                "provider": "codex",
                "plan": "pro",
                "strategy": "priority",
                "stale": "last_resort",
                "members": [{"account": "acc-1", "weight": 1}, {"account": "acc-2", "weight": 1}]
            }),
            None,
        )
        .await
        .unwrap();
    let tx = store.begin_write().await.unwrap();
    credentials::save_in(
        store,
        &tx,
        &a2,
        &provider_row,
        &sample_tokens("good-token", Some(now() + 3600)),
        None,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // acc-1 ranks eligible from cached metadata, but decrypting in current() sees expired token.
    let mut expired = sample_tokens("stale", Some(now() - 10));
    expired.generation = "gen-1".into();
    let scope = format!(
        "subscription/{}/{}/codex/",
        a1.incarnation, provider_row.incarnation
    );
    let sealed = store
        .seal(&scope, &serde_json::to_vec(&expired).unwrap())
        .unwrap();
    store
        .put(
            "sub_secret",
            &a1.incarnation,
            json!({
                "sealed": sealed,
                "provider": scope,
                "lease_until": 0,
                "generation": "gen-1",
                "expires_at": now() + 3600
            }),
            None,
        )
        .await
        .unwrap();

    let dst = resolve(store, "pool:pool-1", "gpt-5", None).await.unwrap();
    assert_eq!(dst.account, "acc-2");
    assert_eq!(dst.token.as_deref(), Some("good-token"));
}

#[tokio::test]
async fn provider_update_link_validation_guards_models_subscriptions_and_fallbacks() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    store
        .put(
            "providers",
            "compat",
            json!({"kind": "compatible", "base_url": "https://api.example.test/v1", "auth": "bearer", "metered": true}),
            None,
        )
        .await
        .unwrap();
    store
        .put("providers", "codex", json!({"kind": "codex"}), None)
        .await
        .unwrap();
    store
        .put(
            "models",
            "m1",
            json!({"target": "provider:compat", "upstream_model": "x", "max_output_tokens": 100, "enabled": true}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "subscriptions",
            "acc-1",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "pools",
            "pool-1",
            json!({"provider": "codex", "plan": "pro", "members": [{"account": "acc-1", "weight": 1}], "fallback": "compat"}),
            None,
        )
        .await
        .unwrap();

    // Direct model target refuses switching compatible provider to subscription kind.
    assert!(
        validate_provider_links_in(store, store.db(), "compat", &json!({"kind": "codex"}))
            .await
            .is_err()
    );
    // Pool fallback refuses clearing metered or auth.
    assert!(
        validate_provider_links_in(
            store,
            store.db(),
            "compat",
            &json!({"kind": "compatible", "base_url": "https://api.example.test/v1", "auth": "bearer", "metered": false})
        )
        .await
        .is_err()
    );
    assert!(
        validate_provider_links_in(
            store,
            store.db(),
            "compat",
            &json!({"kind": "compatible", "base_url": "https://api.example.test/v1", "auth": "none", "metered": true})
        )
        .await
        .is_err()
    );
    // Subscription provider refuses changing kind while referenced by accounts/pools.
    assert!(
        validate_provider_links_in(store, store.db(), "codex", &json!({"kind": "claude"}))
            .await
            .is_err()
    );
    // Compatible rename keeping metered+auth stays valid.
    assert!(
        validate_provider_links_in(
            store,
            store.db(),
            "compat",
            &json!({"kind": "compatible", "name": "Renamed", "base_url": "https://api.example.test/v1", "auth": "bearer", "metered": true})
        )
        .await
        .is_ok()
    );
}

#[tokio::test]
async fn monitor_isolates_corrupt_credential_per_account_in_status_and_cycle() {
    let tmp = TempStore::new().await;
    let store = &tmp.store;
    let provider_row = store
        .put("providers", "codex", json!({"kind": "codex"}), None)
        .await
        .unwrap();
    let bad = store
        .put(
            "subscriptions",
            "acc-bad",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    let good = store
        .put(
            "subscriptions",
            "acc-good",
            json!({"provider": "codex", "plan": "pro"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "sub_secret",
            &bad.incarnation,
            json!({"corrupt": true}),
            None,
        )
        .await
        .unwrap();
    let tx = store.begin_write().await.unwrap();
    credentials::save_in(
        store,
        &tx,
        &good,
        &provider_row,
        &sample_tokens("good-token", Some(now() + 7200)),
        None,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let statuses = monitor::account_status(store).await.unwrap();
    assert_eq!(statuses.len(), 2);
    let bad_status = statuses.iter().find(|s| s.id == "acc-bad").unwrap();
    let good_status = statuses.iter().find(|s| s.id == "acc-good").unwrap();
    assert!(!bad_status.has_credential && bad_status.last_error.is_some());
    assert!(good_status.has_credential && !good_status.needs_sign_in);

    // cycle() must also finish Ok even when one account's secret is corrupt.
    monitor::cycle(store).await.unwrap();
}
