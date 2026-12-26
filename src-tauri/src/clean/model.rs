use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesPlan {
    pub table: String,
    /// Columns that decide whether two rows are the same. If missing, all of them except
    /// calculated ones and the ones with the categories from Fidashy.
    pub compare: Option<Vec<String>>,
    /// Only matters for chosen columns, because the others may differ.
    pub keep: Keep,
}

/// Which of the rows that are the same stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Keep {
    First,
    Last,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateRows {
    pub rows: u64,
    /// How many of them are deleted.
    pub removed: u64,
    /// The first few sets of rows that are the same.
    pub examples: Vec<DuplicateSet>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateSet {
    pub removed: u64,
    /// The values of all columns as text. The row that stays comes first, then a few of the others.
    pub rows: Vec<Vec<Option<String>>>,
}
