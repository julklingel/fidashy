//! Finds columns that link two sets of data, and predicts what joining them would do.

use polars::prelude::*;
use serde::Serialize;

use super::columns::{ColumnType, normalize, related};
use super::error::AppResult;
use super::frame::{self, column};

/// Values taken from one side to estimate how many of them exist on the other.
const SAMPLE: IdxSize = 20_000;
const MAX_PAIRS: usize = 40;
const MIN_OVERLAP: f64 = 0.05;

#[derive(Clone)]
pub struct Side {
    pub frame: LazyFrame,
    pub columns: Vec<(String, ColumnType)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyCandidate {
    pub left: String,
    pub right: String,
    /// Share of sampled values that exist on both sides, from 0 to 1.
    pub overlap: f64,
    /// Whether the values identify a row on at least one side.
    pub unique: bool,
    #[serde(skip)]
    score: f64,
}

/// What joining two sides on a key would do to the rows on the left.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinCheck {
    pub left_rows: u64,
    pub matched_left_rows: u64,
    pub right_rows: u64,
    pub unmatched_right_rows: u64,
    /// Key values that occur more than once on the right.
    pub repeated_right_keys: u64,
    /// Rows after keeping every left row and adding all its matches.
    pub joined_rows: u64,
}

fn is_key_type(kind: ColumnType) -> bool {
    matches!(kind, ColumnType::Text | ColumnType::Integer | ColumnType::Date)
}

/// Whether it makes sense to compare the values of two columns at all. Numbers overlap by accident
/// all the time, so they also need a matching name. Text rarely does.
pub fn comparable(left: &(String, ColumnType), right: &(String, ColumnType)) -> bool {
    is_key_type(left.1)
        && is_key_type(right.1)
        && (related(&left.0, &right.0)
            || (left.1 == ColumnType::Text && right.1 == ColumnType::Text))
}

/// Ranks pairs of columns that could link the two sides, best first.
pub fn find_keys(left: &Side, right: &Side) -> AppResult<Vec<KeyCandidate>> {
    let left_unique = uniqueness(left)?;
    let right_unique = uniqueness(right)?;

    let mut pairs = Vec::new();
    for (l, left_column) in left.columns.iter().enumerate() {
        for (r, right_column) in right.columns.iter().enumerate() {
            if !comparable(left_column, right_column) {
                continue;
            }
            let same_name = normalize(&left_column.0) == normalize(&right_column.0);
            let name_weight = match (same_name, related(&left_column.0, &right_column.0)) {
                (true, _) => 1.0,
                (_, true) => 0.9,
                _ => 0.6,
            };
            let uniqueness = left_unique[l].max(right_unique[r]);
            pairs.push((name_weight * uniqueness, uniqueness, left_column, right_column));
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    pairs.truncate(MAX_PAIRS);

    let mut candidates = Vec::new();
    for (weight, uniqueness, left_column, right_column) in pairs {
        let kind = left_column.1.common(right_column.1);
        let left_values = values(&left.frame, &left_column.0, kind);
        let right_values = values(&right.frame, &right_column.0, kind);
        // Either side may be the smaller one, such as few orders against many customers.
        let overlap = share_found(&left_values, &right_values)?
            .max(share_found(&right_values, &left_values)?);
        if overlap >= MIN_OVERLAP {
            candidates.push(KeyCandidate {
                left: left_column.0.clone(),
                right: right_column.0.clone(),
                overlap,
                unique: uniqueness > 0.97,
                score: weight * overlap,
            });
        }
    }
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(candidates)
}

pub fn check_join(
    left: &LazyFrame,
    left_key: &str,
    right: &LazyFrame,
    right_key: &str,
    kind: ColumnType,
) -> AppResult<JoinCheck> {
    // Working with counts per key keeps this small even when a key repeats a million times.
    let count = |frame: &LazyFrame, key: &str, name: &str| {
        frame
            .clone()
            .select([column(key).cast(kind.to_polars()).alias("key")])
            .group_by([col("key")])
            .agg([len().cast(DataType::UInt64).alias(name)])
    };
    let left_counts = count(left, left_key, "l");
    let right_counts = count(right, right_key, "r");
    let join = |a: &LazyFrame, b: &LazyFrame| {
        a.clone().join(b.clone(), [col("key")], [col("key")], JoinArgs::new(JoinType::Left))
    };

    let from_left = frame::collect(join(&left_counts, &right_counts).select([
        col("l").sum().alias("rows"),
        col("l").filter(col("r").is_not_null()).sum().alias("matched"),
        (col("l") * col("r").fill_null(lit(1u64))).sum().alias("joined"),
    ]))?;
    let from_right = frame::collect(
        join(&right_counts, &left_counts).select([
            col("r").sum().alias("rows"),
            col("r").filter(col("l").is_null()).sum().alias("unmatched"),
            col("r")
                .filter(col("r").gt(lit(1u64)).and(col("key").is_not_null()))
                .len()
                .alias("repeated"),
        ]),
    )?;

    Ok(JoinCheck {
        left_rows: frame::number(&from_left, "rows")?,
        matched_left_rows: frame::number(&from_left, "matched")?,
        joined_rows: frame::number(&from_left, "joined")?,
        right_rows: frame::number(&from_right, "rows")?,
        unmatched_right_rows: frame::number(&from_right, "unmatched")?,
        repeated_right_keys: frame::number(&from_right, "repeated")?,
    })
}

/// Distinct values per row for every column, from 0 to 1.
fn uniqueness(side: &Side) -> AppResult<Vec<f64>> {
    if side.columns.is_empty() {
        return Ok(Vec::new());
    }
    let mut stats = vec![len().alias("rows")];
    for (index, (name, _)) in side.columns.iter().enumerate() {
        stats.push(column(name).approx_n_unique().alias(index.to_string()));
    }
    let stats = frame::collect(side.frame.clone().select(stats))?;
    let rows = frame::number(&stats, "rows")?.max(1) as f64;
    (0..side.columns.len())
        .map(|index| Ok((frame::number(&stats, &index.to_string())? as f64 / rows).min(1.0)))
        .collect()
}

fn values(frame: &LazyFrame, name: &str, kind: ColumnType) -> LazyFrame {
    frame
        .clone()
        .select([column(name).cast(kind.to_polars()).alias("key")])
        .filter(col("key").is_not_null())
}

fn share_found(needles: &LazyFrame, haystack: &LazyFrame) -> AppResult<f64> {
    let sample =
        frame::collect(needles.clone().unique(None, UniqueKeepStrategy::Any).limit(SAMPLE))?;
    if sample.height() == 0 {
        return Ok(0.0);
    }
    let total = sample.height() as f64;
    let found = frame::collect(
        sample
            .lazy()
            .join(haystack.clone(), [col("key")], [col("key")], JoinArgs::new(JoinType::Semi))
            .select([len().alias("found")]),
    )?;
    Ok(frame::number(&found, "found")? as f64 / total)
}
