use super::support::{ADMIN, App, headers};
use axum::http::StatusCode;
use serde_json::{Value, json};

async fn call(app: &App, method: &str, path: &str, body: Value, status: StatusCode) -> Value {
    let (actual, _, value) = app.request(method, path, &headers(ADMIN), body).await;
    assert_eq!(actual, status, "{method} {path}: {value}");
    value
}

#[tokio::test]
async fn the_create_page_segment_is_never_a_record_id() {
    let app = App::new().await;
    for (path, data) in [
        ("/api/admin/teams", json!({"models":[]})),
        ("/api/admin/budgets", json!({"max_budget_micros":1})),
        ("/api/admin/users", json!({"role":"member"})),
    ] {
        let body = json!({"id":"new","data":data});
        call(&app, "POST", path, body, StatusCode::BAD_REQUEST).await;
        let body = json!({"id":"newer","data":data});
        call(&app, "POST", path, body, StatusCode::CREATED).await;
    }
    let legacy = json!({"team_id":"new","models":[]});
    call(&app, "POST", "/team/new", legacy, StatusCode::BAD_REQUEST).await;
}

#[tokio::test]
async fn teams_and_budgets_list_their_spend_and_what_a_budget_caps() {
    let app = App::new().await;
    let budget = json!({"id":"research","data":{"name":"Research","max_budget_micros":5_000_000}});
    call(
        &app,
        "POST",
        "/api/admin/budgets",
        budget,
        StatusCode::CREATED,
    )
    .await;
    for (id, budget) in [("ops", Some("research")), ("lab", None)] {
        let body = json!({"id":id,"data":{"name":id,"models":["*"],"budget_id":budget}});
        call(&app, "POST", "/api/admin/teams", body, StatusCode::CREATED).await;
    }
    let key = json!({"team_id":"lab","models":["*"],"key_alias":"bench","budget_id":"research"});
    let key = call(&app, "POST", "/api/admin/keys", key, StatusCode::CREATED).await;
    let key_id = key["key_id"].as_str().unwrap();
    let tx = app.store.begin_write().await.unwrap();
    let ledger = app.access.ledger();
    ledger
        .reserve_in(&tx, "req-1", key_id, "lab", 0, Default::default())
        .await
        .unwrap();
    ledger.settle_in(&tx, "req-1", 1_500_000).await.unwrap();
    tx.commit().await.unwrap();

    let teams = call(&app, "GET", "/api/admin/teams", Value::Null, StatusCode::OK).await;
    let spend: Vec<_> = teams["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["id"].clone(), t["data"]["spend_micros"].clone()))
        .collect();
    assert_eq!(
        spend,
        [(json!("lab"), json!(1_500_000)), (json!("ops"), json!(0))]
    );
    let lab = call(
        &app,
        "GET",
        "/api/admin/teams/lab",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(lab["data"]["spend_micros"], 1_500_000);
    assert_eq!(lab["data"]["name"], "lab");
    let capped = "/api/admin/teams?budget_id=research";
    let capped = call(&app, "GET", capped, Value::Null, StatusCode::OK).await;
    assert_eq!(capped["total"], 1);
    assert_eq!(capped["items"][0]["id"], "ops");

    let budgets = call(
        &app,
        "GET",
        "/api/admin/budgets",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    let row = &budgets["items"][0]["data"];
    assert_eq!(
        (row["keys"].clone(), row["teams"].clone()),
        (json!(1), json!(1))
    );
    assert_eq!(row["top_spend_micros"], 1_500_000);
    assert_eq!(row["name"], "Research");
    let one = call(
        &app,
        "GET",
        "/api/admin/budgets/research",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(one["data"], *row);
    let keys = "/api/admin/keys?budget_id=research";
    let keys = call(&app, "GET", keys, Value::Null, StatusCode::OK).await;
    assert_eq!(keys["items"][0]["id"], key_id);

    let version = lab["version"].clone();
    let archive = json!({"version":version,"data":{"blocked":true}});
    call(&app, "PUT", "/api/admin/teams/lab", archive, StatusCode::OK).await;
    let active = call(
        &app,
        "GET",
        "/api/admin/teams?active=true",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(active["items"][0]["id"], "ops");
    assert_eq!(active["total"], 1);
    let bad = "/api/admin/teams?budget_id=a%2Fb";
    call(&app, "GET", bad, Value::Null, StatusCode::BAD_REQUEST).await;
}
