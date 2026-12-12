use super::support::{ADMIN, App, headers};
use axum::http::StatusCode;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn token(prefix: &str, start: u8) -> String {
    let bytes: [u8; 32] = std::array::from_fn(|i| start + i as u8);
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes))
}

async fn configured() -> App {
    let app = App::new().await;
    app.post("/team/new", json!({"team_id":"ops","models":["small"]}))
        .await;
    app
}

#[tokio::test]
async fn exact_replays_recover_issuance_and_rotation_without_reactivating_old_bearers() {
    let app = configured().await;
    let admin = headers(ADMIN);
    let id = token("vk-", 0);
    let secret = token("sk-", 32);
    let replacement = token("sk-", 64);
    let key = format!("/api/admin/keys/{id}");
    let endpoint = format!("{key}/credential");
    let create = json!({"version":0,"secret":secret,"data":{"team_id":"ops","models":["small"]}});
    let (code, _, first) = app.request("PUT", &endpoint, &admin, create.clone()).await;
    assert_eq!(code, StatusCode::CREATED, "{first}");
    assert_eq!(first["key_id"], id);
    let hash = format!("{:x}", Sha256::digest(secret.as_bytes()));
    let expected = format!(
        "{:x}",
        Sha256::digest(format!("bochi:virtual-key:v1:{hash}"))
    );
    assert_eq!(first["credential_fingerprint"], expected);
    assert_eq!(first.as_object().unwrap().len(), 3);
    assert!(!first.to_string().contains(&hash) && !first.to_string().contains(&secret));
    let (code, _, repeated) = app.request("PUT", &endpoint, &admin, create.clone()).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(repeated, first);
    let mut different = create.clone();
    different["data"]["models"] = json!([]);
    assert_eq!(
        app.request("PUT", &endpoint, &admin, different).await.0,
        StatusCode::CONFLICT
    );

    let rotate = json!({"version":first["version"],"secret":replacement});
    let (code, _, second) = app.request("PUT", &endpoint, &admin, rotate.clone()).await;
    assert_eq!(code, StatusCode::OK);
    let (code, _, repeated) = app.request("PUT", &endpoint, &admin, rotate.clone()).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(repeated, second);
    assert_ne!(first["version"], second["version"]);
    assert_ne!(
        first["credential_fingerprint"],
        second["credential_fingerprint"]
    );
    let info = app.request("GET", &key, &admin, Value::Null).await.2;
    assert_eq!(
        info["credential_fingerprint"],
        second["credential_fingerprint"]
    );
    assert!(
        app.access
            .authorize_key(&headers(&secret), Some("small"))
            .await
            .is_err()
    );
    assert!(
        app.access
            .authorize_key(&headers(&replacement), Some("small"))
            .await
            .is_ok()
    );
    assert_eq!(
        app.request("PUT", &endpoint, &admin, create.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    let (_, _, edit) = app
        .request(
            "PUT",
            &key,
            &admin,
            json!({"version":second["version"],"data":{"key_alias":"edited"}}),
        )
        .await;
    assert_eq!(
        app.request("PUT", &endpoint, &admin, rotate.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    let deletion = format!("{key}?version={}", edit["version"]);
    let (status, _, revoked) = app.request("DELETE", &deletion, &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let current_rotation = json!({"version":revoked["version"],"secret":token("sk-", 96),"previous_secret":replacement});
    for body in [create, rotate, current_rotation] {
        assert_eq!(
            app.request("PUT", &endpoint, &admin, body).await.0,
            StatusCode::CONFLICT
        );
    }
    assert!(
        app.access
            .authorize_key(&headers(&replacement), Some("small"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn managed_issuance_checks_admin_scope_random_material_and_unique_credentials() {
    let app = configured().await;
    let admin = headers(ADMIN);
    let id = token("vk-", 1);
    let secret = token("sk-", 33);
    let endpoint = format!("/api/admin/keys/{id}/credential");
    let data = json!({"team_id":"ops","models":["small"]});
    let create = json!({"version":0,"secret":secret,"data":data});
    let (_, _, interactive) = app
        .request("POST", "/api/admin/keys", &admin, data.clone())
        .await;
    let collision = format!(
        "/api/admin/keys/{}/credential",
        interactive["key_id"].as_str().unwrap()
    );
    assert_eq!(
        app.request(
            "PUT",
            &collision,
            &admin,
            json!({"version":0,"data":data,"secret":interactive["secret"]})
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let user = headers(interactive["secret"].as_str().unwrap());
    assert_eq!(
        app.request("PUT", &endpoint, &user, create.clone()).await.0,
        StatusCode::UNAUTHORIZED
    );
    for body in [
        json!({"version":0,"secret":secret,"data":{"team_id":"unknown","models":[]}}),
        json!({"version":0,"secret":secret,"data":{"team_id":"ops","models":["other"]}}),
        json!({"version":0,"secret":secret,"data":{"team_id":"ops"}}),
        json!({"version":0,"secret":format!("sk-{}", "A".repeat(43)),"data":data}),
        json!({"version":0,"secret":token("sk-", 1),"data":data}),
        json!({"version":0,"secret":format!("{secret}="),"data":data}),
    ] {
        assert_eq!(
            app.request("PUT", &endpoint, &admin, body).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    assert!(app.store.get("keys", &id).await.unwrap().is_none());
    assert_eq!(
        app.request("PUT", &endpoint, &admin, create.clone())
            .await
            .0,
        StatusCode::CREATED
    );
    let second = token("vk-", 67);
    let other = format!("/api/admin/keys/{second}/credential");
    assert_eq!(
        app.request("PUT", &other, &admin, create).await.0,
        StatusCode::CONFLICT
    );
    assert!(app.store.get("keys", &second).await.unwrap().is_none());
}

#[tokio::test]
async fn importing_an_existing_opaque_id_requires_custody_and_preserves_its_grants() {
    let app = configured().await;
    let id = "vk-earlier-opaque-id";
    let fixture = json!({"id":id,"key_alias":"worker","team_id":"ops","models":["small"],"blocked":false,"revoked":false});
    let tx = app.store.begin_write().await.unwrap();
    let row = app
        .store
        .put_in(&tx, "keys", id, fixture.clone(), None)
        .await
        .unwrap();
    let original = bochi_ai_access::key_ops::mint(
        &app.access,
        &tx,
        &mut serde_json::from_value(fixture).unwrap(),
        None,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let secret = token("sk-", 10);
    let endpoint = format!("/api/admin/keys/{id}/credential");
    let admin = headers(ADMIN);
    let mut rotate = json!({"version":row.version,"secret":secret});
    assert_eq!(
        app.request("PUT", &endpoint, &admin, rotate.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    rotate["previous_secret"] = json!(token("sk-", 60));
    assert_eq!(
        app.request("PUT", &endpoint, &admin, rotate.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    rotate["previous_secret"] = json!(original);
    let (code, _, transferred) = app.request("PUT", &endpoint, &admin, rotate.clone()).await;
    assert_eq!(code, StatusCode::OK);
    let (code, _, repeated) = app.request("PUT", &endpoint, &admin, rotate).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(repeated, transferred);
    assert!(!transferred.to_string().contains(&original));
    assert!(!transferred.to_string().contains(&secret));
    let scope = app
        .access
        .authorize_key(&headers(&secret), Some("small"))
        .await
        .unwrap();
    assert_eq!(scope.key_id, id);
    assert_eq!(scope.team_id, "ops");
    assert!(
        app.access
            .authorize_key(&headers(&original), Some("small"))
            .await
            .is_err()
    );
    let next = json!({"version":transferred["version"],"secret":token("sk-", 96)});
    assert_eq!(
        app.request("PUT", &endpoint, &admin, next).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn competing_supplied_rotations_commit_once_per_revision() {
    let app = configured().await;
    let admin = headers(ADMIN);
    let id = token("vk-", 7);
    let endpoint = format!("/api/admin/keys/{id}/credential");
    let (_, _, original) = app.request("PUT", &endpoint, &admin, json!({"version":0,"secret":token("sk-", 39),"data":{"team_id":"ops","models":["small"]}})).await;
    let (left, right) = tokio::join!(
        app.request(
            "PUT",
            &endpoint,
            &admin,
            json!({"version":original["version"],"secret":token("sk-", 71)})
        ),
        app.request(
            "PUT",
            &endpoint,
            &admin,
            json!({"version":original["version"],"secret":token("sk-", 103)})
        )
    );
    let mut statuses = [left.0.as_u16(), right.0.as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
    let current = app
        .request("GET", &format!("/api/admin/keys/{id}"), &admin, Value::Null)
        .await
        .2;
    let winner = if left.0 == StatusCode::OK {
        left.2
    } else {
        right.2
    };
    assert_eq!(
        winner["credential_fingerprint"],
        current["credential_fingerprint"]
    );
    assert_eq!(winner["version"], current["version"]);
}
