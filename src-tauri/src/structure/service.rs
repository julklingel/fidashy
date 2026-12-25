use duckdb::Connection;

use super::model::{Outcome, TypeChange, TypeCheck};
use crate::core::AppState;
use crate::core::calculated;
use crate::core::categories;
use crate::core::columns::ColumnType;
use crate::core::convert::{Format, changes, convert, has_short_year};
use crate::core::database::{self, TableColumn, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::layout;
use crate::core::linked::{self, LinkedColumn, LinkedTable};

pub fn drop_column(state: &AppState, table: &str, column: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let columns = database::table_columns(&transaction, table)?;
    database::find_column(&columns, column)?;
    if columns.len() == 1 {
        return Err(AppError::invalid("This is the only column. Delete the table instead."));
    }
    if let Some(mut definition) = linked::find(&transaction, table)? {
        definition.columns.retain(|c| c.name != column);
        linked::without_gaps(&mut definition);
        linked::save(&transaction, table, &definition)?;
    } else {
        calculated::column_deleted(&transaction, table, column)?;
        transaction.execute_batch(&format!(
            "ALTER TABLE main.{} DROP COLUMN {}",
            quote(table),
            quote(column)
        ))?;
        linked::sync(&transaction, table)?;
        categories::sync(&transaction, table)?;
    }
    layout::column_deleted(&transaction, table, column)?;
    transaction.commit()?;
    Ok(())
}

pub fn check_type(state: &AppState, change: &TypeChange) -> AppResult<TypeCheck> {
    let connection = state.db.reader()?;
    let Some(kind) = change.kind else {
        // The common type of all sources holds every value.
        return Ok(TypeCheck { values: 0, outcomes: vec![Outcome::default()] });
    };
    let Some(mut definition) = linked::find(&connection, &change.table)? else {
        let column = stored_column(&connection, &change.table, &change.column)?;
        let mut check = TypeCheck { values: 0, outcomes: Vec::new() };
        for &format in Format::all(column.kind, kind) {
            let (values, outcome) = count(&connection, &change.table, &column, kind, format)?;
            check.values = values;
            check.outcomes.push(outcome);
        }
        check.outcomes.sort_by_key(|outcome| outcome.lost);
        return Ok(check);
    };

    let mut total = Outcome::default();
    let mut values = 0;
    for link in &linked_column(&mut definition, &change.column)?.links {
        let column = stored_column(&connection, &link.table, &link.column)?;
        let (filled, outcome) = count(&connection, &link.table, &column, kind, Format::Standard)?;
        values += filled;
        total.lost += outcome.lost;
        total.changed += outcome.changed;
        total.short_years += outcome.short_years;
        total.lost_example = total.lost_example.or(outcome.lost_example);
        total.changed_example = total.changed_example.or(outcome.changed_example);
    }
    Ok(TypeCheck { values, outcomes: vec![total] })
}

pub fn change_type(state: &AppState, change: &TypeChange) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    if let Some(mut definition) = linked::find(&transaction, &change.table)? {
        linked_column(&mut definition, &change.column)?.kind = change.kind;
        linked::save(&transaction, &change.table, &definition)?;
    } else {
        let mut column = stored_column(&transaction, &change.table, &change.column)?;
        let kind = change.kind.ok_or_else(|| AppError::invalid("Choose a type."))?;
        let setup = categories::find(&transaction, &change.table)?;
        if kind != ColumnType::Text && setup.is_some_and(|setup| setup.is_result(&change.column)) {
            return Err(AppError::invalid("Categories are always text."));
        }
        if calculated::formulas(&transaction, &change.table)?.contains_key(&change.column) {
            return Err(AppError::invalid(
                "The type of a calculated column follows from its formula. Change the formula instead.",
            ));
        }
        let table = format!("main.{}", quote(&change.table));
        let name = quote(&column.name);
        if change.format != Format::Standard {
            // `convert` explains why only the standard format can be part of `ALTER TABLE`.
            column = rewrite_as_standard(&transaction, &table, column, kind, change.format)?;
        }
        transaction.execute_batch(&format!(
            "ALTER TABLE {table} ALTER COLUMN {name} TYPE {} USING {}",
            kind.to_sql(),
            convert(&column, kind, Format::Standard),
        ))?;
        calculated::refresh(&transaction, &change.table, &[&change.column])?;
        linked::sync(&transaction, &change.table)?;
    }
    transaction.commit()?;
    Ok(())
}

/// Turns the values into text that is written like `Format::Standard`.
fn rewrite_as_standard(
    connection: &Connection,
    table: &str,
    column: TableColumn,
    kind: ColumnType,
    format: Format,
) -> AppResult<TableColumn> {
    let name = quote(&column.name);
    let text = ColumnType::Text.to_sql();
    if column.sql_type != text {
        connection
            .execute_batch(&format!("ALTER TABLE {table} ALTER COLUMN {name} TYPE {text}"))?;
    }
    let column = TableColumn { sql_type: text.into(), ..column };
    let value = convert(&column, kind, format);
    connection.execute_batch(&format!("UPDATE {table} SET {name} = CAST({value} AS {text})"))?;
    Ok(column)
}

/// Returns the number of values that are not empty, and what would happen to them.
fn count(
    connection: &Connection,
    table: &str,
    column: &TableColumn,
    kind: ColumnType,
    format: Format,
) -> AppResult<(u64, Outcome)> {
    let value = quote(&column.name);
    let converted = convert(column, kind, format);
    let lost = format!("{value} IS NOT NULL AND ({converted}) IS NULL");
    let changed = format!("({converted}) IS NOT NULL AND {}", changes(column, kind, format));
    let short_year =
        format!("({converted}) IS NOT NULL AND {}", has_short_year(column, kind, format));
    let sql = format!(
        "SELECT count({value}),
                count(*) FILTER ({lost}), any_value(CAST({value} AS VARCHAR)) FILTER ({lost}),
                count(*) FILTER ({changed}), any_value(CAST({value} AS VARCHAR)) FILTER ({changed}),
                count(*) FILTER ({short_year})
         FROM main.{}",
        quote(table)
    );
    Ok(connection.query_row(&sql, [], |row| {
        let outcome = Outcome {
            format,
            lost: row.get(1)?,
            lost_example: row.get(2)?,
            changed: row.get(3)?,
            changed_example: row.get(4)?,
            short_years: row.get(5)?,
        };
        Ok((row.get(0)?, outcome))
    })?)
}

fn stored_column(connection: &Connection, table: &str, name: &str) -> AppResult<TableColumn> {
    Ok(database::find_column(&database::table_columns(connection, table)?, name)?.clone())
}

fn linked_column<'a>(
    definition: &'a mut LinkedTable,
    name: &str,
) -> AppResult<&'a mut LinkedColumn> {
    definition
        .columns
        .iter_mut()
        .find(|column| column.name == name)
        .ok_or_else(|| AppError::NotFound(format!("The table has no column “{name}”.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::linked::ColumnLink;
    use crate::core::testing;
    use tempfile::TempDir;

    fn setup(values: &[&str]) -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let values =
            values.iter().map(|v| format!("({}, 1)", database::literal(v))).collect::<Vec<_>>();
        state
            .db
            .writer()
            .execute_batch(&format!(
                "CREATE TABLE t AS SELECT * FROM (VALUES (NULL, 1), {}) v(a, b)",
                values.join(", ")
            ))
            .unwrap();
        (state, dir)
    }

    fn to(kind: ColumnType, format: Format) -> TypeChange {
        TypeChange { table: "t".into(), column: "a".into(), kind: Some(kind), format }
    }

    /// The formats with the number of lost and changed values.
    fn check(state: &AppState, kind: ColumnType) -> Vec<(Format, u64, u64)> {
        let check = check_type(state, &to(kind, Format::Standard)).unwrap();
        check.outcomes.iter().map(|o| (o.format, o.lost, o.changed)).collect()
    }

    fn change(state: &AppState, kind: ColumnType, format: Format) -> Vec<String> {
        change_type(state, &to(kind, format)).unwrap();
        testing::rows(state, "SELECT a::VARCHAR FROM t")
            .into_iter()
            .map(|mut row| row.remove(0).unwrap_or("∅".into()))
            .collect()
    }

    #[test]
    fn reports_values_that_get_lost_or_changed() {
        let (state, _dir) = setup(&["7", "007", "3.7", "many"]);
        let check = check_type(&state, &to(ColumnType::Integer, Format::Standard)).unwrap();
        assert_eq!(check.values, 4);
        let outcome = &check.outcomes[0];
        assert_eq!((outcome.lost, outcome.lost_example.as_deref()), (1, Some("many")));
        assert_eq!((outcome.changed, outcome.changed_example.as_deref()), (2, Some("007")));
        assert_eq!(
            change(&state, ColumnType::Integer, Format::Standard),
            ["∅", "7", "7", "4", "∅"]
        );
        assert_eq!(self::check(&state, ColumnType::Decimal), [(Format::Standard, 0, 0)]);
        assert_eq!(self::check(&state, ColumnType::Boolean), [(Format::Standard, 0, 3)]);
        assert_eq!(self::check(&state, ColumnType::Date), [(Format::Standard, 3, 0)]);
        assert_eq!(change(&state, ColumnType::Text, Format::Standard)[1], "7");
    }

    #[test]
    fn reads_decimal_commas() {
        let (state, _dir) = setup(&["1.234,5", "0,99", "-3"]);
        assert_eq!(
            check(&state, ColumnType::Decimal),
            [(Format::DecimalComma, 0, 0), (Format::Standard, 2, 0)]
        );
        assert_eq!(
            change(&state, ColumnType::Decimal, Format::DecimalComma),
            ["∅", "1234.5", "0.99", "-3.0"]
        );
    }

    #[test]
    fn shows_every_way_to_read_a_date() {
        let (state, _dir) = setup(&["03/04/2024", "05/06/2024 10:30"]);
        assert_eq!(
            check(&state, ColumnType::Date),
            [
                (Format::DayMonthSlashes, 0, 1),
                (Format::MonthDaySlashes, 0, 1),
                (Format::Standard, 2, 0),
                (Format::DayMonthDots, 2, 0),
            ]
        );
        assert_eq!(
            change(&state, ColumnType::Date, Format::MonthDaySlashes),
            ["∅", "2024-03-04", "2024-05-06"]
        );
    }

    #[test]
    fn reads_two_digit_years_and_says_so() {
        for (value, format) in [
            ("14.12.26", Format::DayMonthDots),
            ("14.12.26 00:00", Format::DayMonthDots),
            ("14/12/26", Format::DayMonthSlashes),
            ("12/14/26", Format::MonthDaySlashes),
        ] {
            let (state, _dir) = setup(&[value]);
            let check = check_type(&state, &to(ColumnType::Date, Format::Standard)).unwrap();
            // The other orders do not fit, and neither does the year 14.
            assert_eq!(check.outcomes.iter().filter(|o| o.lost == 0).count(), 1);
            assert_eq!((check.outcomes[0].format, check.outcomes[0].short_years), (format, 1));
            assert_eq!(change(&state, ColumnType::Date, format)[1], "2026-12-14");
        }
        let (state, _dir) = setup(&["01.02.68", "01.02.69", "01.02.2024"]);
        let check = check_type(&state, &to(ColumnType::Date, Format::Standard)).unwrap();
        assert_eq!((check.outcomes[0].lost, check.outcomes[0].short_years), (0, 2));
        assert_eq!(
            change(&state, ColumnType::Date, Format::DayMonthDots),
            ["∅", "2068-02-01", "1969-02-01", "2024-02-01"]
        );
    }

    #[test]
    fn odd_years_and_numbers_are_not_guessed() {
        let (state, _dir) = setup(&["01.02.924", "nan"]);
        assert!(check(&state, ColumnType::Timestamp).iter().all(|&(_, lost, _)| lost == 2));
        assert!(check(&state, ColumnType::Decimal).iter().all(|&(_, lost, _)| lost == 2));
    }

    #[test]
    fn deletes_columns_but_not_the_last_one() {
        let (state, _dir) = setup(&["x"]);
        drop_column(&state, "t", "a").unwrap();
        assert!(matches!(drop_column(&state, "t", "a"), Err(AppError::NotFound(_))));
        assert!(matches!(drop_column(&state, "t", "b"), Err(AppError::Invalid(_))));
    }

    #[test]
    fn the_database_opens_again_after_a_crash() {
        let cases = [
            ("1.234,5", ColumnType::Decimal, Format::DecimalComma),
            ("1234.5", ColumnType::Decimal, Format::Standard),
            ("31.12.2024 10:30", ColumnType::Timestamp, Format::DayMonthDots),
            ("14.12.26", ColumnType::Date, Format::DayMonthDots),
            ("2024-12-31", ColumnType::Date, Format::Standard),
            ("7", ColumnType::Integer, Format::Standard),
        ];
        for (value, kind, format) in cases {
            let (state, dir) = setup(&[value]);
            // Everything so far is safely in the file. What follows is only in the log.
            state.db.writer().execute_batch("CHECKPOINT").unwrap();
            let links = vec![ColumnLink { table: "t".into(), column: "a".into() }];
            let column = LinkedColumn { name: "l".into(), kind: Some(kind), links };
            let definition = LinkedTable { sources: vec!["t".into()], columns: vec![column] };
            crate::link::create(&state, "linked", &definition).unwrap();
            let expected = change(&state, kind, format).remove(1);

            // A crash leaves the files as they are now.
            let copy = dir.path().join("copy");
            std::fs::create_dir(&copy).unwrap();
            for name in [crate::DATABASE_FILE.to_string(), format!("{}.wal", crate::DATABASE_FILE)]
            {
                std::fs::copy(dir.path().join(&name), copy.join(&name)).unwrap();
            }
            let db = database::Database::open(&copy.join(crate::DATABASE_FILE)).unwrap();
            let found: String = db
                .reader()
                .unwrap()
                .query_row("SELECT max(l)::VARCHAR FROM linked", [], |row| row.get(0))
                .unwrap();
            assert_eq!(found, expected);
        }
    }
}
