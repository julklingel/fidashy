//! Finds rows that say the same thing, by all of their columns or by chosen ones.

use polars::prelude::*;
use serde::Serialize;

use super::error::{AppError, AppResult};
use super::frame::{self, column};
use super::staging::Dataset;

/// Set for rows without any value to compare, which makes each of them different.
const UNIDENTIFIED: &str = "__fidashy_unidentified";

/// What leaving out duplicates would do. The last three add up to `rows`.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateCheck {
    pub rows: u64,
    pub new_rows: u64,
    pub already_in_table: u64,
    pub repeated_in_dataset: u64,
}

/// The columns that decide whether two rows are the same. Empty values count as equal.
pub struct RowIdentity {
    columns: Vec<String>,
    chosen: bool,
}

impl RowIdentity {
    pub fn all(columns: impl IntoIterator<Item = String>) -> Self {
        Self { columns: columns.into_iter().collect(), chosen: false }
    }

    /// Compares only some columns. A row that is empty in all of them could be anything, so it
    /// never counts as a duplicate. Dropping it might lose data.
    pub fn chosen(columns: impl IntoIterator<Item = String>) -> Self {
        Self { columns: columns.into_iter().collect(), chosen: true }
    }

    /// All columns of a dataset, or the named ones.
    pub fn of(dataset: &Dataset, chosen: Option<&[String]>) -> AppResult<Self> {
        let Some(names) = chosen else {
            return Ok(Self::all(dataset.columns.iter().map(|c| c.name.clone())));
        };
        if names.is_empty() {
            return Err(AppError::invalid("Choose at least one column to compare."));
        }
        for name in names {
            dataset.column(name)?;
        }
        Ok(Self::chosen(names.iter().cloned()))
    }

    /// Prepares a frame for the other methods.
    pub fn mark(&self, data: LazyFrame) -> LazyFrame {
        const INDEX: &str = "__fidashy_index";
        if !self.chosen {
            return data.with_columns([identified()]);
        }
        let empty = self
            .columns
            .iter()
            .map(|name| column(name).is_null())
            .reduce(Expr::and)
            .unwrap_or_else(|| lit(false));
        data.with_row_index(INDEX, None).with_columns([when(empty)
            .then(column(INDEX).cast(DataType::UInt64))
            .otherwise(identified())
            .alias(UNIDENTIFIED)])
    }

    /// Keeps the first of the rows that are the same.
    pub fn distinct(&self, marked: LazyFrame) -> LazyFrame {
        marked.unique_stable_generic(Some(key(&self.columns)), UniqueKeepStrategy::First)
    }

    /// Counts all rows, and how many `distinct` would keep.
    pub fn count(&self, marked: LazyFrame) -> AppResult<(u64, u64)> {
        const ROWS: &str = "__fidashy_rows";
        let counts = marked
            .group_by(key(&self.columns))
            .agg([len().alias(ROWS)])
            .select([len().alias("distinct"), column(ROWS).sum().alias("all")]);
        let counts = frame::collect(counts)?;
        Ok((frame::number(&counts, "all")?, frame::number(&counts, "distinct")?))
    }
}

/// The marker of a row that can be compared.
pub fn identified() -> Expr {
    lit(NULL).cast(DataType::UInt64).alias(UNIDENTIFIED)
}

/// What to group or join marked frames by.
pub fn key<'a>(columns: impl IntoIterator<Item = &'a String>) -> Vec<Expr> {
    columns.into_iter().map(|name| column(name)).chain([column(UNIDENTIFIED)]).collect()
}
