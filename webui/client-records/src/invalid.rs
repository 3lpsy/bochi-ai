use bochi_ai_webui_client::{ApiError, FieldErrors};
use validator::{Validate, ValidationErrors, ValidationErrorsKind};

/// Validates a request before sending and keeps each failure on the field it names.
pub(crate) fn ensure_valid(input: &impl Validate) -> Result<(), ApiError> {
    input.validate().map_err(|errors| {
        let mut fields = FieldErrors::default();
        collect(&errors, "", &mut fields);
        ApiError::Fields(fields)
    })
}

fn collect(errors: &ValidationErrors, prefix: &str, fields: &mut FieldErrors) {
    for (field, kind) in errors.errors() {
        let key = if prefix.is_empty() {
            field.to_string()
        } else {
            format!("{prefix}.{field}")
        };
        match kind {
            ValidationErrorsKind::Field(list) => {
                if let Some(error) = list.first() {
                    let text = error
                        .message
                        .as_deref()
                        .map(str::to_owned)
                        .unwrap_or_else(|| message(&error.code));
                    fields.insert(key, text);
                }
            }
            // The record envelope's `data` is not a field the operator sees.
            ValidationErrorsKind::Struct(inner) if key == "data" => collect(inner, "", fields),
            ValidationErrorsKind::Struct(inner) => collect(inner, &key, fields),
            ValidationErrorsKind::List(items) => {
                for inner in items.values() {
                    collect(inner, &key, fields);
                }
            }
        }
    }
}

fn message(code: &str) -> String {
    match code {
        "length" => "Enter a value of the allowed length.",
        "range" => "Enter a value in the allowed range.",
        "url" => "Enter a full https:// address.",
        "identifier" => "Use letters, digits, dot, dash or underscore.",
        "label" => "Enter a name of up to 128 characters.",
        "required" => "This field is required.",
        _ => "Check this value.",
    }
    .into()
}
