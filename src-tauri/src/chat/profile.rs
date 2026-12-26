//! What the model has to know about a table: its columns, and which values they have.

use duckdb::Connection;

use crate::core::charts::Grain;
use crate::core::columns::ColumnType;
use crate::core::database::{self, TableColumn, quote};
use crate::core::error::AppResult;

/// A text column with at most this many values is listed in full. The model can then only pick one
/// that exists, also if the question has another word for it.
const MAX_LISTED: usize = 40;
/// Longer values are descriptions rather than names.
const MAX_LENGTH: usize = 60;
/// For all columns together. The model has to read them.
const MAX_LISTED_TOTAL: usize = 250;
const EXAMPLES: usize = 5;
/// Characters for the descriptions. Further columns are only listed by name.
const MAX_DESCRIPTIONS: usize = 9_000;

pub struct Profile {
    pub table: String,
    pub rows: u64,
    pub columns: Vec<Column>,
    /// The dates that a period is about.
    pub dates: Option<String>,
}

pub struct Column {
    pub column: TableColumn,
    /// All values, if there are only a few.
    pub values: Option<Vec<String>>,
    /// Whether some numbers are below zero, which usually is money that was paid.
    pub is_signed: bool,
    about: String,
}

impl Column {
    pub fn name(&self) -> &str {
        &self.column.name
    }

    pub fn is_number(&self) -> bool {
        matches!(self.column.kind, ColumnType::Integer | ColumnType::Decimal)
    }

    pub fn is_text(&self) -> bool {
        self.column.kind == ColumnType::Text
    }
}

impl Profile {
    pub fn read(
        connection: &Connection,
        table: &str,
        date_column: Option<&str>,
    ) -> AppResult<Self> {
        let columns = database::table_columns(connection, table)?;
        let is_time =
            |column: &&TableColumn| matches!(column.kind, ColumnType::Date | ColumnType::Timestamp);
        let dates = columns
            .iter()
            .filter(is_time)
            .find(|column| Some(column.name.as_str()) == date_column)
            .or_else(|| columns.iter().find(is_time))
            .map(|column| column.name.clone());

        // One pass over the table. Approximate counts and samples need little memory.
        let facts: Vec<_> = columns.iter().map(facts).collect();
        let sql = format!("SELECT count(*), {} FROM main.{}", facts.join(", "), quote(table));
        let (rows, facts) = connection.query_row(&sql, [], |row| {
            let facts = (0..columns.len())
                .map(|index| {
                    Ok((
                        row.get::<_, Option<String>>(3 * index + 1)?,
                        row.get::<_, Option<String>>(3 * index + 2)?,
                        row.get::<_, Option<i64>>(3 * index + 3)?.unwrap_or_default(),
                    ))
                })
                .collect::<duckdb::Result<Vec<_>>>()?;
            Ok((row.get(0)?, facts))
        })?;

        let mut free = MAX_LISTED_TOTAL;
        let mut described = Vec::with_capacity(columns.len());
        for (column, (first, second, distinct)) in columns.into_iter().zip(facts) {
            let mut values = None;
            // The count is approximate, so a few more could still be few enough.
            if column.kind == ColumnType::Text && distinct as usize <= MAX_LISTED + 5 {
                values = few_values(connection, table, &column.name)?
                    .filter(|values| values.len() <= free);
                free -= values.as_ref().map_or(0, Vec::len);
            }
            let is_signed = column.kind != ColumnType::Text && distinct > 0;
            let about = about(column.kind, first, second, distinct, values.as_deref());
            described.push(Column { column, values, is_signed, about });
        }
        Ok(Self { table: table.into(), rows, columns: described, dates })
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.name() == name)
    }

    pub fn numbers(&self) -> impl Iterator<Item = &Column> {
        self.columns.iter().filter(|column| column.is_number())
    }

    /// What results can be split by, under the names that the model uses.
    pub fn groupings(&self) -> Vec<(String, &str, Option<Grain>)> {
        let by_value = self.columns.iter().filter(|column| {
            matches!(
                column.column.kind,
                ColumnType::Text | ColumnType::Boolean | ColumnType::Integer
            )
        });
        let mut groupings: Vec<_> =
            by_value.map(|column| (column.name().to_string(), column.name(), None)).collect();
        if let Some(dates) = &self.dates {
            for (word, grain) in [
                ("year", Grain::Year),
                ("quarter", Grain::Quarter),
                ("month", Grain::Month),
                ("week", Grain::Week),
                ("day", Grain::Day),
            ] {
                groupings.push((format!("{word} of {dates}"), dates.as_str(), Some(grain)));
            }
        }
        groupings
    }

    pub fn describe(&self) -> String {
        let mut text =
            format!("The table “{}” has {} rows and these columns:\n", self.table, self.rows);
        let mut length = 0;
        for column in &self.columns {
            text.push_str(&format!("{:?}", column.name()));
            length += column.about.chars().count();
            if length <= MAX_DESCRIPTIONS {
                text.push_str(&format!(": {}", column.about));
            }
            text.push('\n');
        }
        text
    }
}

/// Three expressions: the lowest value or some examples, the highest value, and the number of
/// different texts or of numbers below zero.
fn facts(column: &TableColumn) -> String {
    let name = quote(&column.name);
    match column.kind {
        ColumnType::Text => {
            let value = format!("left(regexp_replace(value, '\\s+', ' ', 'g'), {MAX_LENGTH})");
            format!(
                "array_to_string(list_transform(approx_top_k(nullif({name}, ''), {EXAMPLES}),
                     lambda value: '\"' || {value} || '\"'), ', '),
                 NULL, approx_count_distinct({name})"
            )
        }
        ColumnType::Boolean => "NULL, NULL, 0".into(),
        ColumnType::Integer | ColumnType::Decimal => format!(
            "CAST(min({name}) AS VARCHAR), CAST(max({name}) AS VARCHAR),
             count(*) FILTER ({name} < 0)"
        ),
        ColumnType::Date | ColumnType::Timestamp => {
            format!("CAST(min({name}) AS VARCHAR), CAST(max({name}) AS VARCHAR), 0")
        }
    }
}

/// All values of a column, or nothing if there are too many or too long ones.
fn few_values(
    connection: &Connection,
    table: &str,
    column: &str,
) -> AppResult<Option<Vec<String>>> {
    let name = quote(column);
    let values = connection
        .prepare(&format!(
            "SELECT DISTINCT {name} FROM main.{} WHERE {name} <> '' LIMIT {}",
            quote(table),
            MAX_LISTED + 1
        ))?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let fits = !values.is_empty()
        && values.len() <= MAX_LISTED
        && values.iter().all(|value| value.chars().count() <= MAX_LENGTH);
    Ok(fits.then(|| {
        let mut values = values;
        values.sort();
        values
    }))
}

fn about(
    kind: ColumnType,
    first: Option<String>,
    second: Option<String>,
    count: i64,
    values: Option<&[String]>,
) -> String {
    let range = || match (&first, &second) {
        (Some(low), Some(high)) => format!(", from {low} to {high}"),
        _ => String::new(),
    };
    match kind {
        ColumnType::Text => match (values, first) {
            (Some(values), _) => {
                let values: Vec<_> = values.iter().map(|value| format!("{value:?}")).collect();
                format!("text, one of {}", values.join(", "))
            }
            (None, Some(examples)) if !examples.is_empty() => {
                format!("text, about {count} different values, such as {examples}")
            }
            _ => "text".into(),
        },
        ColumnType::Boolean => "true or false".into(),
        ColumnType::Date => format!("date{}", range()),
        ColumnType::Timestamp => format!("date and time{}", range()),
        ColumnType::Integer | ColumnType::Decimal => {
            let sign = match count {
                0 => "",
                _ => ". Below zero is money paid, above zero is money received",
            };
            format!("number{}{sign}", range())
        }
    }
}
