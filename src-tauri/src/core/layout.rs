//! How the table view arranges the columns of a table. This does not change the table itself, and it
//! lives in core because renaming and deleting tables and columns has to update it.

use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use super::error::AppResult;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnPlace {
    pub column: String,
    pub hidden: bool,
}

pub fn find(connection: &Connection, table: &str) -> AppResult<Vec<ColumnPlace>> {
    Ok(connection
        .prepare(
            "SELECT column_name, hidden FROM meta.column_layout WHERE table_name = ?
             ORDER BY position",
        )?
        .query_map([table], |row| Ok(ColumnPlace { column: row.get(0)?, hidden: row.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

/// Replaces the layout. Call it in a transaction, like everything below.
pub fn save(connection: &Connection, table: &str, columns: &[ColumnPlace]) -> AppResult<()> {
    delete(connection, table)?;
    let mut statement = connection.prepare("INSERT INTO meta.column_layout VALUES (?, ?, ?, ?)")?;
    for (position, ColumnPlace { column, hidden }) in columns.iter().enumerate() {
        statement.execute(params![table, position, column, hidden])?;
    }
    Ok(())
}

pub fn delete(connection: &Connection, table: &str) -> AppResult<()> {
    connection.execute("DELETE FROM meta.column_layout WHERE table_name = ?", [table])?;
    Ok(())
}

pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    let columns = find(connection, from)?;
    delete(connection, from)?;
    save(connection, to, &columns)
}

pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    connection.execute(
        "UPDATE meta.column_layout SET column_name = ? WHERE table_name = ? AND column_name = ?",
        [to, table, from],
    )?;
    Ok(())
}

/// Otherwise a new column with the same name could be hidden from the start.
pub fn column_deleted(connection: &Connection, table: &str, column: &str) -> AppResult<()> {
    connection.execute(
        "DELETE FROM meta.column_layout WHERE table_name = ? AND column_name = ?",
        [table, column],
    )?;
    Ok(())
}
