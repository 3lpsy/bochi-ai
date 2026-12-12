use crate::VirtualKeyData;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct VirtualKeyListData<T = VirtualKeyData> {
    pub keys: Vec<T>,
    pub total_count: u64,
    pub total_pages: u64,
    pub current_page: usize,
}
impl bochi_ai_wire_meta::ResponsableData for VirtualKeyListData {}
impl bochi_ai_wire_meta::ResponsableData for VirtualKeyListData<String> {}
