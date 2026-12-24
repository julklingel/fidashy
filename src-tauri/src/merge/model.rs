use serde::{Deserialize, Serialize};

use crate::core::matching::{JoinCheck, KeyCandidate};

/// How to combine datasets. Chosen by the user, usually starting from a [`Suggestion`].
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "strategy", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MergePlan {
    /// Puts the rows of all datasets below each other.
    Stack {
        dataset_ids: Vec<String>,
        columns: StackColumns,
        /// Adds a column that names the file each row came from.
        add_source: bool,
        drop_duplicates: bool,
    },
    /// Adds the columns of other datasets to the rows of the first.
    Join { base_id: String, joins: Vec<JoinStep>, rows: JoinRows },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StackColumns {
    All,
    Shared,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinStep {
    pub dataset_id: String,
    pub base_key: String,
    pub key: String,
}

/// Which rows a join keeps.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinRows {
    /// All rows of the base.
    Base,
    /// Only rows with a match in every dataset.
    Matched,
    /// All rows of all datasets.
    All,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Strategy {
    Stack,
    Join,
    Separate,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub strategy: Strategy,
    /// Columns that every dataset has, named as in the first one.
    pub shared_columns: Vec<String>,
    /// The dataset that works best as the base of a join.
    pub base_id: String,
    /// Possible keys between the base and each other dataset, best first.
    pub links: Vec<Link>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub dataset_id: String,
    pub keys: Vec<KeyCandidate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepCheck {
    pub dataset_id: String,
    #[serde(flatten)]
    pub check: JoinCheck,
}
