#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(module = "/src/rum.js")]
    extern "C" {
        pub fn rum_start(config: JsValue, bundle_url: &str, options: JsValue);
        pub fn rum_set_user(id: &str);
        pub fn rum_clear_user();
        pub fn rum_report_error(
            kind: &str,
            target: &str,
            message: &str,
            fields: &str,
            file: &str,
            line: u32,
            column: u32,
        );
    }
}

#[cfg(any(target_arch = "wasm32", test))]
const OPTIONS: &str = r#"{
  "trace_paths": ["/api/"],
  "long_lived": ["/api/admin/playground/*"],
  "error_paths": [
    "/api/admin/playground/*",
    "/api/admin/records/models/*",
    "/api/admin/records/providers/*",
    "/api/admin/records/pools/*",
    "/api/admin/records/policies/*",
    "/api/admin/records/subscriptions/*",
    "/api/admin/records/settings/*",
    "/api/admin/records/requests/*",
    "/api/admin/providers/*/test",
    "/api/admin/providers/*/credential",
    "/api/admin/providers/*/models",
    "/api/admin/pools/*/preview",
    "/api/admin/keys/*/rotate",
    "/api/admin/keys/*",
    "/api/admin/teams/*/members/*",
    "/api/admin/teams/*",
    "/api/admin/users/*",
    "/api/admin/budgets/*",
    "/api/admin/subscriptions/connect/*/callback",
    "/api/admin/subscriptions/connect/*",
    "/api/admin/subscriptions/*/quota",
    "/api/admin/subscriptions/*/refresh",
    "/api/admin/request-captures/search",
    "/api/admin/request-captures/stats",
    "/api/admin/request-captures/*/restore",
    "/api/admin/request-captures/*/body/*",
    "/api/admin/request-captures/*"
  ]
}"#;

pub fn start(user: &str, config: &serde_json::Value) {
    #[cfg(target_arch = "wasm32")]
    {
        let (Ok(settings), Ok(options)) = (
            js_sys::JSON::parse(&config.to_string()),
            js_sys::JSON::parse(OPTIONS),
        ) else {
            return;
        };
        web::rum_set_user(user);
        web::rum_start(settings, "/vendor/openobserve-rum.js", options);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (user, config);
}

pub fn clear() {
    #[cfg(target_arch = "wasm32")]
    web::rum_clear_user();
}

#[track_caller]
pub fn report(kind: &str, message: &str, fields: &serde_json::Value) {
    #[cfg(target_arch = "wasm32")]
    {
        let loc = std::panic::Location::caller();
        web::rum_report_error(
            kind,
            "bochi_ai_webui",
            message,
            &fields.to_string(),
            loc.file(),
            loc.line(),
            loc.column(),
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (kind, message, fields);
}

pub fn install_panic_hook() {
    #[cfg(target_arch = "wasm32")]
    {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if let Some(loc) = panic.location() {
                let detail = panic.payload_as_str().unwrap_or("Browser runtime panic");
                web::rum_report_error(
                    "panic",
                    "bochi_ai_webui",
                    detail,
                    "{}",
                    loc.file(),
                    loc.line(),
                    loc.column(),
                );
            }
            previous(panic);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::OPTIONS;
    use serde_json::Value;

    #[test]
    fn rum_options_keep_single_segment_routes_and_mark_playground_long_lived() {
        let value: Value = serde_json::from_str(OPTIONS).unwrap();
        let long_lived = value["long_lived"].as_array().unwrap();
        assert!(long_lived.contains(&Value::String("/api/admin/playground/*".into())));

        let paths = value["error_paths"].as_array().unwrap();
        assert!(paths.len() <= 64);
        for collapsed in ["/api/*", "/api/admin/*", "/api/admin/records/*"] {
            assert!(!paths.contains(&Value::String(collapsed.into())));
        }
        for entry in paths {
            let path = entry.as_str().unwrap();
            assert!(path.starts_with("/api/"), "{path}");
            assert!(
                path.split('/').skip(2).all(|seg| seg == "*"
                    || (!seg.is_empty()
                        && seg.bytes().all(|b| b.is_ascii_lowercase()
                            || b.is_ascii_digit()
                            || b == b'_'
                            || b == b'-'))),
                "invalid error_path: {path}"
            );
        }
    }
}
