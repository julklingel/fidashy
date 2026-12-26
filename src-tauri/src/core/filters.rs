//! Conditions that rows have to meet. Tables and charts are filtered alike.

use serde::{Deserialize, Deserializer, Serialize};

use super::columns::ColumnType;
use super::database::{TableColumn, find_column, literal, quote};
use super::error::{AppError, AppResult};
use super::periods::Period;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub column: String,
    pub operator: Operator,
    /// Alternatives. Filters from before there could be several have a single `value`.
    #[serde(default, alias = "value", deserialize_with = "one_or_more")]
    pub values: Vec<String>,
}

fn one_or_more<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Values {
        One(String),
        More(Vec<String>),
    }
    Ok(match Values::deserialize(deserializer)? {
        Values::One(value) => vec![value],
        Values::More(values) => values,
    })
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
    /// In a period, which `core/periods.rs` reads.
    During,
    IsEmpty,
    IsNotEmpty,
}

/// SQL for the rows that fit all filters, or nothing if there are none.
pub fn condition(columns: &[TableColumn], filters: &[Filter]) -> AppResult<Option<String>> {
    let conditions = filters
        .iter()
        .map(|filter| single(find_column(columns, &filter.column)?, filter))
        .collect::<AppResult<Vec<_>>>()?;
    Ok((!conditions.is_empty()).then(|| conditions.join(" AND ")))
}

fn single(column: &TableColumn, filter: &Filter) -> AppResult<String> {
    let name = quote(&column.name);
    // Text without content counts as empty.
    let content = match column.kind {
        ColumnType::Text => format!("nullif(CAST({name} AS VARCHAR), '')"),
        _ => name.clone(),
    };
    match filter.operator {
        Operator::IsEmpty => return Ok(format!("{content} IS NULL")),
        Operator::IsNotEmpty => return Ok(format!("{content} IS NOT NULL")),
        _ if filter.values.is_empty() => {
            return Err(AppError::invalid(format!("Choose a value for “{}”.", column.name)));
        }
        _ => {}
    }
    let conditions = filter
        .values
        .iter()
        .map(|value| with_value(column, filter.operator, value))
        .collect::<AppResult<Vec<_>>>()?;
    let either = if filter.operator == Operator::NotEquals { " AND " } else { " OR " };
    Ok(format!("({})", conditions.join(either)))
}

fn with_value(column: &TableColumn, operator: Operator, value: &str) -> AppResult<String> {
    let name = quote(&column.name);
    if operator == Operator::During {
        return during(column, value.trim());
    }
    let sign = match operator {
        Operator::Contains => {
            let value = literal(value);
            return Ok(format!("contains(lower(CAST({name} AS VARCHAR)), lower({value}))"));
        }
        Operator::Equals => "=",
        // Rows without a value are different from any value.
        Operator::NotEquals => "IS DISTINCT FROM",
        Operator::GreaterThan => ">",
        Operator::LessThan => "<",
        Operator::AtLeast => ">=",
        Operator::During | Operator::IsEmpty | Operator::IsNotEmpty => {
            return Err(AppError::Internal("This condition has no single value.".into()));
        }
    };
    let value = match column.kind {
        // Spaces belong to a text, and are only in the way everywhere else.
        ColumnType::Text => value,
        _ => value.trim(),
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
}

fn during(column: &TableColumn, period: &str) -> AppResult<String> {
    if !matches!(column.kind, ColumnType::Date | ColumnType::Timestamp) {
        return Err(AppError::invalid(format!("“{}” has no dates.", column.name)));
    }
    let Some(Period { start, end }) = Period::read(period) else {
        return Err(AppError::invalid(format!("Choose a period for “{}”.", column.name)));
    };
    let name = quote(&column.name);
    Ok(format!("({name} >= DATE '{start}' AND {name} < DATE '{end}')"))
}

/// Joins several `Equals` on the same column. They were alternatives before a filter could have
/// several values, and no row could fit them otherwise.
pub fn join_alternatives(filters: Vec<Filter>) -> Vec<Filter> {
    let mut joined: Vec<Filter> = Vec::new();
    for filter in filters {
        let same = joined.iter_mut().find(|other| {
            filter.operator == Operator::Equals
                && other.operator == Operator::Equals
                && other.column == filter.column
        });
        match same {
            Some(other) => other.values.extend(filter.values),
            None => joined.push(filter),
        }
    }
    joined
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_filters_from_before_there_were_several_values() {
        let text = r#"[{"column": "a", "operator": "equals", "value": "x"},
            {"column": "b", "operator": "isEmpty"},
            {"column": "a", "operator": "equals", "values": ["y", "z"]}]"#;
        let filters = join_alternatives(serde_json::from_str(text).unwrap());
        let filter = |column: &str, operator, values: &[&str]| Filter {
            column: column.into(),
            operator,
            values: values.iter().map(|value| value.to_string()).collect(),
        };
        let expected =
            [filter("a", Operator::Equals, &["x", "y", "z"]), filter("b", Operator::IsEmpty, &[])];
        assert_eq!(filters, expected);
    }
}
