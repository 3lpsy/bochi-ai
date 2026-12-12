use super::number::error;
use crate::draft::ModelDraft;
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_client_records::settings;
use bochi_ai_webui_kit_form::{Choice, Field, FormSection, NumberInput, Select};
use bochi_ai_wire_meta::RecordListParams;
use bochi_ai_wire_policy::GatewaySettingsConfigData;
use dioxus::prelude::*;

#[component]
pub(crate) fn CaptureSection(form: Signal<ModelDraft>, errors: Signal<FieldErrors>) -> Element {
    let gateway = use_resource(|| async {
        let rows = settings::list(&RecordListParams::default()).await.ok()?;
        Some(
            rows.into_iter()
                .find(|r| r.id == "gateway")
                .map(|r| r.data)
                .unwrap_or_default(),
        )
    });
    let gateway = gateway.read();
    let policy: Option<&GatewaySettingsConfigData> = gateway.as_ref().and_then(Option::as_ref);
    let inherited = |days: Option<u16>| {
        days.map_or_else(
            || "Use gateway setting".to_string(),
            |n| format!("Gateway: {n} days"),
        )
    };
    let check = |field| error(errors, field);
    let draft = form.read();
    rsx! {
        FormSection { title: "Full request logging", description: "A model can disable capture or shorten the gateway's retention periods.",
            Field { label: "Capture bodies", id: "model-capture",
                help: policy.map_or_else(|| "Capture requires full request logging at the gateway.".to_owned(), |g| format!("Gateway capture is {}.", if g.full_request_logging { "on" } else { "off" })),
                Select { id: "model-capture", value: match draft.full_request_logging { Some(true) => "on", Some(false) => "off", None => "" },
                    placeholder: "Use gateway setting", options: vec![Choice::new("on", "On when gateway capture is on"), Choice::new("off", "Off")],
                    onchange: move |v: String| form.write().full_request_logging = match v.as_str() { "on" => Some(true), "off" => Some(false), _ => None } }
            }
            div { class: "field-row",
                Field { label: "Archive after", id: "model-capture-archive", error: check("full_request_archive_days"),
                    NumberInput { id: "model-capture-archive", value: draft.full_request_archive_days.clone(), suffix: "days",
                        placeholder: inherited(policy.map(|g| g.full_request_archive_days)), invalid: check("full_request_archive_days").is_some(),
                        oninput: move |v| form.write().full_request_archive_days = v }
                }
                Field { label: "Delete after", id: "model-capture-prune", error: check("full_request_prune_days"),
                    NumberInput { id: "model-capture-prune", value: draft.full_request_prune_days.clone(), suffix: "days",
                        placeholder: inherited(policy.map(|g| g.full_request_prune_days)), invalid: check("full_request_prune_days").is_some(),
                        oninput: move |v| form.write().full_request_prune_days = v }
                }
            }
        }
    }
}
