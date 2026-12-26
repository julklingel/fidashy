use serde::Serialize;

use crate::core::charts::Grain;

/// A chart that is ready to draw. Its size is limited no matter how many rows the table has.
///
/// A card has a single point, and a matrix a point for each row and a series for each column. A table has a point for each row at its end, named after the aggregate,
/// and a series for each column that is summarized. The other rows come from `browse`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartData {
    pub axis: AxisKind,
    /// The categories, or a single one if the chart has none.
    pub series: Vec<Label>,
    pub points: Vec<Point>,
    /// What the series of a matrix are. Always names for other charts.
    pub series_axis: AxisKind,
    /// What the rows below the rows of a matrix are.
    pub detail_axis: AxisKind,
    /// Rows below others that did not fit.
    pub hidden_details: u64,
    /// Where each series ends, if it covers a range or a period.
    pub series_ends: Vec<Option<String>>,
    /// Only for a matrix that has them.
    pub totals: Option<Totals>,
    /// Values of the x axis that did not fit.
    pub hidden_values: u64,
    /// Rows without a usable date or number for the x axis.
    pub skipped_rows: u64,
}

/// They cover all rows, also those of x values that did not fit.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    /// One per point.
    pub points: Vec<Option<f64>>,
    /// One per row below each point.
    pub details: Vec<Vec<Option<f64>>>,
    /// One per series.
    pub series: Vec<Option<f64>>,
    pub all: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum AxisKind {
    /// Every value stands for itself, like the name of a shop.
    Names,
    /// Every number stands for itself.
    Numbers,
    /// A point covers the numbers from its x value up to the next point.
    Ranges { step: f64 },
    /// A point covers the time from its x value up to the next point.
    Time { grain: Grain },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Label {
    /// Missing if the cells are empty.
    Value { value: Option<String> },
    /// Everything beyond the largest ones.
    Other,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub x: Label,
    /// Where the next point starts, if this one covers a range or a period.
    pub end: Option<String>,
    /// One per series.
    pub values: Vec<Option<f64>>,
    /// The rows below a row of a matrix.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<Point>,
}
