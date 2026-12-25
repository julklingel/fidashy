use serde::Serialize;

use crate::core::charts::Grain;

/// A chart that is ready to draw. Its size is limited no matter how many rows the table has.
///
/// A card has a single point. A table has a point for each row at its end, named after the aggregate,
/// and a series for each column that is summarized. The other rows come from `browse`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartData {
    pub axis: AxisKind,
    /// The categories, or a single one if the chart has none.
    pub series: Vec<Label>,
    pub points: Vec<Point>,
    /// Values of the x axis that did not fit.
    pub hidden_values: u64,
    /// Slices and rings that cannot be shown, because they are below zero.
    pub negative_values: u64,
    /// Rows without a usable date or number for the x axis.
    pub skipped_rows: u64,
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

#[derive(Debug, Clone, PartialEq, Serialize)]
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
}
