use bochi_ai_webui_client::{ApiError, delete_with_params, get, segment, write_json};
use bochi_ai_wire_directory::native::{MembershipChangeData, MembershipVersions, TeamData};
use bochi_ai_wire_meta::RecordData;

fn member_path(team_id: &str, user_id: &str) -> String {
    format!(
        "/api/admin/teams/{}/members/{}",
        segment(team_id),
        segment(user_id)
    )
}

pub async fn team(id: &str) -> Result<RecordData<TeamData>, ApiError> {
    get(&format!("/api/admin/teams/{}", segment(id))).await
}

pub async fn add(
    team_id: &str,
    user_id: &str,
    change: &MembershipChangeData,
) -> Result<RecordData<TeamData>, ApiError> {
    write_json("POST", &member_path(team_id, user_id), change).await
}

pub async fn update(
    team_id: &str,
    user_id: &str,
    change: &MembershipChangeData,
) -> Result<RecordData<TeamData>, ApiError> {
    write_json("PUT", &member_path(team_id, user_id), change).await
}

pub async fn remove(
    team_id: &str,
    user_id: &str,
    versions: &MembershipVersions,
) -> Result<(), ApiError> {
    delete_with_params(&member_path(team_id, user_id), versions).await
}
