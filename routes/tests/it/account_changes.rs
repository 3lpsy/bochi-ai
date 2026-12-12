use super::subscription_connect::send;
use axum::{Extension, Router, http::StatusCode};
use bochi_ai_record_store::RecordStore;
use serde_json::{Value, json};

async fn app() -> (Router, RecordStore, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let store = RecordStore::connect(&tmp.path().join("test.db"), &[29; 32])
        .await
        .unwrap();
    let app = bochi_ai_routes::subscriptions::router(store.clone(), Default::default())
        .merge(bochi_ai_routes::records::routes(store.clone()))
        .layer(Extension("operator".to_owned()));
    let pool =
        |plan: &str, members: Value| json!({"provider":"claude","plan":plan,"members":members});
    for (kind, id, data) in [
        ("providers", "claude", json!({"kind":"claude"})),
        (
            "subscriptions",
            "mine",
            json!({"provider":"claude","plan":"pro","email":"ada@example.test"}),
        ),
        (
            "pools",
            "pro-pool",
            pool("pro", json!([{"account":"mine"}])),
        ),
        ("pools", "max-pool", pool("max_20x", json!([]))),
        (
            "models",
            "sonnet",
            json!({"target":"pool:pro-pool","upstream_model":"sonnet","max_output_tokens":10,"enabled":true}),
        ),
    ] {
        store.put(kind, id, data, None).await.unwrap();
    }
    (app, store, tmp)
}

async fn members(store: &RecordStore, pool: &str) -> Value {
    store.get("pools", pool).await.unwrap().unwrap().data["members"].clone()
}

const MOVED: &str =
    r#"{"left_pools":["pro-pool"],"joined_pool":"max-pool","stranded_models":["sonnet"]}"#;

#[tokio::test]
async fn a_plan_changed_on_the_edit_page_moves_the_account_between_pools() {
    let (app, store, _tmp) = app().await;
    let row = store.get("subscriptions", "mine").await.unwrap().unwrap();
    let mut data = row.data.clone();
    data["plan"] = json!("max_20x");
    let body = json!({"version":row.version,"data":data});
    let (s, saved) = send(&app, "PUT", "/records/subscriptions/mine", body).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(saved["data"]["plan"], "max_20x");
    assert_eq!(
        saved["pool_moves"],
        serde_json::from_str::<Value>(MOVED).unwrap()
    );
    assert_eq!(members(&store, "pro-pool").await, json!([]));
    assert_eq!(
        members(&store, "max-pool").await,
        json!([{"account":"mine","weight":1}])
    );

    // A rename alone moves nothing and reports nothing.
    let row = store.get("subscriptions", "mine").await.unwrap().unwrap();
    let mut data = row.data.clone();
    data["name"] = json!("Ada");
    let body = json!({"version":row.version,"data":data});
    let (s, saved) = send(&app, "PUT", "/records/subscriptions/mine", body).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert!(saved.get("pool_moves").is_none(), "{saved}");
}

#[tokio::test]
async fn importing_into_an_account_checks_its_email_and_follows_its_plan() {
    let (app, store, _tmp) = app().await;
    let into = json!({"account":"mine"});
    let other = json!({"type":"claude","access_token":"other-access","email":"bob@example.test"});
    let body = json!({"kind":"claude","credential":other,"into":into});
    let (s, refused) = send(&app, "POST", "/subscriptions/import", body).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(
        refused.to_string().contains("different account"),
        "{refused}"
    );
    assert!(store.list("sub_secret").await.unwrap().is_empty());

    // Claude Code's own file names no email; the file's Max 20x replaces the stored Pro.
    let file = json!({"claudeAiOauth":{"accessToken":"file-access","refreshToken":"file-refresh",
        "expiresAt":1900000000000i64,"subscriptionType":"max","rateLimitTier":"default_claude_max_20x"}});
    let body = json!({"kind":"claude","credential":file,"into":into});
    let (s, done) = send(&app, "POST", "/subscriptions/import", body).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert_eq!(
        (done["account"].clone(), done["previous_plan"].clone()),
        (json!("mine"), json!("pro"))
    );
    assert_eq!(
        done["pool_moves"],
        serde_json::from_str::<Value>(MOVED).unwrap()
    );
}

#[tokio::test]
async fn a_plan_with_no_pool_says_so_and_names_models_only_the_fallback_serves() {
    let (app, store, _tmp) = app().await;
    let pool = store.get("pools", "pro-pool").await.unwrap().unwrap();
    let mut data = pool.data.clone();
    data["fallback"] = json!("anthropic-api");
    store
        .put("pools", "pro-pool", data, Some(pool.version))
        .await
        .unwrap();
    let row = store.get("subscriptions", "mine").await.unwrap().unwrap();
    let mut data = row.data.clone();
    data["plan"] = json!("max_5x");
    let body = json!({"version":row.version,"data":data});
    let (s, saved) = send(&app, "PUT", "/records/subscriptions/mine", body).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(
        saved["pool_moves"],
        json!({"left_pools":["pro-pool"],"joined_pool":null,"stranded_models":[],
            "fallback_models":["sonnet"],"missing_pool":true})
    );
    assert_eq!(members(&store, "max-pool").await, json!([]));
}
