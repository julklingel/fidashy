//! Which tables are in which structure. The rest is in the `structure` feature. This part lives in
//! core because renaming and deleting tables has to update it.

use duckdb::{Connection, OptionalExt, params};
use uuid::Uuid;

use super::database;
use super::error::AppResult;
use super::linked;

/// The structure with everything from before there could be several.
const FIRST_NAME: &str = "Main";

/// Creates the tables for structures. The first time, all tables that exist already go into one
/// structure and stay where they are.
pub fn prepare(connection: &mut Connection) -> AppResult<()> {
    let transaction = connection.transaction()?;
    let is_new: bool = transaction.query_row(
        "SELECT count(*) = 0 FROM duckdb_schemas()
         WHERE database_name = current_database() AND schema_name = 'structures'",
        [],
        |row| row.get(0),
    )?;
    transaction.execute_batch(include_str!("structures.sql"))?;
    if is_new {
        move_existing(&transaction)?;
    }
    transaction.commit()?;
    Ok(())
}

fn move_existing(connection: &Connection) -> AppResult<()> {
    let mut tables = database::stored_tables(connection)?;
    tables.extend(linked::names(connection)?);
    if tables.is_empty() {
        return Ok(());
    }
    let id = Uuid::new_v4().to_string();
    connection.execute("INSERT INTO structures.structures VALUES (?, ?)", [&id, FIRST_NAME])?;
    for table in tables {
        let position: Option<(f64, f64)> = connection
            .query_row(
                "SELECT x, y FROM meta.table_positions WHERE table_name = ?",
                [&table],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (x, y) = position.unzip();
        connection.execute(
            "INSERT INTO structures.tables VALUES (?, ?, ?, ?)",
            params![id, table, x, y],
        )?;
    }
    Ok(())
}

pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    connection
        .execute("UPDATE structures.tables SET table_name = ? WHERE table_name = ?", [to, from])?;
    Ok(())
}

pub fn table_deleted(connection: &Connection, table: &str) -> AppResult<()> {
    connection.execute("DELETE FROM structures.tables WHERE table_name = ?", [table])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::core::database::Database;

    #[test]
    fn existing_tables_move_into_one_structure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(crate::DATABASE_FILE);
        Database::open(&path)
            .unwrap()
            .writer()
            .execute_batch(
                "DROP SCHEMA structures CASCADE;
                 CREATE TABLE app_meta (key TEXT);
                 CREATE TABLE orders (id INTEGER);
                 CREATE TABLE stores (id INTEGER);
                 INSERT INTO meta.table_positions VALUES ('orders', 40, 8.5), ('gone', 1, 1);",
            )
            .unwrap();
        // The second start must not do it again.
        for _ in 0..2 {
            let db = Database::open(&path).unwrap();
            let found: String = db
                .reader()
                .unwrap()
                .query_row(
                    "SELECT string_agg(concat_ws('|', name, table_name, x, y), ', ' ORDER BY table_name)
                     FROM structures.structures JOIN structures.tables ON id = structure_id",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(found, "Main|orders|40.0|8.5, Main|stores");
        }
    }

    #[test]
    fn a_new_database_has_no_structure() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join(crate::DATABASE_FILE)).unwrap();
        let sql = "SELECT count(*) FROM structures.structures";
        let count: u64 = db.reader().unwrap().query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(count, 0);
    }
}
