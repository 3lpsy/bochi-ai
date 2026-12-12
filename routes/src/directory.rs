use axum::{
    Router,
    routing::{get, post},
};
use bochi_ai_access::Access;
use bochi_ai_handlers_directory::{lifecycle, lists, lookup, native};
use bochi_ai_wire_directory::{
    BudgetDeleteData, BudgetStoreData, BudgetUpdateData, TeamDeleteData, TeamMemberDeleteData,
    TeamMemberStoreData, TeamMemberUpdateData, TeamStoreData, TeamUpdateData, UserDeleteData,
    UserStoreData, UserUpdateData,
};

fn collection<T: native::EditableDirectory>() -> axum::routing::MethodRouter<Access> {
    get(native::list::<T>).post(native::create::<T>)
}
fn item<T: native::EditableDirectory>() -> axum::routing::MethodRouter<Access> {
    get(native::get::<T>)
        .put(native::update::<T>)
        .delete(native::remove::<T>)
}
pub fn routes(access: Access) -> Router {
    use bochi_ai_wire_directory::native::{BudgetData, TeamData, UserData};
    Router::new()
        .route(
            "/api/admin/teams",
            get(native::teams).post(native::create::<TeamData>),
        )
        .route(
            "/api/admin/teams/{id}",
            get(native::team)
                .put(native::update::<TeamData>)
                .delete(native::remove::<TeamData>),
        )
        .route(
            "/api/admin/teams/{id}/members/{user_id}",
            post(native::add_member)
                .put(native::update_member)
                .delete(native::remove_member),
        )
        .route("/api/admin/users", collection::<UserData>())
        .route("/api/admin/users/{id}", item::<UserData>())
        .route(
            "/api/admin/budgets",
            get(native::budgets).post(native::create::<BudgetData>),
        )
        .route(
            "/api/admin/budgets/{id}",
            get(native::budget)
                .put(native::update::<BudgetData>)
                .delete(native::remove::<BudgetData>),
        )
        .route("/key/list", get(lists::keys))
        .route("/team/list", get(lists::teams))
        .route("/team/info", get(lookup::team_info))
        .route("/team/new", post(lifecycle::upsert::<TeamStoreData>))
        .route("/team/update", post(lifecycle::upsert::<TeamUpdateData>))
        .route("/team/delete", post(lifecycle::remove::<TeamDeleteData>))
        .route(
            "/team/member_add",
            post(lifecycle::member::<TeamMemberStoreData>),
        )
        .route(
            "/team/member_update",
            post(lifecycle::member::<TeamMemberUpdateData>),
        )
        .route(
            "/team/member_delete",
            post(lifecycle::member::<TeamMemberDeleteData>),
        )
        .route("/user/list", get(lists::users))
        .route("/user/info", get(lookup::user_info))
        .route("/user/new", post(lifecycle::upsert::<UserStoreData>))
        .route("/user/update", post(lifecycle::upsert::<UserUpdateData>))
        .route("/user/delete", post(lifecycle::remove::<UserDeleteData>))
        .route("/budget/list", get(lists::budgets))
        .route("/budget/info", post(lookup::budget_info))
        .route("/budget/new", post(lifecycle::upsert::<BudgetStoreData>))
        .route(
            "/budget/update",
            post(lifecycle::upsert::<BudgetUpdateData>),
        )
        .route(
            "/budget/delete",
            post(lifecycle::remove::<BudgetDeleteData>),
        )
        .with_state(access)
}
