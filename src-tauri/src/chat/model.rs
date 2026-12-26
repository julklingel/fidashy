use serde::{Deserialize, Serialize};

use crate::core::charts::{Aggregate, Grain};
use crate::core::filters::Filter;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRequest {
    pub table: String,
    pub text: String,
    /// The dates that a period is about. The first column with dates if missing.
    pub date_column: Option<String>,
    /// What came before, oldest first, so that “and in 2024?” makes sense.
    pub earlier: Vec<Turn>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Turn {
    pub text: String,
    /// As in `Reply`.
    pub action: String,
}

/// What is being done for an answer, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Finding out what the columns hold.
    ReadTable,
    /// Loading the model, and letting it read about the table.
    PrepareModel,
    /// The model picks an action.
    Understand,
    /// DuckDB works out the result.
    Query,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Reply {
    /// What the model picked. Only of use for the next question.
    pub action: String,
    pub outcome: Outcome,
}

/// Changes are left to the interface, which can undo them and asks before large ones.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Outcome {
    Values(Values),
    Rows(Rows),
    #[serde(rename_all = "camelCase")]
    SetPeriod {
        period: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    SetFilters {
        filters: Vec<Filter>,
    },
    Categorize,
    /// Written by the model, without looking at the data.
    Text {
        text: String,
    },
    /// Nothing in the column is like the value in the question.
    Unknown {
        column: String,
        value: String,
        suggestions: Vec<String>,
    },
}

/// A number, or one for each group.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Values {
    pub aggregate: Aggregate,
    /// Missing if rows are counted.
    pub column: Option<String>,
    /// Which amounts count, if the column has some below zero.
    pub money: Money,
    /// Column of the groups. Missing for a single number.
    pub per: Option<String>,
    /// If the groups are periods. They are in order of time then.
    pub grain: Option<Grain>,
    pub lowest_first: bool,
    pub groups: Vec<Group>,
    /// Groups that did not fit.
    pub hidden: u64,
    pub source: Source,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Group {
    /// Missing for empty cells, and for a single number.
    pub label: Option<String>,
    /// Missing if there are no numbers to combine.
    pub value: Option<f64>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rows {
    /// The column that the rows are sorted by.
    pub column: String,
    pub sort: Sort,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub source: Source,
}

/// Where a result comes from.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// All rows that count fit these.
    pub filters: Vec<Filter>,
    pub sql: String,
    pub milliseconds: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Money {
    Paid,
    Received,
    #[default]
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    Highest,
    Lowest,
    Newest,
    Oldest,
}
