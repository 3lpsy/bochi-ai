use bochi_ai_webui_format::usd_from_micros;
use bochi_ai_wire_usage::DailyUsageData;

const HEADER: &str =
    "date,team,key,model,requests,successful,input_tokens,cached_tokens,output_tokens,spend_usd";

/// The daily usage rows as CSV, one line per row, text fields quoted when needed.
pub(crate) fn usage_csv(rows: &[DailyUsageData]) -> String {
    let mut out = String::from(HEADER);
    for row in rows {
        out.push('\n');
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}",
            row.date,
            quote(&row.team),
            quote(&row.key),
            quote(&row.model),
            row.requests,
            row.successful,
            row.input_tokens,
            row.cached_tokens,
            row.output_tokens,
            usd_from_micros(row.spend_micros),
        ));
    }
    out.push('\n');
    out
}

// A leading = + - @ would run as a formula in a spreadsheet, so those fields get a quote prefix.
fn quote(field: &str) -> String {
    let guarded = if field.starts_with(['=', '+', '-', '@']) {
        format!("'{field}")
    } else {
        field.to_owned()
    };
    if guarded.contains([',', '"', '\n', '\r']) || guarded != field {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// Saves `text` as a file through a temporary link; the browser shows its download prompt.
pub(crate) fn download(name: &str, text: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let save = || -> Option<()> {
            let parts = js_sys::Array::of1(&text.into());
            let options = web_sys::BlobPropertyBag::new();
            options.set_type("text/csv;charset=utf-8");
            let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options).ok()?;
            let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
            let document = web_sys::window()?.document()?;
            let link: web_sys::HtmlAnchorElement =
                document.create_element("a").ok()?.dyn_into().ok()?;
            link.set_href(&url);
            link.set_download(name);
            link.click();
            // Defer revocation so the browser finishes starting the blob download first.
            dioxus::prelude::spawn(async move {
                gloo_timers::future::TimeoutFuture::new(1_000).await;
                let _ = web_sys::Url::revoke_object_url(&url);
            });
            Some(())
        };
        let _ = save();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, text);
}

#[cfg(test)]
mod tests {
    use super::usage_csv;
    use bochi_ai_wire_usage::DailyUsageData;

    #[test]
    fn fields_with_commas_quotes_or_formulas_are_quoted() {
        let row = DailyUsageData {
            date: "2026-12-04".parse().unwrap(),
            team: "lab, east".into(),
            key: "say \"hi\"".into(),
            model: "=cmd".into(),
            requests: 3,
            successful: 2,
            input_tokens: 10,
            cached_tokens: 1,
            output_tokens: 5,
            spend_micros: 1_250_000,
            plan_requests: 0,
        };
        let csv = usage_csv(&[row]);
        let line = csv.lines().nth(1).unwrap();
        assert_eq!(
            line,
            r#"2026-12-04,"lab, east","say ""hi""","'=cmd",3,2,10,1,5,1.25"#
        );
        assert!(csv.starts_with("date,team,key,model,"));
    }
}
