use bochi_ai_wire_meta::{RecordData, ResponsableData};
use serde::{Deserialize, Serialize};

/// One page of teams, users or budgets. The filters apply before paging.
#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DirectoryPageParams {
    pub page: usize,
    pub page_size: usize,
    pub search: String,
    /// `true` keeps records in service; `false` only archived teams and budgets or disabled users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    /// Users whose team is this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    /// Teams capped by this budget policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_id: Option<String>,
}
impl Default for DirectoryPageParams {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 50,
            search: String::new(),
            active: None,
            team_id: None,
            budget_id: None,
        }
    }
}
impl DirectoryPageParams {
    pub fn is_valid(&self) -> bool {
        (1..=1_000_000).contains(&self.page)
            && (1..=100).contains(&self.page_size)
            && self.search.len() <= 128
            && !self.search.chars().any(char::is_control)
            && [&self.team_id, &self.budget_id]
                .into_iter()
                .flatten()
                .all(|id| !id.is_empty() && id.len() <= 128)
    }
}
#[derive(Serialize, Deserialize)]
pub struct DirectoryPageData<T> {
    pub items: Vec<RecordData<T>>,
    pub page: usize,
    pub page_size: usize,
    pub total: u64,
}
impl<T: ResponsableData> ResponsableData for DirectoryPageData<T> {}

#[cfg(test)]
mod tests {
    use super::DirectoryPageParams;

    #[test]
    fn filters_take_bounded_ids() {
        let mut params = DirectoryPageParams {
            team_id: Some("research".into()),
            ..Default::default()
        };
        assert!(params.is_valid());
        params.budget_id = Some("b".repeat(129));
        assert!(!params.is_valid());
    }
}
