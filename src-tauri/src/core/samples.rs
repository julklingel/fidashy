//! Describes the columns of a table in a few words, so that someone who has never seen the table
//! can tell what they hold. The AI model reads this.

use duckdb::Connection;

use super::columns::ColumnType;
use super::database::{TableColumn, quote};
use super::error::AppResult;

/// Values that are shown for a text column. The most common ones say the most.
const VALUES: usize = 8;
/// Longer values are cut.
const MAX_LENGTH: usize = 40;

/// The type of each column with typical values, such as `text, such as "OUT", "IN"`. This reads the
/// table once.
pub fn describe(
    connection: &Connection,
    table: &str,
    columns: &[TableColumn],
) -> AppResult<Vec<String>> {
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let values = columns.iter().map(values).collect::<Vec<_>>().join(", ");
    let sql = format!("SELECT {values} FROM main.{}", quote(table));
    let found: Vec<Option<String>> = connection.query_row(&sql, [], |row| {
        (0..columns.len()).map(|index| row.get(index)).collect::<Result<_, _>>()
    })?;
    Ok(columns
        .iter()
        .zip(found)
        .map(|(column, values)| match values.filter(|values| !values.is_empty()) {
            Some(values) => format!("{}, {values}", describe_type(column.kind)),
            None => describe_type(column.kind).to_string(),
        })
        .collect())
}

fn values(column: &TableColumn) -> String {
    let name = quote(&column.name);
    match column.kind {
        ColumnType::Text => {
            // Line breaks would look like the end of the list.
            let value = format!("left(regexp_replace(value, '\\s+', ' ', 'g'), {MAX_LENGTH})");
            format!(
                "'such as ' || nullif(array_to_string(list_transform(
                     approx_top_k({name}, {VALUES}), lambda value: '\"' || {value} || '\"'), ', '), '')"
            )
        }
        ColumnType::Boolean => "''".into(),
        _ => format!("'from ' || min({name}) || ' to ' || max({name})"),
    }
}

fn describe_type(kind: ColumnType) -> &'static str {
    match kind {
        ColumnType::Text => "text",
        ColumnType::Integer => "whole number",
        ColumnType::Decimal => "decimal number",
        ColumnType::Boolean => "true or false",
        ColumnType::Date => "date",
        ColumnType::Timestamp => "date and time",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{database, testing};

    #[test]
    fn describes_columns_with_typical_values() {
        let (state, _dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE t AS SELECT * FROM (VALUES
                     ('OUT', 1, 2.5::DOUBLE, true, DATE '2024-01-31', NULL::VARCHAR),
                     ('OUT', 7, -1, false, DATE '2023-12-24', NULL),
                     (E'a\\n b' || repeat('x', 50), NULL, NULL, NULL, NULL, NULL)
                 ) v(\"the \"\"way\", n, d, b, day, nothing)",
            )
            .unwrap();
        let connection = state.db.reader().unwrap();
        let columns = database::table_columns(&connection, "t").unwrap();
        let cut = format!("a b{}", "x".repeat(37));
        assert_eq!(
            describe(&connection, "t", &columns).unwrap(),
            [
                format!("text, such as \"OUT\", \"{cut}\"").as_str(),
                "whole number, from 1 to 7",
                "decimal number, from -1.0 to 2.5",
                "true or false",
                "date, from 2023-12-24 to 2024-01-31",
                "text"
            ]
        );
        assert!(describe(&connection, "t", &[]).unwrap().is_empty());
    }
}
