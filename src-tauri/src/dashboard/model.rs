use serde::{Deserialize, Serialize};

use crate::core::charts::ChartSpec;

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
