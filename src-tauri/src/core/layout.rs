//! How the columns of a table are arranged on screen. This does not change the table itself, and it
//! lives in core because renaming and deleting tables and columns has to update it.

use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};

use super::error::AppResult;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnPlace {
    pub column: String,
    pub hidden: bool,
}

/// Where the columns are shown. Each place has an arrangement of its own.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Table,
    /// The windows with the rows behind a point of a chart.
    Rows,
}

impl Place {
    const ALL: [Self; 2] = [Self::Table, Self::Rows];

    fn store(self) -> &'static str {
        match self {
            Self::Table => "meta.column_layout",
            Self::Rows => "meta.rows_layout",
        }
    }
}

/// Empty until the user has arranged the columns there.
pub fn find(connection: &Connection, table: &str, place: Place) -> AppResult<Vec<ColumnPlace>> {
    Ok(connection
        .prepare(&format!(
            "SELECT column_name, hidden FROM {} WHERE table_name = ? ORDER BY position",
            place.store()
        ))?
        .query_map([table], |row| Ok(ColumnPlace { column: row.get(0)?, hidden: row.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

/// Replaces the layout. Call it in a transaction, like everything below.
pub fn save(
    connection: &Connection,
    table: &str,
    place: Place,
    columns: &[ColumnPlace],
) -> AppResult<()> {
    let store = place.store();
    connection.execute(&format!("DELETE FROM {store} WHERE table_name = ?"), [table])?;
    let mut statement = connection.prepare(&format!("INSERT INTO {store} VALUES (?, ?, ?, ?)"))?;
    for (position, ColumnPlace { column, hidden }) in columns.iter().enumerate() {
        statement.execute(params![table, position, column, hidden])?;
    }
    Ok(())
}

pub fn delete(connection: &Connection, table: &str) -> AppResult<()> {
    for place in Place::ALL {
        save(connection, table, place, &[])?;
    }
    Ok(())
}

pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    for place in Place::ALL {
        let columns = find(connection, from, place)?;
        save(connection, from, place, &[])?;
        save(connection, to, place, &columns)?;
    }
    Ok(())
}

pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    for place in Place::ALL {
        connection.execute(
            &format!(
                "UPDATE {} SET column_name = ? WHERE table_name = ? AND column_name = ?",
                place.store()
            ),
            [to, table, from],
        )?;
    }
    Ok(())
}

/// Otherwise a new column with the same name could be hidden from the start.
pub fn column_deleted(connection: &Connection, table: &str, column: &str) -> AppResult<()> {
    for place in Place::ALL {
        connection.execute(
            &format!("DELETE FROM {} WHERE table_name = ? AND column_name = ?", place.store()),
            [table, column],
        )?;
    }
    Ok(())
}
