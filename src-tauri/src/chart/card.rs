//! The single number on a card.

use duckdb::Connection;

use super::axis::{Extent, name_key};
use super::model::{AxisKind, ChartData, Label, Point};
use super::totals::{measured, total};
use crate::core::charts::{Aggregate, ChartSpec, Grain};
use crate::core::columns::ColumnType;
use crate::core::database::{TableColumn, find_column, quote};
use crate::core::error::{AppError, AppResult};

/// Keeps a wrong date from causing endless periods.
const MAX_PERIODS: f64 = 1_000_000.0;

/// `rows` is the SQL that the chart reads from.
pub fn read(
    connection: &Connection,
    spec: &ChartSpec,
    rows: &str,
    columns: &[TableColumn],
) -> AppResult<ChartData> {
    let value = total(spec.aggregate, &measured(spec, columns)?);
    let (value, skipped_rows) = match spec.across {
        Some(across) if !spec.x.is_empty() => {
            let column = find_column(columns, &spec.x)?;
            across_places(connection, spec, rows, column, &value, across)?
        }
        _ => (connection.query_row(&format!("SELECT {value} FROM {rows}"), [], |r| r.get(0))?, 0),
    };
    let unnamed = Label::Value { value: None };
    Ok(ChartData {
        axis: AxisKind::Names,
        series: vec![unnamed.clone()],
        points: vec![Point { x: unnamed, end: None, values: vec![value], details: Vec::new() }],
        series_axis: AxisKind::Names,
        detail_axis: AxisKind::Names,
        hidden_details: 0,
        series_ends: vec![None],
        totals: None,
        hidden_values: 0,
        skipped_rows,
    })
}

/// Turns the rows of each x value into a number with `value`, and these numbers into one. Rows
/// without an x value belong to none of them.
fn across_places(
    connection: &Connection,
    spec: &ChartSpec,
    rows: &str,
    column: &TableColumn,
    value: &str,
    across: Aggregate,
) -> AppResult<(Option<f64>, u64)> {
    let name = quote(&column.name);
    let combined = total(across, "value");
    let is_time = matches!(column.kind, ColumnType::Date | ColumnType::Timestamp);
    let (instant, usable) = match is_time {
        true => (format!("epoch({name})"), format!("isfinite({name})")),
        false => ("0".into(), format!("{} IS NOT NULL", name_key(column))),
    };
    let extent = Extent::read(connection, rows, &instant, &usable)?;
    let place = |key: String| {
        format!("SELECT {key} AS place, {value} AS value FROM {rows} WHERE {usable} GROUP BY place")
    };
    let sql = if is_time {
        let grain = spec.grain.unwrap_or(Grain::Month);
        if (extent.max - extent.min) / grain.seconds() > MAX_PERIODS {
            return Err(AppError::invalid(format!(
                "The dates in “{}” are too far apart for this. Choose longer periods.",
                column.name
            )));
        }
        // Without rows, a total is zero, and there is no average.
        let gap = match spec.aggregate {
            Aggregate::Count | Aggregate::Sum => "0",
            _ => "NULL",
        };
        format!(
            "WITH places AS MATERIALIZED ({})
             SELECT {combined} FROM (
                 SELECT CASE WHEN p.place IS NULL THEN {gap} ELSE p.value END AS value
                 FROM (SELECT unnest(generate_series(min(place), max(place), INTERVAL '{}')) AS place
                       FROM places) all_places
                 LEFT JOIN places p USING (place)
             )",
            place(grain.bucket(&name)),
            grain.interval(),
        )
    } else {
        format!("SELECT {combined} FROM ({})", place(name_key(column)))
    };
    Ok((connection.query_row(&sql, [], |row| row.get(0))?, extent.skipped_rows))
}
