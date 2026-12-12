pub(crate) fn id_field(resource: crate::Directory) -> &'static str {
    match resource {
        crate::Directory::Teams => "team_id",
        crate::Directory::Users => "user_id",
        crate::Directory::Budgets => "budget_id",
        crate::Directory::Keys => "id",
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Create,
    Update,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Add,
    Update,
    Delete,
}
