use serde::Serialize;

use crate::core::staging::Dataset;

/// How the file was read, together with the resulting dataset.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    #[serde(flatten)]
    pub dataset: Dataset,
    pub path: String,
    pub size_bytes: u64,
    pub delimiter: char,
    pub has_header: bool,
    pub encoding: &'static str,
}
