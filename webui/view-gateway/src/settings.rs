use super::draft::SettingsDraft;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::settings;
use bochi_ai_webui_kit_core::{ErrorState, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{Field, FormPage, FormSection, NumberInput, Switch, use_form_draft};
use bochi_ai_wire_meta::{RecordListParams, RecordStoreData, RecordUpdateData};
use bochi_ai_wire_policy::{GatewaySettingsConfigData, GatewaySettingsData};
use dioxus::prelude::*;

/// The settings record is a singleton under this ID.
const ID: &str = "gateway";

/// `/settings`: retention and subscription monitoring for the whole gateway.
#[component]
pub fn Settings() -> Element {
    let mut current = use_resource(|| async {
        let rows = settings::list(&RecordListParams::default()).await?;
        Ok::<_, ApiError>(rows.into_iter().find(|r| r.id == ID))
    });
    rsx! {
        PageHeader { title: "Gateway settings", subtitle: "Retention and subscription monitoring for the whole gateway." }
        match &*current.read() {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| current.restart() } },
            Some(Ok(row)) => rsx! {
                SettingsForm {
                    key: "{row.as_ref().map_or(0, |r| r.version)}",
                    row: row.clone(),
                    onsaved: move |_| current.restart(),
                }
            },
        }
    }
}

#[component]
fn SettingsForm(row: Option<GatewaySettingsData>, onsaved: EventHandler<()>) -> Element {
    let toaster = use_toaster();
    let stored = row.as_ref().map(|r| r.data.clone()).unwrap_or_default();
    let tracked = use_form_draft(|| SettingsDraft::from(&stored));
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let version = row.as_ref().map(|r| r.version);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let config = match form.read().check() {
            Ok(config) => config,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        tracked.hold();
        let result = store(version, config).await;
        busy.set(false);
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(_) => {
                toaster.success("Gateway settings saved");
                onsaved.call(());
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(other) => banner.set(Some(other.to_string())),
        }
    };
    let draft = form.read().clone();
    rsx! {
        FormPage { guard: tracked.guard(), invalid: errors.read().summary(), onsubmit: submit, cancel: "/", submit: "Save changes", busy: busy(), error: banner(),
            FormSection { title: "Request logs", description: "Retention for routing metadata and daily usage totals.",
                Field { label: "Request retention", id: "settings-requests", error: error("request_retention_days"),
                    help: "How long each request's log entry stays, from 1 to 3650 days.",
                    NumberInput { id: "settings-requests", value: draft.request_retention_days.clone(), suffix: "days",
                        invalid: error("request_retention_days").is_some(), oninput: move |v| form.write().request_retention_days = v }
                }
                Field { label: "Usage retention", id: "settings-usage", error: error("usage_retention_days"),
                    help: "How long daily usage totals stay for the Usage page and exports.",
                    NumberInput { id: "settings-usage", value: draft.usage_retention_days.clone(), suffix: "days",
                        invalid: error("usage_retention_days").is_some(), oninput: move |v| form.write().usage_retention_days = v }
                }
            }
            FormSection { title: "Full request logging", description: "Gateway admins can search and read captured request and response bodies.",
                Switch { label: "Capture request and response bodies", checked: draft.full_request_logging,
                    help: "Applies to future requests. Individual models can turn capture off.",
                    onchange: move |on| form.write().full_request_logging = on }
                div { class: "field-row",
                    Field { label: "Archive after", id: "settings-capture-archive", error: error("full_request_archive_days"),
                        help: "Compress bodies after this many days. Unarchiving restarts the archive timer.",
                        NumberInput { id: "settings-capture-archive", value: draft.full_request_archive_days.clone(), suffix: "days",
                            invalid: error("full_request_archive_days").is_some(), oninput: move |v| form.write().full_request_archive_days = v }
                    }
                    Field { label: "Delete after", id: "settings-capture-prune", error: error("full_request_prune_days"),
                        help: "Delete bodies at this age, measured from the original request.",
                        NumberInput { id: "settings-capture-prune", value: draft.full_request_prune_days.clone(), suffix: "days",
                            invalid: error("full_request_prune_days").is_some(), oninput: move |v| form.write().full_request_prune_days = v }
                    }
                }
            }
            FormSection { title: "Subscription monitoring", description: "How the gateway watches subscription accounts.",
                Field { label: "Expiry warning", id: "settings-expiry", error: error("expiry_warning_hours"),
                    help: "Mark a credential as expiring this long before it does, from 1 to 336 hours.",
                    NumberInput { id: "settings-expiry", value: draft.expiry_warning_hours.clone(), suffix: "hours",
                        invalid: error("expiry_warning_hours").is_some(), oninput: move |v| form.write().expiry_warning_hours = v }
                }
                Field { label: "Quota polling", id: "settings-poll", error: error("quota_poll_minutes"),
                    help: "How often each account's quota windows are read, from 1 to 240 minutes.",
                    NumberInput { id: "settings-poll", value: draft.quota_poll_minutes.clone(), suffix: "minutes",
                        invalid: error("quota_poll_minutes").is_some(), oninput: move |v| form.write().quota_poll_minutes = v }
                }
                Switch { label: "Alert when a credential refresh fails", checked: draft.alert_refresh_failure,
                    help: "Raise an alert so the account can be signed in again before it stops serving.",
                    onchange: move |on| form.write().alert_refresh_failure = on }
            }
        }
    }
}

async fn store(
    version: Option<i64>,
    data: GatewaySettingsConfigData,
) -> Result<GatewaySettingsData, ApiError> {
    match version {
        Some(version) => settings::update(ID, &RecordUpdateData { version, data }).await,
        None => {
            settings::create(&RecordStoreData {
                id: ID.into(),
                data,
            })
            .await
        }
    }
}
