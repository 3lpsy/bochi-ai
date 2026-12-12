use axum::{
    extract::{FromRequestParts, MatchedPath, Request, State},
    http::request::Parts,
    middleware::Next,
    response::{IntoResponse, Response},
};
use bochi_ai_access::{Access, AccessError, resolve_principal};
use bochi_ai_wire_session::ConsoleSessionData;

pub struct Administrator(pub ConsoleSessionData);

impl FromRequestParts<Access> for Administrator {
    type Rejection = AccessError;
    async fn from_request_parts(
        parts: &mut Parts,
        access: &Access,
    ) -> Result<Self, Self::Rejection> {
        let write = !matches!(parts.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        let principal = resolve_principal(access, &parts.headers, write).await?;
        if !bochi_ai_guards::is_administrator(&principal) {
            return Err(AccessError::Forbidden);
        }
        Ok(Self(principal))
    }
}

pub async fn require_admin(
    Administrator(principal): Administrator,
    State(access): State<Access>,
    mut req: Request,
    next: Next,
) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(MatchedPath::as_str)
        .unwrap_or("");
    let tracked = !matches!(req.method().as_str(), "GET" | "HEAD" | "OPTIONS")
        && !matches!(
            route,
            "/budget/info" | "/api/auth/mapping-preview" | "/api/admin/playground/{model}"
        );
    let sensitive_read = matches!(
        route,
        "/api/admin/request-captures/{id}" | "/api/admin/request-captures/{id}/body/{side}"
    );
    if !tracked && !sensitive_read {
        req.extensions_mut().insert(principal.user_id);
        return next.run(req).await;
    }
    let route = if route == "/v1/organization/{*rest}" {
        bochi_ai_route_catalog::route_template(req.method().as_str(), req.uri().path())
            .unwrap_or(route)
    } else {
        route
    };
    let operation =
        bochi_ai_admin_audit::AuditOperation::new(&principal.user_id, req.method().as_str(), route);
    req.extensions_mut().insert(principal.user_id);
    let db = access.store().db();
    if operation.start(db).await.is_err() {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let response = operation.scope(next.run(req)).await;
    if operation
        .finish(db, response.status().as_u16())
        .await
        .is_err()
    {
        tracing::error!(
            operation_id = operation.id(),
            "could not record administrator request outcome"
        );
    }
    response
}
