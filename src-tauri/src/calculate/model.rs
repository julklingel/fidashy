use serde::{Deserialize, Serialize};

use crate::core::columns::ColumnType;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculatedColumn {
    pub table: String,
    /// The column to change. Missing for a new one.
    pub column: Option<String>,
    /// The name that the column gets.
    pub name: String,
    pub formula: String,
}

/// What a formula gives for the first rows.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormulaCheck {
    #[serde(rename = "type")]
    pub kind: ColumnType,
    /// The columns that the formula reads.
    pub columns: Vec<String>,
    /// The values of these columns as text, and the result as the last one.
    pub rows: Vec<Vec<Option<String>>>,
}
