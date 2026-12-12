use crate::ProviderConfigData;
use bochi_ai_wire_meta::{RecordData, RecordStoreData};

pub type ProviderData = RecordData<ProviderConfigData>;
pub type ProviderStoreData = RecordStoreData<ProviderConfigData>;
