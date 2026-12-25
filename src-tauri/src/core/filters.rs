//! Conditions that rows have to meet. Tables and charts are filtered alike.

use serde::{Deserialize, Serialize};

use super::columns::ColumnType;
use super::database::{TableColumn, find_column, literal, quote};
use super::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub column: String,
    pub operator: Operator,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operator {
    Contains,
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    AtLeast,
    IsEmpty,
    IsNotEmpty,
}

/// SQL for the rows that fit all filters, or nothing if there are none. Several `Equals` on the
/// same column are alternatives, because no row could fit more than one of them.
pub fn condition(columns: &[TableColumn], filters: &[Filter]) -> AppResult<Option<String>> {
    let mut groups: Vec<(&Filter, Vec<String>)> = Vec::new();
    for filter in filters {
        let sql = single(find_column(columns, &filter.column)?, filter)?;
        let alternatives = groups.iter_mut().find(|(first, _)| {
            filter.operator == Operator::Equals
                && first.operator == Operator::Equals
                && first.column == filter.column
        });
        match alternatives {
            Some((_, group)) => group.push(sql),
            None => groups.push((filter, vec![sql])),
        }
    }
    let conditions: Vec<_> =
        groups.iter().map(|(_, group)| format!("({})", group.join(" OR "))).collect();
    Ok((!conditions.is_empty()).then(|| conditions.join(" AND ")))
}

fn single(column: &TableColumn, filter: &Filter) -> AppResult<String> {
    let name = quote(&column.name);
    // Text without content counts as empty.
    let content = match column.kind {
        ColumnType::Text => format!("nullif(CAST({name} AS VARCHAR), '')"),
        _ => name.clone(),
    };
    let comparison = |sign: &str| -> AppResult<String> {
        let value = match column.kind {
            // Spaces belong to a text, and are only in the way everywhere else.
            ColumnType::Text => &filter.value,
            _ => filter.value.trim(),
        };
        check_value(column, value)?;
        let sql_type = match column.kind {
            // Whole numbers are compared exactly, since large ones lose digits as decimals.
            ColumnType::Integer if value.parse::<i64>().is_ok() => "BIGINT",
            // Comparing as the widest matching type lets `> 1.5` work on whole numbers.
            ColumnType::Integer | ColumnType::Decimal => "DOUBLE",
            kind => kind.to_sql(),
        };
        Ok(format!("{name} {sign} CAST({} AS {sql_type})", literal(value)))
    };
    match filter.operator {
        Operator::Contains => Ok(format!(
            "contains(lower(CAST({name} AS VARCHAR)), lower({}))",
            literal(&filter.value)
        )),
        Operator::Equals => comparison("="),
        // Rows without a value are different from any value.
        Operator::NotEquals => comparison("IS DISTINCT FROM"),
        Operator::GreaterThan => comparison(">"),
        Operator::LessThan => comparison("<"),
        Operator::AtLeast => comparison(">="),
        Operator::IsEmpty => Ok(format!("{content} IS NULL")),
        Operator::IsNotEmpty => Ok(format!("{content} IS NOT NULL")),
    }
}

fn check_value(column: &TableColumn, value: &str) -> AppResult<()> {
    let expected = match column.kind {
        ColumnType::Integer | ColumnType::Decimal if value.parse::<f64>().is_err() => "a number",
        ColumnType::Boolean if value.parse::<bool>().is_err() => "true or false",
        ColumnType::Date | ColumnType::Timestamp if !starts_like_a_date(value) => {
            "a date such as 2024-12-31"
        }
        _ => return Ok(()),
    };
    Err(AppError::invalid(format!("“{}” needs {expected}.", column.name)))
}

fn starts_like_a_date(value: &str) -> bool {
    let parts: Vec<_> = value.get(..10).unwrap_or_default().split('-').collect();
    matches!(parts[..], [y, m, d]
        if y.len() == 4 && y.parse::<u16>().is_ok()
            && matches!(m.parse::<u8>(), Ok(1..=12)) && matches!(d.parse::<u8>(), Ok(1..=31)))
}
