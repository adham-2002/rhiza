use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct SearchMatch {
    pub checkout_id: String,
    pub checkout_label: String,
    pub path: String,
    pub line_number: u32,
    pub line_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct SearchResults {
    pub query: String,
    pub matches: Vec<SearchMatch>,
    pub truncated: bool,
    pub searched_checkouts: u32,
    pub unavailable_checkouts: Vec<String>,
}
