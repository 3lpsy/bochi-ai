use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use bochi_ai_handlers_shared::Error;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{RecordDeleteParams, RecordUpdateData};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use bochi_ai_wire_providers::ProviderConfigData;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn ok<T>(result: Result<T, Error>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => panic!("unexpected handler error {}: {}", err.0, err.1),
    }
}

fn err_status<T>(result: Result<T, Error>) -> StatusCode {
    match result {
        Ok(_) => panic!("expected handler error, got Ok"),
        Err(err) => err.0,
    }
}

async fn temp_store() -> (std::path::PathBuf, RecordStore) {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("bochi-handlers-records-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = RecordStore::connect(&dir.join("test.sqlite"), &[9u8; 32])
        .await
        .unwrap();
    (dir, store)
}

fn model(target: &str, resource_team: Option<&str>) -> ModelDeploymentConfigData {
    serde_json::from_value(json!({
        "target": target,
        "upstream_model": "gpt-test",
        "resource_team": resource_team,
        "max_output_tokens": 1024,
        "enabled": true
    }))
    .unwrap()
}

#[tokio::test]
async fn target_owner_blocks_shared_hijack_and_pool_fallback_and_releases_on_reassign_and_delete() {
    let (dir, store) = temp_store().await;
    store
        .put(
            "providers",
            "prov-a",
            json!({"kind":"compatible","base_url":"https://a.example"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "providers",
            "prov-b",
            json!({"kind":"compatible","base_url":"https://b.example"}),
            None,
        )
        .await
        .unwrap();
    store
        .put("teams", "team-a", json!({"team_id":"team-a"}), None)
        .await
        .unwrap();

    // Shared model uses prov-a; claiming prov-a as dedicated must be rejected.
    let tx = store.begin_write().await.unwrap();
    ok(crate::write_model_in(
        &store,
        &tx,
        "shared-m",
        model("provider:prov-a", None),
        None,
    )
    .await);
    let hijack = crate::write_model_in(
        &store,
        &tx,
        "ded-m",
        model("provider:prov-a", Some("team-a")),
        None,
    )
    .await;
    assert_eq!(err_status(hijack), StatusCode::CONFLICT);
    assert!(
        store
            .get_in(&tx, "target_owner", "provider:prov-a")
            .await
            .unwrap()
            .is_none()
    );

    // Pool using prov-b as fallback blocks claiming prov-b as dedicated.
    store
        .put_in(
            &tx,
            "pools",
            "pool-1",
            json!({"provider":"sub-p","fallback":"prov-b","members":[]}),
            None,
        )
        .await
        .unwrap();
    let pool_hijack = crate::write_model_in(
        &store,
        &tx,
        "ded-b",
        model("provider:prov-b", Some("team-a")),
        None,
    )
    .await;
    assert_eq!(err_status(pool_hijack), StatusCode::CONFLICT);
    tx.commit().await.unwrap();

    // Dedicated model on a fresh provider claims target_owner, releases on reassignment, and releases on delete.
    store
        .put(
            "providers",
            "prov-c",
            json!({"kind":"compatible","base_url":"https://c.example"}),
            None,
        )
        .await
        .unwrap();
    store
        .put(
            "providers",
            "prov-d",
            json!({"kind":"compatible","base_url":"https://d.example"}),
            None,
        )
        .await
        .unwrap();
    let tx = store.begin_write().await.unwrap();
    let saved = ok(crate::write_model_in(
        &store,
        &tx,
        "ded-c",
        model("provider:prov-c", Some("team-a")),
        None,
    )
    .await);
    assert!(
        store
            .get_in(&tx, "target_owner", "provider:prov-c")
            .await
            .unwrap()
            .is_some()
    );
    let moved = ok(crate::write_model_in(
        &store,
        &tx,
        "ded-c",
        model("provider:prov-d", Some("team-a")),
        Some(saved.version),
    )
    .await);
    assert!(
        store
            .get_in(&tx, "target_owner", "provider:prov-c")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get_in(&tx, "target_owner", "provider:prov-d")
            .await
            .unwrap()
            .is_some()
    );
    ok(crate::delete_model_in(&store, &tx, &moved).await);
    assert!(
        store
            .get_in(&tx, "target_owner", "provider:prov-d")
            .await
            .unwrap()
            .is_none()
    );
    tx.commit().await.unwrap();

    // Provider deletion removes any leftover target_owner row for that provider.
    let prov_c = store.get("providers", "prov-c").await.unwrap().unwrap();
    store
        .put("target_owner", "provider:prov-c", json!("team-a"), None)
        .await
        .unwrap();
    ok(crate::remove::record(&store, "providers", "prov-c", prov_c.version).await);
    assert!(
        store
            .get("target_owner", "provider:prov-c")
            .await
            .unwrap()
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn catalog_rejects_colons_invalid_versions_and_missing_settings_returns_not_found() {
    let (dir, store) = temp_store().await;

    let bad_provider = crate::records::write(
        &store,
        "providers",
        "bad:id",
        json!({"kind":"compatible","base_url":"https://a.example"}),
        None,
    )
    .await;
    assert_eq!(err_status(bad_provider), StatusCode::BAD_REQUEST);

    let bad_version = crate::catalog::update::<ProviderConfigData>(
        State(store.clone()),
        Path("prov-x".into()),
        Json(
            serde_json::from_value::<
                RecordUpdateData<crate::catalog::CatalogFields<ProviderConfigData>>,
            >(
                json!({"version": 0, "data": {"kind":"compatible","base_url":"https://a.example"}})
            )
            .unwrap(),
        ),
    )
    .await;
    assert_eq!(err_status(bad_version), StatusCode::BAD_REQUEST);

    let bad_delete = crate::catalog::remove::<ProviderConfigData>(
        State(store.clone()),
        Path("prov-x".into()),
        Query(RecordDeleteParams { version: 0 }),
    )
    .await;
    assert_eq!(err_status(bad_delete), StatusCode::BAD_REQUEST);

    let missing_settings = crate::settings::remove(&store, "settings", "gateway", 1).await;
    assert_eq!(err_status(missing_settings), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(&dir);
}
