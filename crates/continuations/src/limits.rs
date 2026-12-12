pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_ITEMS: usize = 512;
pub(crate) const KIND: &str = "response_history";
pub fn is_local_id(id: &str) -> bool {
    id.starts_with("resp_bochi_")
}
