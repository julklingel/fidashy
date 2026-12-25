use serde::{Deserialize, Serialize};

use crate::core::categories::Setup;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryList {
    /// The interface chooses the ids of new lists and categories.
    pub id: String,
    pub name: String,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    /// Says what belongs there. Subcategories have none.
    #[serde(default)]
    pub description: String,
    /// They have no subcategories of their own.
    #[serde(default)]
    pub subcategories: Vec<Category>,
}

/// All lists, and the tables that use them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Categories {
    pub lists: Vec<CategoryList>,
    pub tables: Vec<Setup>,
}

/// Which list a table uses, and which of its columns say what a row is about.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Categorization {
    pub table: String,
    pub list_id: String,
    pub identifying: Vec<String>,
    pub context: Vec<String>,
}

/// How far a run of the AI model is. All numbers are rows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProgress {
    pub done: u64,
    pub total: u64,
    /// Rows with a category that the model is certain about.
    pub categorized: u64,
    /// Rows with a category that the user should check. The rest of `done` fits into none.
    pub unsure: u64,
    /// Whether the user ended the run early.
    pub stopped: bool,
}

/// A stored row, as `browse` locates it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowPlace {
    pub table: String,
    pub row: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOutcome {
    pub categorized: u64,
    /// Rows that still have no category.
    pub open: u64,
}

/// Rows that may need the category that a row was just given.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarRows {
    /// Identifies the kind of the row. Missing if nothing says what the row is about.
    pub pattern: Option<String>,
    /// The columns that the values of the rows are from.
    pub columns: Vec<String>,
    /// The kinds of rows with another category that the user did not choose, the row's own first.
    pub groups: Vec<SimilarGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarGroup {
    pub pattern: String,
    /// How many rows there are.
    pub row_count: u64,
    /// The first of them.
    pub rows: Vec<SimilarRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarRow {
    pub row: u64,
    pub values: Vec<Option<String>>,
    /// The category that the row has now.
    pub current: Option<String>,
}
