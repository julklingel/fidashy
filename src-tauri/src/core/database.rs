//! The DuckDB database: connections, and moving tables in and out of Polars.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use duckdb::Connection;

use super::categories;
use super::columns::ColumnType;
use super::error::{AppError, AppResult};

/// In-memory schema for temporary results, such as the row order of a sorted table view. It is
/// shared by all connections and never touches the user's database file.
pub const SCRATCH: &str = "scratch";

const MAX_NAME_LENGTH: usize = 120;

#[derive(Debug, Clone)]
pub struct TableColumn {
    pub name: String,
    pub sql_type: String,
    pub kind: ColumnType,
}

impl TableColumn {
    /// Types that survive the trip through Parquet and Polars unchanged. Others travel as text and
    /// are cast back afterwards.
    fn is_portable(&self) -> bool {
        matches!(
            self.sql_type.as_str(),
            "BOOLEAN"
                | "TINYINT"
                | "SMALLINT"
                | "INTEGER"
                | "BIGINT"
                | "FLOAT"
                | "DOUBLE"
                | "VARCHAR"
                | "DATE"
                | "TIMESTAMP"
        )
    }
}

pub struct Database {
    /// Only used to open further connections, so readers never wait for a long write.
    root: Mutex<Connection>,
    /// Writers take turns. Overlapping schema changes would fail with a conflict otherwise.
    writer: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        let root = Connection::open(path)?;
        root.execute_batch(&format!("ATTACH ':memory:' AS {SCRATCH}"))?;
        root.execute_batch(include_str!("schema.sql"))?;
        root.execute_batch(include_str!("dashboards.sql"))?;
        root.execute_batch(include_str!("categories.sql"))?;
        let mut writer = root.try_clone()?;
        // Everything also works with the old names, so this must not keep the app from starting.
        if let Err(error) = categories::upgrade_names(&mut writer) {
            eprintln!("The category columns keep their old names: {error}");
        }
        Ok(Self { root: Mutex::new(root), writer: Mutex::new(writer) })
    }

    pub fn reader(&self) -> AppResult<Connection> {
        Ok(lock(&self.root).try_clone()?)
    }

    pub fn writer(&self) -> MutexGuard<'_, Connection> {
        lock(&self.writer)
    }
}

fn lock(connection: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    // A panicking task rolls back its transaction, so the connection stays usable.
    connection.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

pub fn literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// `read_parquet(...)` for a staged file, usable as a table in SQL.
pub fn parquet_source(path: &Path) -> String {
    format!("read_parquet({})", literal(&path.to_string_lossy()))
}

/// The tables that hold rows, which leaves out linked tables.
pub fn stored_tables(connection: &Connection) -> AppResult<Vec<String>> {
    Ok(connection
        .prepare(
            "SELECT table_name FROM duckdb_tables()
             WHERE database_name = current_database() AND schema_name = 'main'
             ORDER BY lower(table_name)",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?)
}

pub fn is_stored(connection: &Connection, table: &str) -> AppResult<bool> {
    Ok(connection.query_row(
        "SELECT count(*) > 0 FROM duckdb_tables()
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name = ?",
        [table],
        |row| row.get(0),
    )?)
}

/// Checks a name that the user typed and removes spaces around it.
pub fn valid_name(name: &str) -> AppResult<&str> {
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

/// Like `valid_name`, but no table or view may have the name yet. DuckDB ignores case.
pub fn available_name<'a>(connection: &Connection, name: &'a str) -> AppResult<&'a str> {
    let name = valid_name(name)?;
    let taken: bool = connection.query_row(
        "SELECT count(*) > 0 FROM (
             SELECT database_name, schema_name, table_name AS name FROM duckdb_tables()
             UNION ALL SELECT database_name, schema_name, view_name FROM duckdb_views()
         ) WHERE database_name = current_database() AND schema_name = 'main'
             AND lower(name) = lower(?)",
        [name],
        |row| row.get(0),
    )?;
    if taken {
        return Err(AppError::invalid(format!("There is already a table named “{name}”.")));
    }
    Ok(name)
}

pub fn table_columns(connection: &Connection, table: &str) -> AppResult<Vec<TableColumn>> {
    let mut statement = connection.prepare(
        "SELECT column_name, data_type FROM duckdb_columns()
         WHERE database_name = current_database() AND schema_name = 'main' AND table_name = ?
         ORDER BY column_index",
    )?;
    let columns = statement
        .query_map([table], |row| {
            let sql_type: String = row.get(1)?;
            Ok(TableColumn { name: row.get(0)?, kind: ColumnType::from_sql(&sql_type), sql_type })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if columns.is_empty() {
        return Err(AppError::NotFound(format!("The table “{table}” does not exist.")));
    }
    Ok(columns)
}

pub fn find_column<'a>(columns: &'a [TableColumn], name: &str) -> AppResult<&'a TableColumn> {
    columns
        .iter()
        .find(|column| column.name == name)
        .ok_or_else(|| AppError::NotFound(format!("The table has no column “{name}”.")))
}

pub fn row_count(connection: &Connection, table: &str) -> AppResult<u64> {
    let sql = format!("SELECT count(*) FROM main.{}", quote(table));
    Ok(connection.query_row(&sql, [], |row| row.get(0))?)
}

/// Writes columns of a table to a Parquet file for Polars, keeping the row order.
pub fn export(
    connection: &Connection,
    table: &str,
    columns: &[TableColumn],
    path: &Path,
) -> AppResult<()> {
    let selection = columns
        .iter()
        .map(|column| {
            let name = quote(&column.name);
            if column.is_portable() { name } else { format!("CAST({name} AS VARCHAR) AS {name}") }
        })
        .collect::<Vec<_>>()
        .join(", ");
    connection.execute_batch(&format!(
        "COPY (SELECT {selection} FROM main.{}) TO {} (FORMAT parquet, COMPRESSION snappy)",
        quote(table),
        literal(&path.to_string_lossy()),
    ))?;
    Ok(())
}
