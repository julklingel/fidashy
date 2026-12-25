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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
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

/// Categories for a table, which may already have some.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Categorization {
    pub table: String,
    pub list: CategoryList,
    pub identifying: Vec<String>,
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
    /// The kinds of rows with another category that the user did not choose, the row's own first.
    pub groups: Vec<SimilarGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarGroup {
    pub pattern: String,
    /// The text of one of the rows.
    pub example: String,
    pub rows: u64,
    /// The categories that the rows have now, if any.
    pub current: Option<String>,
}
