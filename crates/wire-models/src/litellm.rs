use bochi_ai_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct LiteLlmDeploymentFields {
    pub model_name: Option<String>,
    pub model_info: Option<LiteLlmModelInfoFields>,
    pub litellm_params: LiteLlmProviderParamsData,
}
#[derive(Default, Deserialize, Serialize)]
pub struct LiteLlmModelInfoFields {
    pub id: Option<String>,
    pub input_cost_per_token: Option<f64>,
    pub output_cost_per_token: Option<f64>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LiteLlmProviderParamsData {
    pub model: Option<String>,
    pub target: Option<String>,
    pub api_base: Option<String>,
    pub api_key: Option<String>,
    pub max_tokens: Option<u32>,
    pub timeout: Option<u32>,
    pub input_cost_per_token: Option<f64>,
    pub output_cost_per_token: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct LiteLlmDeploymentStoreData(pub LiteLlmDeploymentFields);

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct LiteLlmDeploymentUpdateData(pub LiteLlmDeploymentFields);

#[derive(Serialize, Deserialize)]
pub struct LiteLlmDeploymentDeleteData {
    pub id: String,
}

#[derive(Serialize, Deserialize)]
pub struct LiteLlmDeploymentDeleteResultData {
    pub id: String,
    pub deleted: bool,
}
impl ResponsableData for LiteLlmDeploymentDeleteResultData {}

#[derive(Serialize, Deserialize)]
pub struct LiteLlmDeploymentData {
    pub model_name: String,
    pub model_info: LiteLlmDeploymentIdData,
    pub litellm_params: LiteLlmUpstreamModelData,
}
impl ResponsableData for LiteLlmDeploymentData {}

#[derive(Serialize, Deserialize)]
pub struct LiteLlmDeploymentIdData {
    pub id: String,
}
#[derive(Serialize, Deserialize)]
pub struct LiteLlmUpstreamModelData {
    pub model: String,
}
