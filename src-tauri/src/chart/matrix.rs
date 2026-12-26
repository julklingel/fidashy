//! A table with a row for each x value, a column for each category, and totals.

use std::collections::HashMap;

use duckdb::Connection;

use super::axis::{Axis, Limits};
use super::model::{AxisKind, ChartData, Label, Point, Totals};
use super::service::sort_key;
use super::totals::{measured, total};
use crate::core::charts::{ChartKind, ChartSpec};
use crate::core::database::{TableColumn, find_column};
use crate::core::error::AppResult;

/// `rows` is the SQL that the chart reads from.
pub fn read(
    connection: &Connection,
    spec: &ChartSpec,
    rows: &str,
    columns: &[TableColumn],
) -> AppResult<ChartData> {
    let axis = |limits, grain, name: &str| {
        Axis::of(connection, limits, grain, rows, find_column(columns, name)?)
    };
    let down = axis(Limits::of(ChartKind::Matrix), spec.grain, &spec.x)?;
    let across = match &spec.category {
        Some(name) => Some(axis(Limits::columns(), spec.category_grain, name)?),
        None => None,
    };
    let cells = Cells::read(connection, spec, rows, columns, &down, across.as_ref())?;

    let points = Heads::arrange(Some(&down), &cells.points);
    let series = Heads::arrange(across.as_ref(), &cells.series);
    let mut values = vec![vec![None; series.labels.len()]; points.labels.len()];
    let mut totals = Totals {
        points: vec![None; points.labels.len()],
        series: vec![None; series.labels.len()],
        all: None,
    };
    for (point, column, value) in cells.values {
        let point = point.map(|rank| points.position.get(&rank).copied());
        let column = column.map(|rank| series.position.get(&rank).copied());
        match (point, column) {
            (Some(Some(point)), Some(Some(column))) => values[point][column] = value,
            (Some(Some(point)), None) => totals.points[point] = value,
            (None, Some(Some(column))) => totals.series[column] = value,
            (None, None) => totals.all = value,
            // A row that did not fit.
            _ => {}
        }
    }

    let found = cells.place_count;
    let shown = down.max_places.map_or(found, |max| found.min(max as u64));
    Ok(ChartData {
        axis: down.kind,
        points: points
            .labels
            .into_iter()
            .zip(points.ends)
            .zip(values)
            .map(|((x, end), values)| Point { x, end, values })
            .collect(),
        series: series.labels,
        series_axis: across.map_or(AxisKind::Names, |axis| axis.kind),
        series_ends: series.ends,
        totals: spec.totals.then_some(totals),
        hidden_values: found - shown,
        skipped_rows: cells.skipped_rows,
    })
}

/// The names of rows or columns.
struct Heads {
    labels: Vec<Label>,
    ends: Vec<Option<String>>,
    /// Where the ones with a rank from the query are.
    position: HashMap<u64, usize>,
}

impl Heads {
    /// Puts names in alphabetical order, and adds the periods and ranges in between that have no
    /// rows.
    fn arrange(axis: Option<&Axis>, ranked: &HashMap<u64, Label>) -> Self {
        let mut labels: Vec<Label> = match axis.and_then(|axis| axis.places.as_ref()) {
            Some(places) if !ranked.is_empty() => places
                .iter()
                .map(|place| Label::Value { value: Some(place.start.clone()) })
                .collect(),
            _ => {
                let mut ranks: Vec<_> = ranked.iter().collect();
                ranks.sort_by_key(|(rank, _)| **rank);
                ranks.into_iter().map(|(_, label)| label.clone()).collect()
            }
        };
        if axis.is_some_and(|axis| axis.kind == AxisKind::Names) {
            labels.sort_by_key(sort_key);
        }
        let places: HashMap<_, _> =
            labels.iter().enumerate().map(|(index, label)| (label, index)).collect();
        let position =
            ranked.iter().filter_map(|(rank, label)| Some((*rank, *places.get(label)?))).collect();
        let ends = match axis.and_then(|axis| axis.places.as_ref()) {
            Some(places) if !ranked.is_empty() => {
                places.iter().map(|place| Some(place.end.clone())).collect()
            }
            _ => vec![None; labels.len()],
        };
        Self { labels, ends, position }
    }
}

#[derive(Default)]
struct Cells {
    /// The rows and columns by their rank.
    points: HashMap<u64, Label>,
    series: HashMap<u64, Label>,
    /// The ranks of row and column with the value. A total has no rank for what it covers.
    values: Vec<(Option<u64>, Option<u64>, Option<f64>)>,
    /// How many different x values there are.
    place_count: u64,
    skipped_rows: u64,
}

impl Cells {
    /// Reads all cells and totals at once. DuckDB combines the rows themselves for each of them, so
    /// even averages and medians are right.
    fn read(
        connection: &Connection,
        spec: &ChartSpec,
        rows: &str,
        columns: &[TableColumn],
        down: &Axis,
        across: Option<&Axis>,
    ) -> AppResult<Self> {
        let value = total(spec.aggregate, "value");
        let order = |axis: Option<&Axis>, column: &str| match axis.map(|axis| axis.kind) {
            Some(AxisKind::Names) => format!("{value} DESC NULLS LAST, {column}"),
            _ => column.to_string(),
        };
        let limit = |axis: Option<&Axis>| {
            axis.and_then(|axis| axis.max_places).unwrap_or(u32::MAX as usize) as u64
        };
        let (max_points, max_series) = (limit(Some(down)), limit(across));
        let sql = format!(
            "WITH cells AS MATERIALIZED (
                 SELECT {point} AS point, {series} AS series, {number} AS value
                 FROM {rows} WHERE {condition}
             ),
             points AS (
                 SELECT point, row_number() OVER (ORDER BY {point_order}) AS rank
                 FROM cells GROUP BY point
             ),
             series AS (
                 SELECT series, row_number() OVER (ORDER BY {series_order}) AS rank
                 FROM cells GROUP BY series
             )
             SELECT point_rank, series_rank,
                 CASE WHEN point_rank <= {max_points} THEN CAST(any_value(point) AS VARCHAR) END,
                 CASE WHEN series_rank <= {max_series} THEN CAST(any_value(series) AS VARCHAR) END,
                 {value}, count(*), (SELECT count(*) FROM points), (SELECT count(*) FROM {rows})
             FROM (
                 SELECT c.point, c.series, c.value,
                     least(p.rank, {max_points} + 1) AS point_rank,
                     least(s.rank, {max_series} + 1) AS series_rank
                 FROM cells c
                 JOIN points p ON c.point IS NOT DISTINCT FROM p.point
                 JOIN series s ON c.series IS NOT DISTINCT FROM s.series
             )
             GROUP BY GROUPING SETS ((point_rank, series_rank), (point_rank), (series_rank), ())",
            point = down.key,
            series = across.map_or("CAST(NULL AS VARCHAR)", |axis| &axis.key),
            number = measured(spec, columns)?,
            condition = match across {
                Some(across) => format!("({}) AND ({})", down.condition, across.condition),
                None => down.condition.clone(),
            },
            point_order = order(Some(down), "point"),
            series_order = order(across, "series"),
        );
        let mut cells = Self::default();
        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let (point, series): (Option<u64>, Option<u64>) = (row.get(0)?, row.get(1)?);
            let label = |value: Option<String>, axis: Option<&Axis>| Label::Value {
                value: value.map(|key| axis.map_or(key.clone(), |axis| axis.label(key))),
            };
            // Rows beyond the limit are only part of the totals.
            if let Some(rank) = point.filter(|rank| *rank <= max_points) {
                cells.points.insert(rank, label(row.get(2)?, Some(down)));
            }
            if let Some(rank) = series {
                let is_other = rank > max_series;
                let name = if is_other { Label::Other } else { label(row.get(3)?, across) };
                cells.series.insert(rank, name);
            }
            if point.is_none() && series.is_none() {
                let used: u64 = row.get(5)?;
                cells.place_count = row.get(6)?;
                cells.skipped_rows = row.get::<_, u64>(7)? - used;
            }
            cells.values.push((point, series, row.get(4)?));
        }
        Ok(cells)
    }
}
