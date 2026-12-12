use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
};
use bochi_ai_access::{Access, AccessError, managed_keys};
use bochi_ai_wire_keys::native::{
    ManagedVirtualKeyCredentialData, ManagedVirtualKeyCredentialUpdateData,
};

pub async fn update_credential(
    State(access): State<Access>,
    Path(id): Path<String>,
    body: Result<Json<ManagedVirtualKeyCredentialUpdateData>, JsonRejection>,
) -> Result<(StatusCode, Json<ManagedVirtualKeyCredentialData>), AccessError> {
    let Json(input) = body.map_err(|_| AccessError::Invalid("managed credential request"))?;
    let fields = input
        .data
        .map(|data| crate::native::fields(data.into()))
        .transpose()?;
    let (created, result) = managed_keys::update(
        &access,
        &id,
        input.version,
        input.secret,
        input.previous_secret,
        fields,
    )
    .await?;
    Ok((
        if created {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(result),
    ))
}
