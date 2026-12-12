mod bochi;
pub use bochi::BOCHI;
mod management;
mod native;
mod openai;
mod operations;

pub use management::MANAGEMENT;
pub use native::NATIVE;
pub use openai::OPENAI;
pub use operations::{is_inference, operation, route_template};
