mod select;

pub use select::{Candidate, Choice, choose, is_eligible_member};

#[cfg(test)]
mod tests;
