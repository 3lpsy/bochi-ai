mod error;
mod pagination;
mod record;
mod request;
mod response;
mod validation;

pub use error::{ErrorDetail, ErrorResponse};
pub use pagination::{NumberedPageParams, RecordListParams};
pub use record::{
    RecordData, RecordDeleteParams, RecordFields, RecordStoreData, RecordUpdateData,
    is_reserved_id, is_valid_id,
};
pub use validation::{is_catalog_id, validate_catalog_id, validate_label};

pub use request::{RequestData, RequestableData, RequestableParams, deserialize_present};
pub use response::ResponsableData;

mod credential;
pub use credential::{CredentialGenerationParams, CredentialStateData, validate_generation};
