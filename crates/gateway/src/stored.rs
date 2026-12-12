use super::{Gateway, error::Failure, models};
use axum::{
    Json,
    http::{Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use bochi_ai_access::KeyAccess;
use serde_json::json;

pub async fn handle(
    g: &Gateway,
    key: &KeyAccess,
    method: &Method,
    uri: &Uri,
) -> Result<Option<Response>, Failure> {
    let Some(suffix) = uri.path().strip_prefix("/v1/responses/") else {
        return Ok(None);
    };
    let (id, action) = suffix.split_once('/').unwrap_or((suffix, ""));
    if !bochi_ai_continuations::is_local_id(id) {
        return Ok(None);
    }
    let fail = |e: bochi_ai_continuations::Error| {
        Failure::Reject(e.status(), "stored response unavailable")
    };
    let stored = bochi_ai_continuations::get(&g.store, &key.team_id, &key.key_id, id)
        .await
        .map_err(fail)?;
    let model = models::get_model(g, &stored.model).await?;
    if !key
        .allowed_models
        .iter()
        .any(|m| m == "*" || m == &stored.model)
        || model
            .resource_team
            .as_ref()
            .is_some_and(|t| t != &key.team_id)
    {
        return Err(bochi_ai_access::AccessError::Forbidden.into());
    }
    let v = match (method.as_str(), action) {
        ("GET", "") => stored.response,
        ("DELETE", "") => {
            bochi_ai_continuations::remove(&g.store, &key.team_id, &key.key_id, id, &stored.model)
                .await
                .map_err(fail)?;
            json!({"object":"response.deleted","id":id,"deleted":true})
        }
        ("GET", "input_items") => {
            let p = parse_page(uri.query())?;
            bochi_ai_continuations::list_inputs(
                &stored,
                p.after.as_deref(),
                p.before.as_deref(),
                p.order.as_deref().unwrap_or("desc"),
                p.limit.unwrap_or(20),
            )
            .map_err(fail)?
        }
        _ => {
            return Err(Failure::Reject(
                StatusCode::CONFLICT,
                "operation unavailable on a completed response",
            ));
        }
    };
    Ok(Some(Json(v).into_response()))
}

#[derive(Default)]
struct Page {
    after: Option<String>,
    before: Option<String>,
    order: Option<String>,
    limit: Option<usize>,
}

fn parse_page(query: Option<&str>) -> Result<Page, Failure> {
    let mut page = Page::default();
    for (k, v) in url::form_urlencoded::parse(query.unwrap_or("").as_bytes()) {
        match k.as_ref() {
            "after" if page.after.is_none() => page.after = Some(v.into_owned()),
            "before" if page.before.is_none() => page.before = Some(v.into_owned()),
            "order" if page.order.is_none() => page.order = Some(v.into_owned()),
            "limit" if page.limit.is_none() => {
                page.limit = Some(
                    v.parse::<usize>()
                        .map_err(|_| Failure::invalid("invalid pagination"))?,
                );
            }
            "beta" | "include" | "include[]" => {}
            _ => return Err(Failure::invalid("invalid pagination")),
        }
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::parse_page;

    #[test]
    fn input_items_pagination_accepts_beta_and_include_and_rejects_unknown() {
        let p = parse_page(Some(
            "limit=10&order=asc&beta=true&include=file_search_call.results",
        ))
        .ok()
        .unwrap();
        assert_eq!(p.limit, Some(10));
        assert_eq!(p.order.as_deref(), Some("asc"));
        assert!(parse_page(Some("include[]=a&include[]=b")).is_ok());
        assert!(parse_page(Some("unknown=1")).is_err());
    }
}
