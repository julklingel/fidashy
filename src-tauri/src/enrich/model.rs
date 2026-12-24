use serde::{Deserialize, Serialize};

use crate::core::columns::ColumnType;
use crate::core::matching::KeyCandidate;

/// How well a dataset fits an existing table.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableMatch {
    pub table: String,
    pub shared_columns: Vec<SharedColumn>,
    /// Dataset columns the table does not have.
    pub new_columns: Vec<String>,
    pub keys: Vec<KeyCandidate>,
    pub suggestion: Suggestion,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedColumn {
    pub table_column: String,
    pub dataset_column: String,
    pub table_type: ColumnType,
    /// The type the column needs to hold both. Differs from `table_type` when it has to change.
    pub combined_type: ColumnType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Suggestion {
    None,
    Append,
    Enrich,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichPlan {
    pub dataset_id: String,
    pub table: String,
    pub table_key: String,
    pub dataset_key: String,
    /// Dataset columns to add to the table.
    pub new_columns: Vec<String>,
    pub shared_values: SharedValues,
    /// Also adds dataset rows that match nothing in the table.
    pub add_unmatched: bool,
}

/// What happens to columns that both sides have, in rows that match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SharedValues {
    Keep,
    FillEmpty,
    Overwrite,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub table: String,
    pub row_count: u64,
    pub rows_added: u64,
    pub columns_added: u64,
}
