mod detect;
mod estimate;

pub(crate) use detect::is_external;
pub(crate) use estimate::{INLINE_IMAGE_TOKENS, estimated_input_tokens, tool_allowance};

#[cfg(test)]
mod tests;
