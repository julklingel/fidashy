use duckdb::Connection;

use super::model::{Column, NewTable, SavedRows, Table};
use crate::core::AppState;
use crate::core::charts;
use crate::core::database::{self, parquet_source, quote};
use crate::core::duplicates::RowIdentity;
use crate::core::error::{AppError, AppResult};
use crate::core::frame::{self, column};

const MAX_NAME_LENGTH: usize = 120;

pub fn list_tables(state: &AppState) -> AppResult<Vec<Table>> {
    let connection = state.db.reader()?;
    let names = connection
        .prepare(
            "SELECT table_name FROM duckdb_tables()
             WHERE database_name = current_database() AND schema_name = 'main'
             ORDER BY lower(table_name)",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    names
        .into_iter()
        .map(|name| {
            let columns = database::table_columns(&connection, &name)?
                .into_iter()
                .map(|column| Column { name: column.name, kind: column.kind })
                .collect();
            Ok(Table { row_count: database::row_count(&connection, &name)?, columns, name })
        })
        .collect()
}

pub fn create_table(state: &AppState, table: &NewTable) -> AppResult<SavedRows> {
    let dataset = state.staging.get(&table.dataset_id)?;
    let connection = state.db.writer();
    let name = available_name(&connection, &table.name)?;
    let distinct = state.staging.temp_file("parquet");
    let source = if table.only_new {
        let identity = RowIdentity::of(&dataset, table.compare.as_deref())?;
        let columns: Vec<_> = dataset.columns.iter().map(|c| column(&c.name)).collect();
        let marked = identity.mark(frame::scan(&dataset.path)?);
        frame::sink(identity.distinct(marked).select(columns), &distinct)?;
        &*distinct
    } else {
        &dataset.path
    };
    connection.execute_batch(&format!(
        "CREATE TABLE main.{} AS SELECT * FROM {}",
        quote(name),
        parquet_source(source),
    ))?;
    let rows_added = database::row_count(&connection, name)?;
    Ok(SavedRows { rows_added, rows_skipped: dataset.row_count - rows_added })
}

pub fn rename_table(state: &AppState, from: &str, to: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    if from == to.trim() {
        return Ok(());
    }
    // Changing only upper and lower case keeps the name “taken” by the table itself.
    let to = if from.to_lowercase() == to.trim().to_lowercase() {
        valid_name(to)?
    } else {
        available_name(&connection, to)?
    };
    let transaction = connection.transaction()?;
    transaction.execute_batch(&format!(
        "ALTER TABLE main.{} RENAME TO {}",
        quote(from),
        quote(to)
    ))?;
    charts::table_renamed(&transaction, from, to)?;
    transaction.commit()?;
    Ok(())
}

pub fn drop_table(state: &AppState, name: &str) -> AppResult<()> {
    state.db.writer().execute_batch(&format!("DROP TABLE main.{}", quote(name)))?;
    Ok(())
}

fn valid_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Enter a name for the table."));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AppError::invalid(format!(
            "The name can have at most {MAX_NAME_LENGTH} characters."
        )));
    }
    Ok(name)
}

fn available_name<'a>(connection: &Connection, name: &'a str) -> AppResult<&'a str> {
    let name = valid_name(name)?;
    if database::table_exists(connection, name)? {
        return Err(AppError::invalid(format!("There is already a table named “{name}”.")));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{analyze_file, check_duplicates};
    use crate::core::columns::ColumnType;
    use crate::core::testing;

    #[test]
    fn table_lifecycle() {
        let (state, dir) = testing::state();
        let path = testing::write(&dir, "a.csv", "id,day\n2,2024-01-31\n1,\n");
        let dataset = analyze_file(&state, &path, None).unwrap().dataset;

        create_table(&state, &NewTable::all(&dataset.id, " it's \"odd\" ")).unwrap();
        assert!(create_table(&state, &NewTable::all(&dataset.id, "IT'S \"ODD\"")).is_err());
        assert!(create_table(&state, &NewTable::all(&dataset.id, "  ")).is_err());

        let tables = list_tables(&state).unwrap();
        assert_eq!(tables[0].name, "it's \"odd\"");
        assert_eq!(tables[0].row_count, 2);
        assert_eq!(tables[0].columns[1].kind, ColumnType::Date);

        rename_table(&state, "it's \"odd\"", "Orders").unwrap();
        rename_table(&state, "Orders", "orders").unwrap();
        assert_eq!(
            testing::rows(&state, "SELECT id::VARCHAR, day::VARCHAR FROM orders"),
            [[Some("2".into()), Some("2024-01-31".into())], [Some("1".into()), None]]
        );

        drop_table(&state, "orders").unwrap();
        assert!(list_tables(&state).unwrap().is_empty());
    }

    #[test]
    fn creates_a_table_without_duplicates() {
        let (state, dir) = testing::state();
        // One full repeat, one with another city, and two rows without an id.
        let content = "id,city\n2,Rome\n1,\n2,Rome\n,Oslo\n1,Bonn\n1,\n,Oslo\n";
        let path = testing::write(&dir, "a.csv", content);
        let dataset = analyze_file(&state, &path, None).unwrap().dataset;
        let save = |name: &str, compare: Option<Vec<String>>| {
            let check = check_duplicates(&state, &dataset.id, compare.as_deref()).unwrap();
            let table = NewTable { only_new: true, compare, ..NewTable::all(&dataset.id, name) };
            let saved = create_table(&state, &table).unwrap();
            assert_eq!(
                (saved.rows_added, saved.rows_skipped),
                (check.new_rows, check.repeated_in_dataset)
            );
            testing::rows(&state, &format!("SELECT concat_ws('|', id, city) FROM {name}"))
                .into_iter()
                .map(|row| row[0].clone().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(save("whole", None), ["2|Rome", "1", "Oslo", "1|Bonn"]);
        // Rows without an id cannot be recognized, so both of them stay.
        assert_eq!(save("by_id", Some(vec!["id".into()])), ["2|Rome", "1", "Oslo", "Oslo"]);

        let unknown = [String::from("nope")];
        assert!(check_duplicates(&state, &dataset.id, Some(&unknown)).is_err());
        assert!(check_duplicates(&state, &dataset.id, Some(&[])).is_err());
    }
}
