use super::support::{ADMIN, App, headers};
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};

async fn request(app: &App, method: &str, path: &str, body: Value, status: StatusCode) -> Value {
    let (actual, _, value) = app.request(method, path, &headers(ADMIN), body).await;
    assert_eq!(actual, status, "{method} {path}: {value}");
    value
}

/// Team reads add the month's spend to the record a write returned.
fn with_spend(mut record: Value) -> Value {
    record["data"]["spend_micros"] = json!(0);
    record
}

#[tokio::test]
async fn directory_edits_use_the_revision_read_by_the_operator() {
    let app = App::new().await;
    let path = "/api/admin/teams";
    let body =
        json!({"id":"east","data":{"name":"Dev_%","models":[],"max_budget_micros":1_234_567}});
    let (status, _, _) = app
        .request("POST", path, &HeaderMap::new(), body.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let record = request(&app, "POST", path, body, StatusCode::CREATED).await;
    assert!(record["version"].as_i64().unwrap() > 0);
    assert_eq!(record["data"]["max_budget_micros"], 1_234_567);
    let legacy = request(
        &app,
        "GET",
        "/team/info?team_id=east",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(legacy["team_info"]["max_budget"], 1.234567);
    assert_eq!(legacy["team_info"]["models"], json!([]));
    app.post(
        "/team/new",
        json!({"team_id":"west","team_alias":"Development","models":["*"]}),
    )
    .await;
    let page = request(
        &app,
        "GET",
        "/api/admin/teams?page_size=1&search=_%25",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(page["total"], 1);
    assert_eq!(page["items"][0], with_spend(record.clone()));
    let page = request(
        &app,
        "GET",
        "/api/admin/teams?page=2&page_size=1",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(page["total"], 2);
    assert_eq!(page["items"][0]["id"], "west");
    request(
        &app,
        "GET",
        "/api/admin/teams?page_size=101",
        Value::Null,
        StatusCode::BAD_REQUEST,
    )
    .await;
    let fresh = request(
        &app,
        "PUT",
        "/api/admin/teams/east",
        json!({"version":record["version"],"data":{"name":"new"}}),
        StatusCode::OK,
    )
    .await;
    request(
        &app,
        "PUT",
        "/api/admin/teams/east",
        json!({"version":record["version"],"data":{"name":"stale"}}),
        StatusCode::CONFLICT,
    )
    .await;
    request(
        &app,
        "DELETE",
        &format!("/api/admin/teams/east?version={}", record["version"]),
        Value::Null,
        StatusCode::CONFLICT,
    )
    .await;
    assert_eq!(
        request(
            &app,
            "GET",
            "/api/admin/teams/east",
            Value::Null,
            StatusCode::OK
        )
        .await,
        with_spend(fresh.clone())
    );
    app.post(
        "/team/update",
        json!({"team_id":"east","team_alias":"compatibility change"}),
    )
    .await;
    request(
        &app,
        "PUT",
        "/api/admin/teams/east",
        json!({"version":fresh["version"],"data":{"blocked":true}}),
        StatusCode::CONFLICT,
    )
    .await;
    request(
        &app,
        "POST",
        path,
        json!({"id":"no-grants","data":{"name":"No grants supplied"}}),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
}

#[tokio::test]
async fn membership_checks_both_rows_in_the_same_transaction() {
    let app = App::new().await;
    let team = request(
        &app,
        "POST",
        "/api/admin/teams",
        json!({"id":"tools","data":{"models":[]}}),
        StatusCode::CREATED,
    )
    .await;
    let user = request(
        &app,
        "POST",
        "/api/admin/users",
        json!({"id":"operator","data":{"role":"member"}}),
        StatusCode::CREATED,
    )
    .await;
    let target = "/api/admin/teams/tools/members/operator";
    let grants = |team: &Value, user: &Value| json!({"team_version":team["version"],"user_version":user["version"],"role":"team_admin"});
    let user2 = request(
        &app,
        "PUT",
        "/api/admin/users/operator",
        json!({"version":user["version"],"data":{"disabled":false}}),
        StatusCode::OK,
    )
    .await;
    request(
        &app,
        "POST",
        target,
        grants(&team, &user),
        StatusCode::CONFLICT,
    )
    .await;
    let team2 = request(
        &app,
        "PUT",
        "/api/admin/teams/tools",
        json!({"version":team["version"],"data":{"name":"Tools"}}),
        StatusCode::OK,
    )
    .await;
    request(
        &app,
        "POST",
        target,
        grants(&team, &user2),
        StatusCode::CONFLICT,
    )
    .await;
    assert_eq!(
        request(
            &app,
            "GET",
            "/api/admin/users/operator",
            Value::Null,
            StatusCode::OK
        )
        .await,
        user2
    );
    let granted = request(&app, "POST", target, grants(&team2, &user2), StatusCode::OK).await;
    assert_eq!(
        granted["data"]["members"],
        json!([{"user_id":"operator","role":"team_admin"}])
    );
    let joined = request(
        &app,
        "GET",
        "/api/admin/users/operator",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(joined["data"]["team_id"], "tools");
    let stale = format!(
        "{target}?team_version={}&user_version={}",
        granted["version"], user2["version"]
    );
    request(&app, "DELETE", &stale, Value::Null, StatusCode::CONFLICT).await;
    assert_eq!(
        request(
            &app,
            "GET",
            "/api/admin/teams/tools",
            Value::Null,
            StatusCode::OK
        )
        .await,
        with_spend(granted.clone())
    );
    let valid = format!(
        "{target}?team_version={}&user_version={}",
        granted["version"], joined["version"]
    );
    request(&app, "DELETE", &valid, Value::Null, StatusCode::NO_CONTENT).await;
    let detached = request(
        &app,
        "GET",
        "/api/admin/users/operator",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(detached["data"]["team_id"], Value::Null);
    let budget = request(
        &app,
        "POST",
        "/api/admin/budgets",
        json!({"id":"cap","data":{"max_budget_micros":1,"soft_budget_micros":1}}),
        StatusCode::CREATED,
    )
    .await;
    let delete = format!("/api/admin/budgets/cap?version={}", budget["version"]);
    request(&app, "DELETE", &delete, Value::Null, StatusCode::NO_CONTENT).await;
    request(&app, "DELETE", &delete, Value::Null, StatusCode::CONFLICT).await;
    assert_eq!(
        request(
            &app,
            "GET",
            "/api/admin/budgets/cap",
            Value::Null,
            StatusCode::OK
        )
        .await["data"]["archived"],
        true
    );
}

#[tokio::test]
async fn pickers_get_user_and_budget_names_that_older_records_can_gain() {
    let app = App::new().await;
    let user = request(
        &app,
        "POST",
        "/api/admin/users",
        json!({"id":"operator","data":{"role":"member","email":"operator@example.com","name":"Operator"}}),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(user["data"]["email"], "operator@example.com");
    assert_eq!(user["data"]["name"], "Operator");
    let found = request(
        &app,
        "GET",
        "/api/admin/users?search=OPERATOR%40",
        Value::Null,
        StatusCode::OK,
    )
    .await;
    assert_eq!(found["total"], 1);
    for email in ["operator", "a b@example.com", "x@localhost"] {
        let edit = json!({"version":user["version"],"data":{"email":email}});
        request(
            &app,
            "PUT",
            "/api/admin/users/operator",
            edit,
            StatusCode::BAD_REQUEST,
        )
        .await;
    }
    let budget = request(
        &app,
        "POST",
        "/api/admin/budgets",
        json!({"id":"cap","data":{"name":"Research monthly","max_budget_micros":5_000_000}}),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(budget["data"]["name"], "Research monthly");
    assert_eq!(budget["data"]["period"], "monthly");
    let legacy = json!({"user_id":"earlier","user_role":"member","team_id":null,"disabled":false});
    let row = app
        .store
        .put("users", "earlier", legacy, None)
        .await
        .unwrap();
    let edit = json!({"version":row.version,"data":{"name":"Earlier user"}});
    let updated = request(
        &app,
        "PUT",
        "/api/admin/users/earlier",
        edit,
        StatusCode::OK,
    )
    .await;
    assert_eq!(updated["data"]["name"], "Earlier user");
    assert!(updated["data"]["email"].is_null());
}
