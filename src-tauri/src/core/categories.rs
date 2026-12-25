//! Which tables have categories, and in which columns. This lives in core because renaming and
//! deleting tables and columns has to update it.

use duckdb::{Connection, OptionalExt, params};
use serde::Serialize;

use super::database;
use super::error::AppResult;

/// How the rows of a stored table are categorized.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub table: String,
    pub list_id: String,
    /// The columns that say what a row is about.
    pub identifying: Vec<String>,
    /// The column with the category of a row. The next two belong to it.
    pub category: String,
    pub subcategory: String,
    /// The column that says who chose the category.
    pub origin: String,
}

impl Setup {
    /// Whether a column holds results. DuckDB ignores case in names, but these are exact copies.
    pub fn is_result(&self, column: &str) -> bool {
        [&self.category, &self.subcategory, &self.origin].contains(&&column.to_string())
    }
}

pub fn find(connection: &Connection, table: &str) -> AppResult<Option<Setup>> {
    let setup = connection
        .query_row(
            "SELECT list_id, category_column, subcategory_column, origin_column
             FROM categories.tables WHERE table_name = ?",
            [table],
            |row| {
                Ok(Setup {
                    table: table.to_string(),
                    list_id: row.get(0)?,
                    identifying: Vec::new(),
                    category: row.get(1)?,
                    subcategory: row.get(2)?,
                    origin: row.get(3)?,
                })
            },
        )
        .optional()?;
    let Some(mut setup) = setup else { return Ok(None) };
    setup.identifying = connection
        .prepare(
            "SELECT column_name FROM categories.identifying_columns
             WHERE table_name = ? ORDER BY position",
        )?
        .query_map([table], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(Some(setup))
}

/// Every table with categories.
pub fn all(connection: &Connection) -> AppResult<Vec<Setup>> {
    let tables = connection
        .prepare("SELECT table_name FROM categories.tables ORDER BY table_name")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let setups =
        tables.iter().map(|table| find(connection, table)).collect::<AppResult<Vec<_>>>()?;
    Ok(setups.into_iter().flatten().collect())
}

/// Stores or replaces a setup. Call it in a transaction, like everything below.
pub fn save(connection: &Connection, setup: &Setup) -> AppResult<()> {
    delete(connection, &setup.table)?;
    connection.execute(
        "INSERT INTO categories.tables VALUES (?, ?, ?, ?, ?)",
        [&setup.table, &setup.list_id, &setup.category, &setup.subcategory, &setup.origin],
    )?;
    let mut statement =
        connection.prepare("INSERT INTO categories.identifying_columns VALUES (?, ?, ?)")?;
    for (position, column) in setup.identifying.iter().enumerate() {
        statement.execute(params![setup.table, position, column])?;
    }
    Ok(())
}

/// Forgets how a table is categorized. The list stays, so it can be used again.
pub fn delete(connection: &Connection, table: &str) -> AppResult<()> {
    for name in ["tables", "identifying_columns"] {
        connection
            .execute(&format!("DELETE FROM categories.{name} WHERE table_name = ?"), [table])?;
    }
    Ok(())
}

pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    if let Some(setup) = find(connection, from)? {
        delete(connection, from)?;
        save(connection, &Setup { table: to.to_string(), ..setup })?;
    }
    Ok(())
}

/// Adapts the setup after columns were deleted. Without one of its results a table no longer has
/// categories, and what is left of them are ordinary columns.
pub fn sync(connection: &Connection, table: &str) -> AppResult<()> {
    let Some(mut setup) = find(connection, table)? else { return Ok(()) };
    let columns = database::table_columns(connection, table)?;
    let exists = |name: &String| columns.iter().any(|column| column.name == *name);
    if ![&setup.category, &setup.subcategory, &setup.origin].into_iter().all(exists) {
        return delete(connection, table);
    }
    setup.identifying.retain(exists);
    save(connection, &setup)
}
