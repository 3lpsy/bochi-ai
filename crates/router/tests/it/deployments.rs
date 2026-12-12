use super::model_gateway::{ADMIN, ok, send};
use axum::{Router, http::StatusCode};
use bochi_ai_access::Access;
use bochi_ai_gateway::Gateway;
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};

struct Catalog {
    _dir: tempfile::TempDir,
    store: RecordStore,
    app: Router,
}

impl Catalog {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = RecordStore::connect(&dir.path().join("catalog"), &[6; 32])
            .await
            .unwrap();
        let access = Access::new(store.clone(), ADMIN, "https://gateway.example").unwrap();
        let gateway = Gateway::new(store.clone(), access.clone(), None, None).unwrap();
        let app = bochi_ai_router::router(
            store.clone(),
            access,
            gateway,
            dir.path().into(),
            None,
            Default::default(),
        );
        Self {
            _dir: dir,
            store,
            app,
        }
    }

    async fn provider(&self, id: &str) -> Value {
        let row = ok(&self.app, "POST", "/api/admin/records/providers", ADMIN, json!({
            "id":id,"data":{"kind":"compatible","base_url":"https://example.test/v1","auth":"bearer","metered":false}
        })).await;
        ok(
            &self.app,
            "POST",
            &format!("/api/admin/providers/{id}/credential"),
            ADMIN,
            json!({"token":"fictional-service-credential"}),
        )
        .await;
        row
    }

    async fn model(&self, alias: &str, target: &str) -> Value {
        ok(&self.app, "POST", "/api/admin/records/models", ADMIN, json!({
            "id":alias,"data":{"target":target,"upstream_model":"org/model","enabled":true,"max_output_tokens":30}
        })).await
    }

    async fn legacy_deployment(&self) -> Value {
        let provider = self.provider("managed").await;
        let model = self.model("chat", "provider:managed").await;
        for id in ["external", "secondary"] {
            self.store
                .put(
                    "deployment_ids",
                    id,
                    json!({
                        "alias":"chat","incarnation":model["incarnation"],
                        "provider":"managed","provider_incarnation":provider["incarnation"]
                    }),
                    None,
                )
                .await
                .unwrap();
        }
        model
    }
}

#[tokio::test]
async fn native_and_compatibility_writes_preserve_explicit_upstream_names_and_provider_settings() {
    let catalog = Catalog::new().await;
    let provider = catalog.provider("edge").await;
    let app = &catalog.app;
    let request = json!({
        "model_name":"chat", "model_info":{"id":"external"},
        "litellm_params":{"target":"provider:edge","model":"org/series/model","input_cost_per_token":0.000001}
    });
    ok(app, "POST", "/model/new", ADMIN, request.clone()).await;
    let model = ok(
        app,
        "GET",
        "/api/admin/records/models/chat",
        ADMIN,
        Value::Null,
    )
    .await;
    assert_eq!(model["data"]["target"], "provider:edge");
    assert_eq!(model["data"]["upstream_model"], "org/series/model");
    assert_eq!(model["data"]["input_micros_per_million"], 1_000_000);
    assert_eq!(
        ok(
            app,
            "GET",
            "/api/admin/records/providers/edge",
            ADMIN,
            Value::Null
        )
        .await,
        provider
    );

    let other = json!({"model_name":"other", "model_info":{"id":"external"},"litellm_params":{"model":"edge/series/model"}});
    assert_eq!(
        send(app, "POST", "/model/new", ADMIN, other).await.0,
        StatusCode::CONFLICT
    );
    assert!(
        catalog
            .store
            .get("models", "other")
            .await
            .unwrap()
            .is_none()
    );
    ok(
        app,
        "POST",
        "/api/admin/records/providers",
        ADMIN,
        json!({"id":"accounts", "data":{"kind":"codex"}}),
    )
    .await;
    ok(
        app,
        "POST",
        "/api/admin/records/pools",
        ADMIN,
        json!({
            "id":"edge", "data":{"provider":"accounts","plan":"pro","members":[]}
        }),
    )
    .await;
    let ambiguous = json!({"model_name":"other","litellm_params":{"model":"edge/series/model"}});
    let (status, message) = send(app, "POST", "/model/new", ADMIN, ambiguous).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(message.contains("ambiguous target"));
    let response = ok(
        app,
        "POST",
        "/model/update",
        ADMIN,
        json!({
            "model_info":{"id":"external"},"litellm_params":{"model":"org/next"}
        }),
    )
    .await;
    assert_eq!(response["litellm_params"]["model"], "org/next");
    let before = ok(
        app,
        "GET",
        "/api/admin/records/models/chat",
        ADMIN,
        Value::Null,
    )
    .await;
    assert_eq!(before["data"]["upstream_model"], "org/next");
    let (status, message) = send(app, "POST", "/model/update", ADMIN, json!({
        "model_name":"chat","litellm_params":{"model":"anthropic/example","api_key":"fixture-token","api_base":"https://new.example/v1"}
    })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(message.contains("configure the provider"));
    assert!(!message.contains("fixture-token"));
    assert_eq!(
        ok(
            app,
            "GET",
            "/api/admin/records/models/chat",
            ADMIN,
            Value::Null
        )
        .await,
        before
    );
    assert_eq!(
        catalog.store.list("provider_secret").await.unwrap().len(),
        1
    );
    assert_eq!(catalog.store.list("providers").await.unwrap().len(), 2);
}

#[tokio::test]
async fn deleting_by_native_alias_compatibility_alias_or_deployment_id_releases_all_owned_records()
{
    for id in ["native", "chat", "external"] {
        let catalog = Catalog::new().await;
        let model = catalog.legacy_deployment().await;
        if id == "native" {
            let path = format!(
                "/api/admin/records/models/chat?version={}",
                model["version"]
            );
            assert_eq!(
                send(&catalog.app, "DELETE", &path, ADMIN, Value::Null)
                    .await
                    .0,
                StatusCode::NO_CONTENT
            );
        } else {
            ok(
                &catalog.app,
                "POST",
                "/model/delete",
                ADMIN,
                json!({"id":id}),
            )
            .await;
        }
        for kind in ["models", "deployment_ids", "providers", "provider_secret"] {
            assert!(
                catalog.store.list(kind).await.unwrap().is_empty(),
                "{id}: {kind}"
            );
        }
        catalog.provider("explicit").await;
        ok(
            &catalog.app,
            "POST",
            "/model/new",
            ADMIN,
            json!({
                "model_name":"chat", "model_info":{"id":"external"},
                "litellm_params":{"target":"provider:explicit","model":"org/new"}
            }),
        )
        .await;
    }
}

#[tokio::test]
async fn retiring_and_retargeting_managed_deployments_preserves_shared_or_replaced_providers() {
    let catalog = Catalog::new().await;
    catalog.legacy_deployment().await;
    let replacement = catalog.provider("explicit").await;
    catalog.model("other", "provider:managed").await;
    ok(
        &catalog.app,
        "POST",
        "/model/update",
        ADMIN,
        json!({
            "model_info":{"id":"external"}, "litellm_params":{"target":"provider:explicit"}
        }),
    )
    .await;
    for row in catalog.store.list("deployment_ids").await.unwrap() {
        assert!(row.data.get("provider").is_none());
    }
    ok(
        &catalog.app,
        "POST",
        "/model/delete",
        ADMIN,
        json!({"id":"chat"}),
    )
    .await;
    assert!(
        catalog
            .store
            .get("models", "other")
            .await
            .unwrap()
            .is_some()
    );
    for id in ["managed", "explicit"] {
        assert!(catalog.store.get("providers", id).await.unwrap().is_some());
    }
    assert_eq!(
        catalog.store.list("provider_secret").await.unwrap().len(),
        2
    );

    let row = catalog.model("copy", "provider:explicit").await;
    catalog.store.put("deployment_ids", "old", json!({
        "alias":"copy","incarnation":row["incarnation"],"provider":"explicit","provider_incarnation":"expired-incarnation"
    }), None).await.unwrap();
    ok(
        &catalog.app,
        "POST",
        "/model/delete",
        ADMIN,
        json!({"id":"old"}),
    )
    .await;
    assert_eq!(
        ok(
            &catalog.app,
            "GET",
            "/api/admin/records/providers/explicit",
            ADMIN,
            Value::Null
        )
        .await,
        replacement
    );
    assert_eq!(
        catalog.store.list("provider_secret").await.unwrap().len(),
        2
    );
}

#[tokio::test]
async fn retrying_a_historical_alias_deletion_or_creation_reclaims_stale_bindings() {
    for operation in ["chat", "external", "create"] {
        let catalog = Catalog::new().await;
        let model = catalog.legacy_deployment().await;
        // Reproduce an old server's committed state after it deleted only the model.
        catalog
            .store
            .delete("models", "chat", model["version"].as_i64().unwrap())
            .await
            .unwrap();
        if operation != "create" {
            ok(
                &catalog.app,
                "POST",
                "/model/delete",
                ADMIN,
                json!({"id":operation}),
            )
            .await;
            assert!(
                catalog
                    .store
                    .list("deployment_ids")
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert!(
                catalog
                    .store
                    .list("provider_secret")
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert!(catalog.store.list("providers").await.unwrap().is_empty());
        } else {
            ok(
                &catalog.app,
                "POST",
                "/model/new",
                ADMIN,
                json!({
                    "model_name":"chat","model_info":{"id":"external"},
                    "litellm_params":{"target":"provider:managed","model":"org/new"}
                }),
            )
            .await;
            let active = catalog.store.get("models", "chat").await.unwrap().unwrap();
            let bindings = catalog.store.list("deployment_ids").await.unwrap();
            assert_eq!(bindings.len(), 1);
            assert_eq!(
                bindings[0].data,
                json!({"alias":"chat","incarnation":active.incarnation})
            );
            assert_eq!(
                catalog.store.list("provider_secret").await.unwrap().len(),
                1
            );
        }
    }
}
