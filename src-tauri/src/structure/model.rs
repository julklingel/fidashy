use serde::{Deserialize, Serialize};

use crate::core::columns::ColumnType;
use crate::core::convert::Format;

/// Some of the tables, shown with the links between them.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Structure {
    pub id: String,
    pub name: String,
    pub tables: Vec<StructureTable>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructureTable {
    pub table: String,
    /// Missing until the user has moved something in the structure.
    pub position: Option<Position>,
}

/// Distance from the top left corner of the structure, in pixels.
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeChange {
    pub table: String,
    pub column: String,
    /// Missing if a linked column should follow its source columns.
    #[serde(rename = "type")]
    pub kind: Option<ColumnType>,
    #[serde(default)]
    pub format: Format,
}

/// What a change of type would do to the values.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeCheck {
    /// Values that are not empty.
    pub values: u64,
    /// One entry for each way the values could be read, the best one first.
    pub outcomes: Vec<Outcome>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub format: Format,
    /// Values that do not fit the type and become empty.
    pub lost: u64,
    pub lost_example: Option<String>,
    /// Values that are kept, but not exactly, such as rounded numbers.
    pub changed: u64,
    pub changed_example: Option<String>,
    /// Dates with a two-digit year, which are read as 1969 to 2068.
    pub short_years: u64,
}
