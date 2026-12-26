//! Structures: which ones exist, the tables in them, and where their cards are.

use duckdb::{Connection, params};
use uuid::Uuid;

use super::model::{Position, Structure, StructureTable, TablePosition};
use crate::core::AppState;
use crate::core::database;
use crate::core::error::{AppError, AppResult};

const MAX_NAME_LENGTH: usize = 120;

pub fn list(state: &AppState) -> AppResult<Vec<Structure>> {
    let connection = state.db.reader()?;
    let structures: Vec<(String, String)> = connection
        .prepare("SELECT id, name FROM structures.structures ORDER BY lower(name)")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    structures
        .into_iter()
        .map(|(id, name)| Ok(Structure { tables: tables_of(&connection, &id)?, id, name }))
        .collect()
}

pub fn create(state: &AppState, name: &str) -> AppResult<Structure> {
    let connection = state.db.writer();
    let id = Uuid::new_v4().to_string();
    let name = available_name(&connection, &id, name)?.to_string();
    connection.execute("INSERT INTO structures.structures VALUES (?, ?)", [&id, &name])?;
    Ok(Structure { id, name, tables: Vec::new() })
}

pub fn rename(state: &AppState, id: &str, name: &str) -> AppResult<()> {
    let connection = state.db.writer();
    let name = available_name(&connection, id, name)?;
    let changed =
        connection.execute("UPDATE structures.structures SET name = ? WHERE id = ?", [name, id])?;
    found(changed)
}

/// Deletes a structure. Its tables stay as they are.
pub fn delete(state: &AppState, id: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    transaction.execute("DELETE FROM structures.tables WHERE structure_id = ?", [id])?;
    transaction.execute("DELETE FROM structures.structures WHERE id = ?", [id])?;
    transaction.commit()?;
    Ok(())
}

/// Adds tables to a structure. Those that are in it already keep their place.
pub fn add_tables(state: &AppState, id: &str, tables: &[String]) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, id)?;
    for table in tables {
        database::table_columns(&transaction, table)?;
        transaction.execute(
            "INSERT INTO structures.tables SELECT $1, $2, NULL, NULL WHERE NOT EXISTS (
                 FROM structures.tables WHERE structure_id = $1 AND table_name = $2
             )",
            [id, table],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

/// Takes a table out of a structure, but does not delete it.
pub fn remove_table(state: &AppState, id: &str, table: &str) -> AppResult<()> {
    state.db.writer().execute(
        "DELETE FROM structures.tables WHERE structure_id = ? AND table_name = ?",
        [id, table],
    )?;
    Ok(())
}

pub fn save_positions(state: &AppState, id: &str, tables: &[TablePosition]) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    {
        let mut statement = transaction.prepare(
            "UPDATE structures.tables SET x = ?, y = ? WHERE structure_id = ? AND table_name = ?",
        )?;
        for TablePosition { table, position } in tables {
            statement.execute(params![position.x, position.y, id, table])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// Forgets all positions in a structure, so the interface arranges the tables itself.
pub fn reset_positions(state: &AppState, id: &str) -> AppResult<()> {
    state
        .db
        .writer()
        .execute("UPDATE structures.tables SET x = NULL, y = NULL WHERE structure_id = ?", [id])?;
    Ok(())
}

fn tables_of(connection: &Connection, id: &str) -> AppResult<Vec<StructureTable>> {
    Ok(connection
        .prepare(
            "SELECT table_name, x, y FROM structures.tables WHERE structure_id = ?
             ORDER BY lower(table_name)",
        )?
        .query_map([id], |row| {
            let (x, y): (Option<f64>, Option<f64>) = (row.get(1)?, row.get(2)?);
            let position = x.zip(y).map(|(x, y)| Position { x, y });
            Ok(StructureTable { table: row.get(0)?, position })
        })?
        .collect::<Result<_, _>>()?)
}

fn found(changed: usize) -> AppResult<()> {
    if changed == 0 {
        return Err(AppError::NotFound("This structure does not exist any more.".into()));
    }
    Ok(())
}

fn ensure_exists(connection: &Connection, id: &str) -> AppResult<()> {
    found(connection.query_row(
        "SELECT count(*) FROM structures.structures WHERE id = ?",
        [id],
        |row| row.get(0),
    )?)
}

/// Checks a name that the user typed. A structure may keep its own name.
fn available_name<'a>(connection: &Connection, id: &str, name: &'a str) -> AppResult<&'a str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Enter a name for the structure."));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AppError::invalid(format!(
            "The name can have at most {MAX_NAME_LENGTH} characters."
        )));
    }
    let taken: bool = connection.query_row(
        "SELECT count(*) > 0 FROM structures.structures WHERE lower(name) = lower(?) AND id != ?",
        [name, id],
        |row| row.get(0),
    )?;
    if taken {
        return Err(AppError::invalid(format!("There is already a structure named “{name}”.")));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{drop_table, rename_table};
    use crate::core::testing;

    fn setup() -> (AppState, tempfile::TempDir) {
        let (state, dir) = testing::state();
        let sql = "CREATE TABLE orders (id INTEGER); CREATE TABLE \"it's\" (id INTEGER);";
        state.db.writer().execute_batch(sql).unwrap();
        (state, dir)
    }

    fn tables(state: &AppState, id: &str) -> Vec<(String, Option<Position>)> {
        let structure = list(state).unwrap().into_iter().find(|s| s.id == id).unwrap();
        structure.tables.into_iter().map(|t| (t.table, t.position)).collect()
    }

    #[test]
    fn structure_lifecycle() {
        let (state, _dir) = setup();
        let sales = create(&state, " Sales ").unwrap();
        create(&state, "costs").unwrap();
        assert!(create(&state, "SALES").is_err());
        assert!(create(&state, " ").is_err());
        assert!(rename(&state, &sales.id, "Costs").is_err());
        rename(&state, &sales.id, "sales").unwrap();
        assert!(matches!(rename(&state, "gone", "x"), Err(AppError::NotFound(_))));
        let names: Vec<_> = list(&state).unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["costs", "sales"]);

        add_tables(&state, &sales.id, &["orders".into()]).unwrap();
        delete(&state, &sales.id).unwrap();
        assert_eq!(list(&state).unwrap().len(), 1);
        let left = testing::rows(&state, "SELECT count(*)::VARCHAR FROM structures.tables");
        assert_eq!(left, [[Some("0".into())]]);
        assert!(add_tables(&state, &sales.id, &["orders".into()]).is_err());
    }

    #[test]
    fn each_structure_has_its_own_tables_and_positions() {
        let (state, _dir) = setup();
        let [a, b] = ["a", "b"].map(|name| create(&state, name).unwrap().id);
        let both = ["orders".to_string(), "it's".to_string()];
        add_tables(&state, &a, &both).unwrap();
        add_tables(&state, &b, &both[..1]).unwrap();
        // Either all tables are added or none.
        assert!(add_tables(&state, &b, &["it's".into(), "nope".into()]).is_err());

        let position = Position { x: 40.0, y: 8.5 };
        save_positions(&state, &a, &[TablePosition { table: "orders".into(), position }]).unwrap();
        add_tables(&state, &a, &both).unwrap();
        assert_eq!(tables(&state, &a), [("it's".into(), None), ("orders".into(), Some(position))]);
        assert_eq!(tables(&state, &b), [("orders".into(), None)]);

        rename_table(&state, "orders", "sales").unwrap();
        assert_eq!(tables(&state, &a)[1], ("sales".into(), Some(position)));
        assert_eq!(tables(&state, &b), [("sales".into(), None)]);
        reset_positions(&state, &a).unwrap();
        assert_eq!(tables(&state, &a)[1], ("sales".into(), None));

        remove_table(&state, &a, "it's").unwrap();
        assert_eq!(tables(&state, &a).len(), 1);
        drop_table(&state, "sales").unwrap();
        assert!(tables(&state, &a).is_empty() && tables(&state, &b).is_empty());
        // Taking a table out has not deleted it.
        add_tables(&state, &b, &["it's".into()]).unwrap();
    }
}
