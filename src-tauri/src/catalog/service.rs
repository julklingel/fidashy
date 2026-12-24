use duckdb::Connection;

use super::model::{Column, Table};
use crate::core::AppState;
use crate::core::database::{self, parquet_source, quote};
use crate::core::error::{AppError, AppResult};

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

pub fn create_table(state: &AppState, dataset_id: &str, name: &str) -> AppResult<()> {
    let dataset = state.staging.get(dataset_id)?;
    let connection = state.db.writer();
    let name = available_name(&connection, name)?;
    connection.execute_batch(&format!(
        "CREATE TABLE main.{} AS SELECT * FROM {}",
        quote(name),
        parquet_source(&dataset.path),
    ))?;
    Ok(())
}

pub fn rename_table(state: &AppState, from: &str, to: &str) -> AppResult<()> {
    let connection = state.db.writer();
    if from == to.trim() {
        return Ok(());
    }
    // Changing only upper and lower case keeps the name “taken” by the table itself.
    let to = if from.to_lowercase() == to.trim().to_lowercase() {
        valid_name(to)?
    } else {
        available_name(&connection, to)?
    };
    connection.execute_batch(&format!(
        "ALTER TABLE main.{} RENAME TO {}",
        quote(from),
        quote(to)
    ))?;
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
    use crate::analysis::analyze_file;
    use crate::core::columns::ColumnType;
    use crate::core::testing;

    #[test]
    fn table_lifecycle() {
        let (state, dir) = testing::state();
        let path = testing::write(&dir, "a.csv", "id,day\n2,2024-01-31\n1,\n");
        let dataset = analyze_file(&state, &path, None).unwrap().dataset;

        create_table(&state, &dataset.id, " it's \"odd\" ").unwrap();
        assert!(create_table(&state, &dataset.id, "IT'S \"ODD\"").is_err());
        assert!(create_table(&state, &dataset.id, "  ").is_err());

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
}
