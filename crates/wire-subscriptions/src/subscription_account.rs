use crate::{PoolMovesData, SubscriptionAccountConfigData};
use bochi_ai_wire_meta::{RecordData, RecordStoreData};

pub type SubscriptionAccountData = RecordData<SubscriptionAccountConfigData>;
pub type SubscriptionAccountStoreData = RecordStoreData<SubscriptionAccountConfigData>;

/// An edited account, with the pools its plan change left and joined.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SubscriptionAccountSavedData {
    #[serde(flatten)]
    pub account: SubscriptionAccountData,
    #[serde(default, skip_serializing_if = "PoolMovesData::is_empty")]
    pub pool_moves: PoolMovesData,
}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionAccountSavedData {}
