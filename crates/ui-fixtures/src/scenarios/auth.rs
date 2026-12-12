use bochi_ai_wire_session::AuthStatusData;

use super::populated::build;
use super::states::PROTECTED_GETS;
use crate::data as d;
use crate::schema::{Route, Scenario};

fn unauthenticated(
    description: &str,
    auth: Result<Route, serde_json::Error>,
) -> Result<Scenario, serde_json::Error> {
    let msg = "Sign in to continue.";
    let mut routes = vec![
        auth?,
        Route::get_error("/api/session", 401, msg)?,
        Route::post_error(
            "/api/auth/bootstrap",
            401,
            "That token does not match the server's.",
        )?,
        Route::get_error("/api/admin/rum-config", 401, msg)?,
        Route::post_error("/api/admin/request-captures/search", 401, msg)?,
    ];
    for path in PROTECTED_GETS {
        routes.push(Route::get_error(*path, 401, msg)?);
    }
    Ok(build(description, routes))
}

pub(crate) fn unauthenticated_with_status(
    description: &str,
    status: &AuthStatusData,
) -> Result<Scenario, serde_json::Error> {
    unauthenticated(description, Route::get_ok("/api/auth/status", status))
}

pub(crate) fn signed_out() -> Result<Scenario, serde_json::Error> {
    unauthenticated_with_status(
        "OIDC sign-in available while /api/session and protected routes return 401",
        &d::auth_status(),
    )
}

pub(crate) fn bootstrap() -> Result<Scenario, serde_json::Error> {
    unauthenticated_with_status(
        "Fresh install bootstrap checklist shown on /signin with OIDC also enabled",
        &d::bootstrap_auth_status(),
    )
}

pub(crate) fn oidc_disabled() -> Result<Scenario, serde_json::Error> {
    unauthenticated_with_status(
        "OIDC sign-in disabled so /signin directs visitors to recovery sign-in",
        &d::disabled_oidc_auth_status(),
    )
}

pub(crate) fn auth_error() -> Result<Scenario, serde_json::Error> {
    unauthenticated(
        "Gateway auth status endpoint returns 503 on /signin",
        Route::get_error(
            "/api/auth/status",
            503,
            "Authentication status is temporarily unavailable.",
        ),
    )
}

pub(crate) fn session_error() -> Result<Scenario, serde_json::Error> {
    let msg = "The gateway store is temporarily unavailable.";
    let mut routes = vec![
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_error("/api/session", 503, msg)?,
        Route::get_error("/api/admin/rum-config", 503, msg)?,
        Route::post_error("/api/admin/request-captures/search", 503, msg)?,
    ];
    for path in PROTECTED_GETS {
        routes.push(Route::get_error(*path, 503, msg)?);
    }
    Ok(build(
        "Gateway session check returns 503 unavailable",
        routes,
    ))
}

pub(crate) fn member() -> Result<Scenario, serde_json::Error> {
    let msg = "Gateway administrator access is required.";
    let mut routes = vec![
        Route::get_ok("/api/session", &d::member_session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::post_error("/api/admin/request-captures/search", 403, msg)?,
    ];
    for path in PROTECTED_GETS {
        routes.push(Route::get_error(*path, 403, msg)?);
    }
    Ok(build(
        "Signed-in member viewing the personal My access page",
        routes,
    ))
}

pub(crate) fn team_admin() -> Result<Scenario, serde_json::Error> {
    let msg = "Gateway administrator access is required.";
    let mut routes = vec![
        Route::get_ok("/api/session", &d::team_admin_session())?,
        Route::get_ok("/api/auth/status", &d::auth_status())?,
        Route::get_ok("/api/admin/rum-config", &d::rum_config())?,
        Route::get_ok("/api/spend", &d::spend_report())?,
        Route::post_error("/api/admin/request-captures/search", 403, msg)?,
    ];
    for path in PROTECTED_GETS {
        if *path != "/api/spend" {
            routes.push(Route::get_error(*path, 403, msg)?);
        }
    }
    Ok(build(
        "Signed-in team admin viewing My access with team spend requests",
        routes,
    ))
}
