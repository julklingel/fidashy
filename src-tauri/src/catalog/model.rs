use serde::{Deserialize, Serialize};

use crate::core::columns::ColumnType;
use crate::core::layout::ColumnPlace;
use crate::core::linked::LinkedTable;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub name: String,
    pub row_count: u64,
    pub columns: Vec<Column>,
    /// The order in which the table view shows the columns. Missing ones come last.
    pub layout: Vec<ColumnPlace>,
    /// Where the columns come from, if this is a linked table.
    pub linked: Option<LinkedTable>,
    /// Missing until the user has arranged the structure view.
    pub position: Option<Position>,
}

/// Distance from the top left corner of the structure view, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Deserialize)]
pub struct TablePosition {
    pub table: String,
    #[serde(flatten)]
    pub position: Position,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    /// How the values are worked out. Only calculated columns have one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
}

/// A staged dataset on its way to becoming a table.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTable {
    pub dataset_id: String,
    pub name: String,
    /// Leaves out rows that repeat an earlier one.
    pub only_new: bool,
    /// Columns that decide whether two rows are the same. All of them if missing.
    pub compare: Option<Vec<String>>,
}

#[cfg(test)]
impl NewTable {
    /// Keeps every row.
    pub fn all(dataset_id: &str, name: &str) -> Self {
        Self { dataset_id: dataset_id.into(), name: name.into(), only_new: false, compare: None }
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRows {
    pub rows_added: u64,
    pub rows_skipped: u64,
}
