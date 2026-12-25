//! SQL that converts a column to another type. Values that do not fit become empty, so one odd
//! value can never make a whole table unreadable.

use serde::{Deserialize, Serialize};

use super::columns::ColumnType;
use super::database::{TableColumn, literal, quote};

/// How text is written that should become a number or a date.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// `1234.56`, `2024-12-31`
    #[default]
    Standard,
    /// `1.234,56`
    DecimalComma,
    /// `31.12.2024`
    DayMonthDots,
    /// `31/12/2024`
    DayMonthSlashes,
    /// `12/31/2024`
    MonthDaySlashes,
}

impl Format {
    /// The formats that make a difference for a conversion.
    pub fn all(from: ColumnType, to: ColumnType) -> &'static [Self] {
        match (from, to) {
            (ColumnType::Text, ColumnType::Decimal) => &[Self::Standard, Self::DecimalComma],
            (ColumnType::Text, ColumnType::Date | ColumnType::Timestamp) => {
                &[Self::Standard, Self::DayMonthDots, Self::DayMonthSlashes, Self::MonthDaySlashes]
            }
            _ => &[Self::Standard],
        }
    }

    fn date_pattern(self) -> Option<&'static str> {
        match self {
            Self::Standard | Self::DecimalComma => None,
            Self::DayMonthDots => Some("%d.%m.%Y"),
            Self::DayMonthSlashes => Some("%d/%m/%Y"),
            Self::MonthDaySlashes => Some("%m/%d/%Y"),
        }
    }
}

const COMMA_DECIMAL: &str = r"[+-]?(\d{1,3}(\.\d{3})+|\d+)(,\d+)?";
/// Digits that a number would not give back: `+49…`, `00123`, and more than a decimal can hold.
const LABEL: &str = r"^\s*(\+|-?0\d|-?\d{16,}\s*$)";

/// A day, a month and two digits for the year, with or without a time.
const SHORT_YEAR: &str = r"^\s*\d{1,2}[./]\d{1,2}[./]\d{2}(\s|$)";

/// An expression for the column's values as `to`.
///
/// With `Format::Standard` it only consists of casts and operators. That matters for expressions
/// that end up in the database file: after a crash, DuckDB repeats the last statements before its
/// functions are available, and could not open the file if one of them was needed.
pub fn convert(column: &TableColumn, to: ColumnType, format: Format) -> String {
    let value = quote(&column.name);
    let sql_type = to.to_sql();
    if column.sql_type == sql_type {
        return value;
    }
    if column.kind != ColumnType::Text {
        return format!("TRY_CAST({value} AS {sql_type})");
    }
    let text = text(column);
    match to {
        ColumnType::Text | ColumnType::Boolean | ColumnType::Integer => {
            format!("TRY_CAST({text} AS {sql_type})")
        }
        ColumnType::Decimal => number(&text, format),
        ColumnType::Date => format!("CAST({} AS DATE)", time(&text, format)),
        ColumnType::Timestamp => time(&text, format),
    }
}

/// A condition for values that `convert` keeps, but not exactly: `3.7` becomes `4`, `007` becomes
/// `7`, and a date loses its time.
pub fn changes(column: &TableColumn, to: ColumnType, format: Format) -> String {
    let converted = convert(column, to, format);
    if column.kind != ColumnType::Text {
        let value = quote(&column.name);
        return format!("TRY_CAST({converted} AS {}) IS DISTINCT FROM {value}", column.sql_type);
    }
    let text = text(column);
    match to {
        ColumnType::Text | ColumnType::Boolean | ColumnType::Timestamp => "false".into(),
        ColumnType::Integer => format!(
            "(regexp_matches({text}, {}) OR TRY_CAST({text} AS DOUBLE) IS DISTINCT FROM {converted})",
            literal(LABEL)
        ),
        ColumnType::Decimal => format!("regexp_matches({text}, {})", literal(LABEL)),
        ColumnType::Date => {
            format!("{} IS DISTINCT FROM CAST({converted} AS TIMESTAMP)", time(&text, format))
        }
    }
}

/// `ColumnType::Text` also covers types without a counterpart here, such as times and lists.
fn text(column: &TableColumn) -> String {
    let value = quote(&column.name);
    if column.sql_type == "VARCHAR" { value } else { format!("CAST({value} AS VARCHAR)") }
}

fn number(text: &str, format: Format) -> String {
    if format == Format::DecimalComma {
        return format!(
            "CASE WHEN regexp_full_match(trim({text}), {}) \
             THEN TRY_CAST(replace(replace({text}, '.', ''), ',', '.') AS DOUBLE) END",
            literal(COMMA_DECIMAL)
        );
    }
    // `nan` and `inf` are words here, not numbers. See `convert` for why this is not `isfinite`.
    let number = format!("TRY_CAST({text} AS DOUBLE)");
    let max = f64::MAX;
    format!("CASE WHEN {number} BETWEEN -{max:e} AND {max:e} THEN {number} END")
}

/// A condition for dates such as `31.12.24`, where the century is a guess.
pub fn has_short_year(column: &TableColumn, to: ColumnType, format: Format) -> String {
    if format.date_pattern().is_none() || !Format::all(column.kind, to).contains(&format) {
        return "false".into();
    }
    format!("regexp_matches({}, {})", text(column), literal(SHORT_YEAR))
}

fn time(text: &str, format: Format) -> String {
    let time = match format.date_pattern() {
        None => format!("TRY_CAST({text} AS TIMESTAMP)"),
        Some(date) => {
            // Two digits come first, because `%Y` would take `24` for the year 24. DuckDB reads
            // them as 1969 to 2068.
            let patterns = [date.replace("%Y", "%y"), date.to_string()]
                .iter()
                .flat_map(|date| {
                    ["", " %H:%M", " %H:%M:%S", " %H:%M:%S.%f"]
                        .map(|time| literal(&format!("{date}{time}")))
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("try_strptime(trim({text}), [{patterns}])")
        }
    };
    // The cast reads `14/12/26` as a day in the year 14, which is never what was meant.
    format!("CASE WHEN {time} >= TIMESTAMP '1000-01-01' THEN {time} END")
}
