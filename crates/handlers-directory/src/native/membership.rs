use super::rows::decode;
use crate::{Membership, lifecycle::change};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use bochi_ai_access::AccessError;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{
    TeamMemberRole,
    native::{MembershipChangeData, MembershipRole, MembershipVersions, TeamData},
};
use bochi_ai_wire_meta::RecordData;

async fn write(
    store: RecordStore,
    ids: (String, String),
    operation: Membership,
    role: Option<MembershipRole>,
    versions: MembershipVersions,
) -> Result<RecordData<TeamData>, AccessError> {
    if versions.team_version < 1 || versions.user_version < 1 {
        return Err(AccessError::Invalid("version"));
    }
    let role = role.map(|role| match role {
        MembershipRole::Member => TeamMemberRole::Member,
        MembershipRole::TeamAdmin => TeamMemberRole::TeamAdmin,
    });
    decode(change(&store, &ids.0, &ids.1, operation, role, Some(versions)).await?)
}
pub async fn add_member(
    State(store): State<RecordStore>,
    Path(ids): Path<(String, String)>,
    Json(body): Json<MembershipChangeData>,
) -> Result<Json<RecordData<TeamData>>, AccessError> {
    Ok(Json(
        write(store, ids, Membership::Add, Some(body.role), body.versions).await?,
    ))
}
pub async fn update_member(
    State(store): State<RecordStore>,
    Path(ids): Path<(String, String)>,
    Json(body): Json<MembershipChangeData>,
) -> Result<Json<RecordData<TeamData>>, AccessError> {
    Ok(Json(
        write(
            store,
            ids,
            Membership::Update,
            Some(body.role),
            body.versions,
        )
        .await?,
    ))
}
pub async fn remove_member(
    State(store): State<RecordStore>,
    Path(ids): Path<(String, String)>,
    Query(versions): Query<MembershipVersions>,
) -> Result<StatusCode, AccessError> {
    write(store, ids, Membership::Delete, None, versions).await?;
    Ok(StatusCode::NO_CONTENT)
}
