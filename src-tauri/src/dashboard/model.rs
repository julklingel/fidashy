use serde::{Deserialize, Serialize};

use crate::core::charts::ChartSpec;
use crate::core::filters::Filter;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub id: String,
    pub name: String,
}

/// A chart on a dashboard.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    pub id: String,
    #[serde(flatten)]
    pub content: ChartContent,
    pub place: Place,
}

/// Filters for all charts of a dashboard that show the table. They add to those of the charts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableFilters {
    pub table: String,
    pub filters: Vec<Filter>,
}

/// Limits all charts of a dashboard to the same dates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DateSlice {
    /// All dates if missing.
    pub period: Option<String>,
    /// Which dates count, for tables where it is not the first column with dates.
    pub columns: Vec<DateColumn>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DateColumn {
    pub table: String,
    /// Empty if the slice does not apply to the table.
    pub column: String,
}

/// The part of a chart that the user edits in the form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartContent {
    /// Empty if the title follows from what the chart shows.
    pub title: String,
    pub spec: ChartSpec,
}

/// Where a card is on the grid of its dashboard, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartPlace {
    pub id: String,
    pub place: Place,
}
