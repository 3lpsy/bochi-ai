use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;
use validator::{Validate, ValidationError, ValidationErrors};

#[derive(Clone, Debug, Default, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct RecordListParams {
    #[validate(range(min = 1, max = 1000))]
    pub limit: Option<u64>,
    #[serde(default)]
    pub offset: u64,
    #[validate(custom(function = "crate::validate_label"))]
    pub search: Option<String>,
}

impl RecordListParams {
    pub fn bounds(
        mut self,
        default_limit: u64,
    ) -> Result<(u64, u64, Option<String>), ValidationErrors> {
        let limit = *self.limit.get_or_insert(default_limit);
        self.validate()?;
        Ok((limit, self.offset, self.search))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NumberedPageParams {
    pub page: Option<String>,
    pub page_size: Option<String>,
}

impl NumberedPageParams {
    pub fn bounds(&self) -> Result<(usize, usize), ValidationErrors> {
        let page = bounded_number("page", self.page.as_deref(), 1, 1..=1_000_000)?;
        let size = bounded_number("page_size", self.page_size.as_deref(), 100, 1..=1000)?;
        Ok((page, size))
    }
}

// Flattened URL filters supply strings. Preserve the one-based LiteLLM contract.
fn bounded_number(
    field: &'static str,
    raw: Option<&str>,
    default: usize,
    range: RangeInclusive<usize>,
) -> Result<usize, ValidationErrors> {
    let Some(raw) = raw else {
        return Ok(default);
    };
    if let Ok(value) = raw.parse::<usize>()
        && range.contains(&value)
    {
        return Ok(value);
    }
    let mut errors = ValidationErrors::new();
    errors.add(field, ValidationError::new("range"));
    Err(errors)
}
