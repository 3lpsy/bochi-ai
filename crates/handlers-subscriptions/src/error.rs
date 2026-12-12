use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bochi_ai_subscriptions::SubscriptionError;
use bochi_ai_wire_meta::ErrorResponse;

pub struct Error(SubscriptionError);
impl From<SubscriptionError> for Error {
    fn from(error: SubscriptionError) -> Self {
        Self(error)
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            SubscriptionError::Invalid(_)
            | SubscriptionError::MemberMismatch(_)
            | SubscriptionError::ImportNeedsAccount => StatusCode::BAD_REQUEST,
            SubscriptionError::Missing => StatusCode::NOT_FOUND,
            SubscriptionError::Conflict => StatusCode::CONFLICT,
            SubscriptionError::Unavailable | SubscriptionError::Exhausted(_) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            SubscriptionError::Unauthorized => StatusCode::UNPROCESSABLE_ENTITY,
            SubscriptionError::Upstream => StatusCode::BAD_GATEWAY,
            SubscriptionError::Storage => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let mut body = ErrorResponse::new(self.0.to_string());
        // A coded refusal is one the console answers with a second request, not a message.
        if matches!(self.0, SubscriptionError::ImportNeedsAccount) {
            body = body.code(bochi_ai_wire_subscriptions::IMPORT_NEEDS_ACCOUNT);
        }
        (status, Json(body)).into_response()
    }
}
