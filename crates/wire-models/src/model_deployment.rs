use crate::ModelDeploymentConfigData;
use bochi_ai_wire_meta::{RecordData, RecordStoreData};

pub type ModelDeploymentData = RecordData<ModelDeploymentConfigData>;
pub type ModelDeploymentStoreData = RecordStoreData<ModelDeploymentConfigData>;
