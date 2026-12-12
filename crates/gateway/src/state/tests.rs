use super::Gateway;
use bochi_ai_access::{Access, AccessError};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscriptions::{import_connect, resolve};
use bochi_ai_wire_models::ModelDeploymentConfigData;
use serde_json::json;

#[tokio::test]
async fn subscription_access_follows_the_provider_and_its_resource_owner() {
    let dir = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&dir.path().join("db"), &[9; 32])
        .await
        .unwrap();
    for (kind, id, data) in [
        ("providers", "provider-a", json!({"kind":"codex"})),
        (
            "subscriptions",
            "member-a",
            json!({"provider":"provider-a","plan":"pro"}),
        ),
        (
            "pools",
            "pool-a",
            json!({"provider":"provider-a","plan":"pro","members":[{"account":"member-a"}],"stale":"last_resort"}),
        ),
    ] {
        store.put(kind, id, data, None).await.unwrap();
    }
    let file = json!({"kind":"codex","credential":{"tokens":{"access_token":"fixture","account_id":"a"}},
        "into":{"account":"member-a"}});
    import_connect(&store, &serde_json::from_value(file).unwrap())
        .await
        .unwrap();
    let dst = resolve(&store, "pool:pool-a", "chat", None).await.unwrap();
    let model: ModelDeploymentConfigData = serde_json::from_value(json!({"target":"pool:pool-a","upstream_model":"chat","enabled":true,"max_output_tokens":10})).unwrap();
    let access = Access::new(
        store.clone(),
        "isolated-bootstrap-secret-for-policy-fixture",
        "https://gateway.example",
    )
    .unwrap();

    let reserved = Gateway::new(
        store.clone(),
        access.clone(),
        None,
        Some("provider-a".into()),
    )
    .unwrap();
    assert!(matches!(
        reserved
            .ensure_destination_access(&dst, &model, "team-a")
            .await,
        Err(crate::Failure::Access(AccessError::Forbidden))
    ));
    let ordinary = Gateway::new(store.clone(), access, None, None).unwrap();
    assert!(
        ordinary
            .ensure_destination_access(&dst, &model, "team-a")
            .await
            .is_ok()
    );
    store
        .put("target_owner", "provider:provider-a", json!("team-a"), None)
        .await
        .unwrap();
    assert!(
        ordinary
            .ensure_destination_access(&dst, &model, "team-a")
            .await
            .is_ok()
    );
    assert!(matches!(
        ordinary
            .ensure_destination_access(&dst, &model, "team-b")
            .await,
        Err(crate::Failure::Access(AccessError::Forbidden))
    ));
}
