use std::collections::HashMap;

use duckdb::{Connection, params};

use super::model::{Column, NewTable, Position, SavedRows, Table, TablePosition};
use crate::core::AppState;
use crate::core::calculated;
use crate::core::categories;
use crate::core::charts;
use crate::core::database::{self, parquet_source, quote};
use crate::core::duplicates::RowIdentity;
use crate::core::error::AppResult;
use crate::core::frame::{self, column};
use crate::core::layout::{self, ColumnPlace};
use crate::core::linked;

pub fn list_tables(state: &AppState) -> AppResult<Vec<Table>> {
    let connection = state.db.reader()?;
    let mut names = database::stored_tables(&connection)?;
    names.extend(linked::names(&connection)?);
    names.sort_by_key(|name| name.to_lowercase());
    let mut positions = positions(&connection)?;
    names
        .into_iter()
        .map(|name| {
            let mut formulas = calculated::formulas(&connection, &name)?;
            let columns = database::table_columns(&connection, &name)?
                .into_iter()
                .map(|column| Column {
                    formula: formulas.remove(&column.name),
                    name: column.name,
                    kind: column.kind,
                })
                .collect();
            Ok(Table {
                row_count: database::row_count(&connection, &name)?,
                columns,
                layout: layout::find(&connection, &name)?,
                linked: linked::find(&connection, &name)?,
                position: positions.remove(&name),
                name,
            })
        })
        .collect()
}

pub fn create_table(state: &AppState, table: &NewTable) -> AppResult<SavedRows> {
    let dataset = state.staging.get(&table.dataset_id)?;
    let connection = state.db.writer();
    let name = database::available_name(&connection, &table.name)?;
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
        database::valid_name(to)?
    } else {
        database::available_name(&connection, to)?
    };
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, from)?;
    let kind = if linked::find(&transaction, from)?.is_some() { "VIEW" } else { "TABLE" };
    transaction.execute_batch(&format!(
        "ALTER {kind} main.{} RENAME TO {}",
        quote(from),
        quote(to)
    ))?;
    linked::renamed(&transaction, from, to)?;
    transaction.execute(
        "UPDATE meta.table_positions SET table_name = ? WHERE table_name = ?",
        [to, from],
    )?;
    charts::table_renamed(&transaction, from, to)?;
    categories::table_renamed(&transaction, from, to)?;
    calculated::table_renamed(&transaction, from, to)?;
    layout::table_renamed(&transaction, from, to)?;
    transaction.commit()?;
    Ok(())
}

/// Deletes a table. Linked tables lose the rows and columns that came from it.
pub fn drop_table(state: &AppState, name: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, name)?;
    if linked::find(&transaction, name)?.is_some() {
        linked::delete(&transaction, name)?;
    } else {
        transaction.execute_batch(&format!("DROP TABLE main.{}", quote(name)))?;
        linked::sync(&transaction, name)?;
        categories::delete(&transaction, name)?;
        calculated::delete(&transaction, name)?;
    }
    layout::delete(&transaction, name)?;
    transaction.execute("DELETE FROM meta.table_positions WHERE table_name = ?", [name])?;
    transaction.commit()?;
    Ok(())
}

/// Remembers where tables are in the structure view.
pub fn save_positions(state: &AppState, tables: &[TablePosition]) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    {
        let mut statement = transaction.prepare(
            "INSERT INTO meta.table_positions VALUES (?, ?, ?)
             ON CONFLICT (table_name) DO UPDATE SET x = excluded.x, y = excluded.y",
        )?;
        for TablePosition { table, position } in tables {
            statement.execute(params![table, position.x, position.y])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// Forgets all positions, so the interface arranges the tables itself.
pub fn reset_positions(state: &AppState) -> AppResult<()> {
    state.db.writer().execute_batch("DELETE FROM meta.table_positions")?;
    Ok(())
}

/// Remembers the order of the columns in the table view, and which ones are hidden.
pub fn save_layout(state: &AppState, table: &str, columns: &[ColumnPlace]) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, table)?;
    layout::save(&transaction, table, columns)?;
    transaction.commit()?;
    Ok(())
}

/// DuckDB would also accept another case, but definitions refer to tables by their exact name.
fn ensure_exists(connection: &Connection, name: &str) -> AppResult<()> {
    database::table_columns(connection, name).map(drop)
}

fn positions(connection: &Connection) -> AppResult<HashMap<String, Position>> {
    Ok(connection
        .prepare("SELECT table_name, x, y FROM meta.table_positions")?
        .query_map([], |row| Ok((row.get(0)?, Position { x: row.get(1)?, y: row.get(2)? })))?
        .collect::<Result<_, _>>()?)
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
        let position = Position { x: 40.0, y: 8.5 };
        for x in [0.0, position.x] {
            let position = Position { x, ..position };
            save_positions(&state, &[TablePosition { table: "Orders".into(), position }]).unwrap();
        }
        rename_table(&state, "Orders", "orders").unwrap();
        assert_eq!(list_tables(&state).unwrap()[0].position, Some(position));
        assert_eq!(
            testing::rows(&state, "SELECT id::VARCHAR, day::VARCHAR FROM orders"),
            [[Some("2".into()), Some("2024-01-31".into())], [Some("1".into()), None]]
        );

        drop_table(&state, "orders").unwrap();
        assert!(list_tables(&state).unwrap().is_empty());
        assert!(positions(&state.db.reader().unwrap()).unwrap().is_empty());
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
