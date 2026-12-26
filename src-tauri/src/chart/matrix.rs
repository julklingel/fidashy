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

/// Rows below other rows, in the whole matrix.
const MAX_DETAILS: u64 = 5_000;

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
    let within = match &spec.detail {
        Some(name) => Some(axis(Limits::of(ChartKind::Matrix), spec.detail_grain, name)?),
        None => None,
    };
    let axes = Axes { down: &down, within: within.as_ref(), across: across.as_ref() };
    let cells = Cells::read(connection, spec, rows, columns, &axes)?;

    let points = Heads::arrange(Some(&down), &cells.points);
    let series = Heads::arrange(across.as_ref(), &cells.series);
    let width = series.labels.len();
    let mut values = vec![vec![None; width]; points.labels.len()];
    // Which row a rank stands for, and the rows below each one.
    let mut places = HashMap::new();
    let mut details: Vec<Vec<Point>> = points.labels.iter().map(|_| Vec::new()).collect();
    for (rank, (point, x)) in cells.sorted_details(within.as_ref()) {
        let Some(&point) = points.position.get(&point) else { continue };
        places.insert(rank, (point, details[point].len()));
        details[point].push(Point {
            end: within.as_ref().and_then(|axis| axis.end_of(&x)),
            x,
            values: vec![None; width],
            details: Vec::new(),
        });
    }
    let mut totals = Totals {
        points: vec![None; points.labels.len()],
        details: details.iter().map(|details| vec![None; details.len()]).collect(),
        series: vec![None; series.labels.len()],
        all: None,
    };
    for Cell { point, detail, series: column, value } in cells.values {
        let column = column.map(|rank| series.position.get(&rank).copied());
        if let Some(detail) = detail {
            match (places.get(&detail), column) {
                (Some(&(point, detail)), Some(Some(column))) => {
                    details[point][detail].values[column] = value;
                }
                (Some(&(point, detail)), None) => totals.details[point][detail] = value,
                _ => {}
            }
            continue;
        }
        let point = point.map(|rank| points.position.get(&rank).copied());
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
            .zip(details)
            .map(|(((x, end), values), details)| Point { x, end, values, details })
            .collect(),
        series: series.labels,
        series_axis: across.map_or(AxisKind::Names, |axis| axis.kind),
        series_ends: series.ends,
        detail_axis: within.map_or(AxisKind::Names, |axis| axis.kind),
        hidden_details: cells.detail_count.saturating_sub(MAX_DETAILS),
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

struct Axes<'a> {
    down: &'a Axis,
    /// Splits the rows.
    within: Option<&'a Axis>,
    across: Option<&'a Axis>,
}

/// A value with the ranks of its row and column. A total has no rank for what it covers.
struct Cell {
    point: Option<u64>,
    detail: Option<u64>,
    series: Option<u64>,
    value: Option<f64>,
}

#[derive(Default)]
struct Cells {
    /// The rows and columns by their rank.
    points: HashMap<u64, Label>,
    series: HashMap<u64, Label>,
    /// The rows below others, with the rank of that row.
    details: HashMap<u64, (u64, Label)>,
    values: Vec<Cell>,
    /// How many different x values there are.
    place_count: u64,
    detail_count: u64,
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
        axes: &Axes<'_>,
    ) -> AppResult<Self> {
        let Axes { down, within, across } = *axes;
        let value = total(spec.aggregate, "value");
        let order = |axis: Option<&Axis>, column: &str| match axis.map(|axis| axis.kind) {
            Some(AxisKind::Names) => format!("{value} DESC NULLS LAST, {column}"),
            _ => format!("{column} NULLS LAST"),
        };
        let limit = |axis: Option<&Axis>| {
            axis.and_then(|axis| axis.max_places).unwrap_or(u32::MAX as usize) as u64
        };
        let (max_points, max_series) = (limit(Some(down)), limit(across));
        let sql = format!(
            "WITH cells AS MATERIALIZED (
                 SELECT {point} AS point, {detail} AS detail, {series} AS series, {number} AS value
                 FROM {rows} WHERE {condition}
             ),
             points AS (
                 SELECT point, row_number() OVER (ORDER BY {point_order}) AS rank
                 FROM cells GROUP BY point
             ),
             series AS (
                 SELECT series, row_number() OVER (ORDER BY {series_order}) AS rank
                 FROM cells GROUP BY series
             ),
             -- If there are too many, each row keeps about as many as the others.
             details AS (
                 SELECT point_rank, detail, row_number() OVER (ORDER BY place, point_rank) AS rank
                 FROM (
                     SELECT p.rank AS point_rank, c.detail,
                         row_number() OVER (PARTITION BY p.rank ORDER BY {detail_order}) AS place
                     FROM cells c JOIN points p ON c.point IS NOT DISTINCT FROM p.point
                     WHERE {has_details} AND p.rank <= {max_points}
                     GROUP BY p.rank, c.detail
                 )
             )
             SELECT point_rank, series_rank, {detail_rank},
                 CASE WHEN point_rank <= {max_points} THEN CAST(any_value(point) AS VARCHAR) END,
                 CASE WHEN series_rank <= {max_series} THEN CAST(any_value(series) AS VARCHAR) END,
                 CASE WHEN {detail_rank} <= {MAX_DETAILS} THEN CAST(any_value(detail) AS VARCHAR) END,
                 {value}, count(*), (SELECT count(*) FROM points), (SELECT count(*) FROM details),
                 (SELECT count(*) FROM {rows})
             FROM (
                 SELECT c.point, c.series, c.detail, c.value,
                     least(p.rank, {max_points} + 1) AS point_rank,
                     least(s.rank, {max_series} + 1) AS series_rank,
                     least(coalesce(d.rank, {MAX_DETAILS} + 1), {MAX_DETAILS} + 1) AS detail_rank
                 FROM cells c
                 JOIN points p ON c.point IS NOT DISTINCT FROM p.point
                 JOIN series s ON c.series IS NOT DISTINCT FROM s.series
                 LEFT JOIN details d
                     ON d.point_rank = p.rank AND c.detail IS NOT DISTINCT FROM d.detail
             )
             GROUP BY GROUPING SETS (
                 {detail_sets} (point_rank, series_rank), (point_rank), (series_rank), ()
             )",
            point = down.key,
            // Rows without a usable value still belong to the row above.
            detail = within.map_or("CAST(NULL AS VARCHAR)".into(), |axis| {
                format!("CASE WHEN {} THEN {} END", axis.condition, axis.key)
            }),
            series = across.map_or("CAST(NULL AS VARCHAR)", |axis| &axis.key),
            number = measured(spec, columns)?,
            condition = match across {
                Some(across) => format!("({}) AND ({})", down.condition, across.condition),
                None => down.condition.clone(),
            },
            point_order = order(Some(down), "point"),
            series_order = order(across, "series"),
            detail_order = order(within, "c.detail"),
            has_details = within.is_some(),
            detail_rank = if within.is_some() { "detail_rank" } else { "CAST(NULL AS BIGINT)" },
            detail_sets = match within {
                Some(_) => "(point_rank, detail_rank, series_rank), (point_rank, detail_rank),",
                None => "",
            },
        );
        let mut cells = Self::default();
        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let point: Option<u64> = row.get(0)?;
            let series: Option<u64> = row.get(1)?;
            let detail: Option<u64> = row.get(2)?;
            let label = |value: Option<String>, axis: Option<&Axis>| Label::Value {
                value: value.map(|key| axis.map_or(key.clone(), |axis| axis.label(key))),
            };
            // Rows beyond the limits are only part of the totals.
            if detail.is_some_and(|rank| rank > MAX_DETAILS) {
                continue;
            }
            if let (Some(rank), Some(point)) = (detail, point) {
                cells.details.insert(rank, (point, label(row.get(5)?, within)));
            }
            if let Some(rank) = point.filter(|rank| *rank <= max_points) {
                cells.points.insert(rank, label(row.get(3)?, Some(down)));
            }
            if let Some(rank) = series {
                let is_other = rank > max_series;
                let name = if is_other { Label::Other } else { label(row.get(4)?, across) };
                cells.series.insert(rank, name);
            }
            if point.is_none() && series.is_none() {
                let used: u64 = row.get(7)?;
                cells.place_count = row.get(8)?;
                cells.detail_count = row.get(9)?;
                cells.skipped_rows = row.get::<_, u64>(10)? - used;
            }
            cells.values.push(Cell { point, detail, series, value: row.get(6)? });
        }
        Ok(cells)
    }

    /// Names in alphabetical order, and everything else by value. The ranks already have that order.
    fn sorted_details(&self, axis: Option<&Axis>) -> Vec<(u64, (u64, Label))> {
        let mut details: Vec<_> =
            self.details.iter().map(|(rank, detail)| (*rank, detail.clone())).collect();
        details.sort_by_key(|(rank, _)| *rank);
        if axis.is_some_and(|axis| axis.kind == AxisKind::Names) {
            details.sort_by_cached_key(|(_, (_, label))| sort_key(label));
        }
        details
    }
}
