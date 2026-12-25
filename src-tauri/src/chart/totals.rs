//! Numbers about all rows together: the one on a card, and those at the end of a table.

use duckdb::Connection;

use super::model::{AxisKind, ChartData, Label, Point};
use super::service::number;
use crate::core::charts::{Aggregate, ChartKind, ChartSpec};
use crate::core::database::{TableColumn, find_column};
use crate::core::error::AppResult;

/// `rows` is the SQL that the chart reads from.
pub fn read(
    connection: &Connection,
    spec: &ChartSpec,
    rows: &str,
    columns: &[TableColumn],
) -> AppResult<ChartData> {
    let is_card = spec.kind == ChartKind::Card;
    let name = |value: String| Label::Value { value: Some(value) };
    let unnamed = Label::Value { value: None };
    let (series, numbers, aggregates) = if is_card {
        let number = match spec.aggregate {
            // Any number will do, because rows are counted and not values.
            Aggregate::Count => "0".into(),
            _ => number(spec.y.as_deref(), columns)?,
        };
        (vec![unnamed.clone()], vec![number], vec![spec.aggregate])
    } else {
        for column in &spec.columns {
            find_column(columns, &column.name)?;
        }
        let summarized = || spec.columns.iter().filter(|column| column.summarized);
        let numbers = summarized().map(|column| number(Some(&column.name), columns));
        (
            summarized().map(|column| name(column.name.clone())).collect(),
            numbers.collect::<AppResult<_>>()?,
            spec.summaries.clone(),
        )
    };

    let values = aggregates
        .iter()
        .flat_map(|aggregate| numbers.iter().map(|number| total(*aggregate, number)))
        .collect::<Vec<_>>();
    let mut points = Vec::new();
    if !values.is_empty() {
        let sql = format!("SELECT {} FROM {rows}", values.join(", "));
        let values: Vec<Option<f64>> = connection
            .query_row(&sql, [], |row| (0..values.len()).map(|index| row.get(index)).collect())?;
        points = aggregates
            .iter()
            .zip(values.chunks(numbers.len()))
            .map(|(aggregate, values)| Point {
                x: if is_card { unnamed.clone() } else { name(key(*aggregate).into()) },
                end: None,
                values: values.to_vec(),
            })
            .collect();
    }
    Ok(ChartData {
        axis: AxisKind::Names,
        series,
        points,
        hidden_values: 0,
        negative_values: 0,
        skipped_rows: 0,
    })
}

/// SQL that turns the numbers of all rows into one.
fn total(aggregate: Aggregate, number: &str) -> String {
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
