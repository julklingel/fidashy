//! The numbers at the end of a table, and how rows become a single number.

use duckdb::Connection;

use super::model::{AxisKind, ChartData, Label, Point};
use super::service::number;
use crate::core::charts::{Aggregate, ChartSpec};
use crate::core::database::{TableColumn, find_column};
use crate::core::error::AppResult;

/// `rows` is the SQL that the chart reads from.
pub fn read(
    connection: &Connection,
    spec: &ChartSpec,
    rows: &str,
    columns: &[TableColumn],
) -> AppResult<ChartData> {
    for column in &spec.columns {
        find_column(columns, &column.name)?;
    }
    let name = |value: &str| Label::Value { value: Some(value.into()) };
    let summarized = || spec.columns.iter().filter(|column| column.summarized);
    let series = summarized().map(|column| name(&column.name)).collect::<Vec<_>>();
    let numbers = summarized()
        .map(|column| number(Some(&column.name), columns))
        .collect::<AppResult<Vec<_>>>()?;

    let values = spec
        .summaries
        .iter()
        .flat_map(|aggregate| numbers.iter().map(|number| total(*aggregate, number)))
        .collect::<Vec<_>>();
    let mut points = Vec::new();
    if !values.is_empty() {
        let sql = format!("SELECT {} FROM {rows}", values.join(", "));
        let values: Vec<Option<f64>> = connection
            .query_row(&sql, [], |row| (0..values.len()).map(|index| row.get(index)).collect())?;
        points = spec
            .summaries
            .iter()
            .zip(values.chunks(numbers.len()))
            .map(|(aggregate, values)| Point {
                x: name(key(*aggregate)),
                end: None,
                values: values.to_vec(),
                details: Vec::new(),
            })
            .collect();
    }
    Ok(ChartData {
        axis: AxisKind::Names,
        series_axis: AxisKind::Names,
        detail_axis: AxisKind::Names,
        hidden_details: 0,
        series_ends: vec![None; series.len()],
        totals: None,
        series,
        points,
        hidden_values: 0,
        skipped_rows: 0,
    })
}

/// SQL that turns the numbers of rows into one.
pub fn total(aggregate: Aggregate, number: &str) -> String {
    match aggregate {
        Aggregate::Count => format!("CAST(count({number}) AS DOUBLE)"),
        // No rows add up to zero.
        Aggregate::Sum => format!("coalesce(sum({number}), 0)"),
        Aggregate::Average => format!("avg({number})"),
        Aggregate::Median => format!("median({number})"),
        Aggregate::Min => format!("min({number})"),
        Aggregate::Max => format!("max({number})"),
    }
}

/// SQL for the number of a row that `total` combines.
pub fn measured(spec: &ChartSpec, columns: &[TableColumn]) -> AppResult<String> {
    match spec.aggregate {
        // Any number will do, because rows are counted and not values.
        Aggregate::Count => Ok("0".into()),
        _ => number(spec.y.as_deref(), columns),
    }
}

/// The name that the interface uses as well.
fn key(aggregate: Aggregate) -> &'static str {
    match aggregate {
        Aggregate::Count => "count",
        Aggregate::Sum => "sum",
        Aggregate::Average => "average",
        Aggregate::Median => "median",
        Aggregate::Min => "min",
        Aggregate::Max => "max",
    }
}
