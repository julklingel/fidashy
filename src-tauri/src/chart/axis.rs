//! Decides how the values of a column are spread over the x axis, so that there are never more
//! points than a chart can show.

use duckdb::Connection;

use super::model::{AxisKind, Label};
use crate::core::charts::{ChartKind, Grain};
use crate::core::columns::ColumnType;
use crate::core::database::{TableColumn, quote};
use crate::core::error::AppResult;

/// Slices of a pie, rings, and categories of the other charts. The rest becomes “Other”, except for
/// rings. There are as many colors that people with color blindness can tell apart.
pub const MAX_PARTS: usize = 7;

const GRAINS: [Grain; 9] = [
    Grain::Minute,
    Grain::Hour,
    Grain::Day,
    Grain::Week,
    Grain::Month,
    Grain::Quarter,
    Grain::Year,
    Grain::Decade,
    Grain::Century,
];

impl Grain {
    /// Name in `date_trunc`.
    fn sql(self) -> &'static str {
        match self {
            Self::Minute => "minute",
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Quarter => "quarter",
            Self::Year => "year",
            Self::Decade => "decade",
            Self::Century => "century",
        }
    }

    /// SQL for the start of the period that a time is in.
    pub fn bucket(self, value: &str) -> String {
        format!("date_trunc('{}', CAST({value} AS TIMESTAMP))", self.sql())
    }

    pub fn interval(self) -> &'static str {
        match self {
            Self::Minute => "1 minute",
            Self::Hour => "1 hour",
            Self::Day => "1 day",
            Self::Week => "7 days",
            Self::Month => "1 month",
            Self::Quarter => "3 months",
            Self::Year => "1 year",
            Self::Decade => "10 years",
            Self::Century => "100 years",
        }
    }

    pub fn seconds(self) -> f64 {
        const DAY: f64 = 86_400.0;
        match self {
            Self::Minute => 60.0,
            Self::Hour => 3_600.0,
            Self::Day => DAY,
            Self::Week => 7.0 * DAY,
            Self::Month => 30.4 * DAY,
            Self::Quarter => 91.3 * DAY,
            Self::Year => 365.2 * DAY,
            Self::Decade => 3_652.0 * DAY,
            Self::Century => 36_524.0 * DAY,
        }
    }
}

/// How many places fit on an axis.
#[derive(Clone, Copy)]
pub struct Limits {
    names: usize,
    /// Missing if numbers are treated like names, because there is no axis to order them.
    numbers: Option<usize>,
    ranges: usize,
    /// When Fidashy chooses how to group dates.
    times: usize,
    /// When the user chooses.
    chosen_times: usize,
}

impl Limits {
    pub fn of(kind: ChartKind) -> Self {
        match kind {
            ChartKind::Bar | ChartKind::HorizontalBar => {
                Self { names: 30, numbers: Some(60), ranges: 30, times: 60, chosen_times: 200 }
            }
            ChartKind::Line | ChartKind::Area => {
                Self { names: 30, numbers: Some(500), ranges: 200, times: 400, chosen_times: 2_000 }
            }
            // Rows can be scrolled.
            ChartKind::Matrix => Self {
                names: 1_000,
                numbers: Some(500),
                ranges: 50,
                times: 60,
                chosen_times: 2_000,
            },
            ChartKind::Pie
            | ChartKind::Radial
            | ChartKind::Card
            | ChartKind::Table
            | ChartKind::Chat => Self {
                names: MAX_PARTS,
                numbers: None,
                ranges: 0,
                times: MAX_PARTS,
                chosen_times: MAX_PARTS,
            },
        }
    }

    /// For the columns of a matrix.
    pub fn columns() -> Self {
        Self { names: 50, numbers: Some(50), ranges: 20, times: 24, chosen_times: 100 }
    }
}

/// A range or a period, with the values as the interface gets them.
pub struct Place {
    pub start: String,
    /// Start of the next place, which is not part of this one.
    pub end: String,
}

pub struct Axis {
    pub kind: AxisKind,
    /// SQL that turns a row into its place on the axis. `NULL` is a place of its own for names.
    pub key: String,
    /// SQL for the rows that have a place.
    pub condition: String,
    /// The most places that are shown, by size. Other axes are limited by their steps.
    pub max_places: Option<usize>,
    /// All places in order, also those without rows. Missing if only places with rows are shown.
    pub places: Option<Vec<Place>>,
    pub skipped_rows: u64,
}

impl Axis {
    /// `rows` is the SQL that the chart reads from.
    pub fn of(
        connection: &Connection,
        limits: Limits,
        grain: Option<Grain>,
        rows: &str,
        column: &TableColumn,
    ) -> AppResult<Self> {
        match (column.kind, limits.numbers) {
            (ColumnType::Date | ColumnType::Timestamp, _) => {
                time(connection, limits, grain, rows, column)
            }
            (ColumnType::Integer | ColumnType::Decimal, Some(max)) => {
                numbers(connection, max, limits.ranges, rows, column)
            }
            _ => Ok(names(limits, column)),
        }
    }

    /// Where a range or period ends.
    pub fn end_of(&self, label: &Label) -> Option<String> {
        let Label::Value { value: Some(start) } = label else { return None };
        self.places.iter().flatten().find(|place| place.start == *start).map(|p| p.end.clone())
    }

    /// The value of a place as the interface gets it.
    pub fn label(&self, key: String) -> String {
        match self.kind {
            AxisKind::Ranges { step } => range_label(step, key.parse().unwrap_or_default()),
            _ => key,
        }
    }
}

fn names(limits: Limits, column: &TableColumn) -> Axis {
    Axis {
        kind: AxisKind::Names,
        key: name_key(column),
        condition: "true".into(),
        max_places: Some(limits.names),
        places: None,
        skipped_rows: 0,
    }
}

/// Text without content counts as empty.
pub fn name_key(column: &TableColumn) -> String {
    format!("nullif(CAST({} AS VARCHAR), '')", quote(&column.name))
}

fn numbers(
    connection: &Connection,
    max_numbers: usize,
    max_ranges: usize,
    rows: &str,
    column: &TableColumn,
) -> AppResult<Axis> {
    let name = quote(&column.name);
    let value = format!("CAST({name} AS DOUBLE)");
    let condition = format!("isfinite({value})");
    let extent = Extent::read(connection, rows, &value, &condition)?;

    let places: usize = connection.query_row(
        &format!(
            "SELECT count(*) FROM
             (SELECT DISTINCT {name} FROM {rows} WHERE {condition} LIMIT {})",
            max_numbers + 1
        ),
        [],
        |row| row.get(0),
    )?;
    let axis = |kind, key, places| Axis {
        kind,
        key,
        condition: condition.clone(),
        max_places: None,
        places,
        skipped_rows: extent.skipped_rows,
    };
    if places <= max_numbers {
        return Ok(axis(AxisKind::Numbers, name, None));
    }

    let step = range_step((extent.max - extent.min) / max_ranges as f64);
    let (first, last) = (range_index(step, extent.min), range_index(step, extent.max));
    let ranges = (0..=(last - first) as usize)
        .map(|i| first + i as f64)
        .map(|i| Place { start: range_label(step, i), end: range_label(step, i + 1.0) })
        .collect();
    let key = range_key(step, &value);
    Ok(axis(AxisKind::Ranges { step }, key, Some(ranges)))
}

/// Where a range starts. Dividing by a whole number avoids 0.30000000000000004.
fn range_start(step: f64, index: f64) -> f64 {
    let start = if step < 1.0 { index / (1.0 / step).round() } else { index * step };
    // Adding zero turns “-0” into “0”.
    start + 0.0
}

fn range_label(step: f64, index: f64) -> String {
    range_start(step, index).to_string()
}

/// The range that a value is in. Dividing alone is not exact: 0.3 / 0.1 is a little less than 3.
fn range_index(step: f64, value: f64) -> f64 {
    let index = (value / step).floor();
    if value >= range_start(step, index + 1.0) {
        index + 1.0
    } else if value < range_start(step, index) {
        index - 1.0
    } else {
        index
    }
}

/// `range_index` in SQL.
fn range_key(step: f64, value: &str) -> String {
    let index = format!("floor({value} / {step:?})");
    let start = |index: &str| match step < 1.0 {
        true => format!("({index}) / {:?}", (1.0 / step).round()),
        false => format!("({index}) * {step:?}"),
    };
    format!(
        "{index} + CASE WHEN {value} >= {} THEN 1 WHEN {value} < {} THEN -1 ELSE 0 END",
        start(&format!("{index} + 1")),
        start(&index),
    )
}

/// The next larger step that is easy to read: 1, 2 or 5 with any number of zeros.
fn range_step(raw: f64) -> f64 {
    let magnitude = raw.log10().floor() as i32;
    let scaled = raw / 10f64.powi(magnitude);
    let digit = [1.0, 2.0, 5.0].into_iter().find(|digit| scaled <= *digit).unwrap_or(10.0);
    // Dividing gives exactly 0.2, while multiplying with 0.1 may not.
    if magnitude < 0 { digit / 10f64.powi(-magnitude) } else { digit * 10f64.powi(magnitude) }
}

fn time(
    connection: &Connection,
    limits: Limits,
    grain: Option<Grain>,
    rows: &str,
    column: &TableColumn,
) -> AppResult<Axis> {
    let name = quote(&column.name);
    let condition = format!("isfinite({name})");
    let extent = Extent::read(connection, rows, &format!("epoch({name})"), &condition)?;

    let finest = if column.kind == ColumnType::Date { Grain::Day } else { Grain::Minute };
    let wanted = grain.unwrap_or(finest).max(finest);
    let limit = if grain.is_some() { limits.chosen_times } else { limits.times };
    // A span can touch one more month than it is long. The rest may only be too many centuries.
    let grain = GRAINS
        .into_iter()
        .filter(|grain| *grain >= wanted)
        .find(|grain| (extent.max - extent.min) / grain.seconds() + 1.0 < limit as f64)
        .unwrap_or(Grain::Century);

    let bucket = |value: &str| grain.bucket(value);
    let text = |value: &str| format!("strftime({value}, '%Y-%m-%dT%H:%M:%S')");
    let places = connection
        .prepare(&format!(
            "SELECT {}, {} FROM (
                 SELECT unnest(generate_series({}, {}, INTERVAL '{}')) AS place
                 FROM (SELECT min({name}) AS first, max({name}) AS last
                       FROM {rows} WHERE {condition})
             ) ORDER BY place",
            text("place"),
            text(&format!("place + INTERVAL '{}'", grain.interval())),
            bucket("first"),
            bucket("last"),
            grain.interval(),
        ))?
        .query_map([], |row| Ok(Place { start: row.get(0)?, end: row.get(1)? }))?
        .collect::<Result<_, _>>()?;
    Ok(Axis {
        kind: AxisKind::Time { grain },
        key: text(&bucket(&name)),
        condition,
        max_places: None,
        places: Some(places),
        skipped_rows: extent.skipped_rows,
    })
}

pub struct Extent {
    pub min: f64,
    pub max: f64,
    /// Rows without a usable value.
    pub skipped_rows: u64,
}

impl Extent {
    pub fn read(connection: &Connection, rows: &str, value: &str, usable: &str) -> AppResult<Self> {
        // `coalesce`, because empty cells are neither usable nor unusable for SQL.
        let sql = format!(
            "SELECT coalesce(min({value}) FILTER ({usable}), 0),
                 coalesce(max({value}) FILTER ({usable}), 0),
                 count(*) FILTER (NOT coalesce({usable}, false))
             FROM {rows}"
        );
        Ok(connection.query_row(&sql, [], |row| {
            Ok(Self { min: row.get(0)?, max: row.get(1)?, skipped_rows: row.get(2)? })
        })?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_easy_to_read() {
        assert_eq!(range_step(1.0), 1.0);
        assert_eq!(range_step(3.3), 5.0);
        assert_eq!(range_step(812.0), 1_000.0);
        assert_eq!(range_step(0.013), 0.02);
        assert_eq!(range_step(0.07), 0.1);
    }

    #[test]
    fn values_are_in_the_range_that_starts_with_them() {
        for step in [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 50.0] {
            for index in -300..300 {
                let index = f64::from(index);
                assert_eq!(range_index(step, range_start(step, index)), index);
            }
        }
    }
}
