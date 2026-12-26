//! Which tables have categories, and in which columns. This lives in core because renaming and
//! deleting tables and columns has to update it.

use duckdb::{Connection, OptionalExt, params};
use serde::Serialize;

use super::charts;
use super::columns::UniqueNames;
use super::database::{self, quote};
use super::error::AppResult;
use super::linked;

/// The names of the columns with the results. Many files already have a column called “Category”.
pub const CATEGORY: &str = "Fidashy category";
pub const SUBCATEGORY: &str = "Fidashy subcategory";
pub const ORIGIN: &str = "Categorized by";

/// The user chose the category of this row.
pub const BY_USER: &str = "You";
/// The user left this row out when others of its kind got a category. It has none, and only the user
/// can change that. Otherwise the next run would ignore what they wanted.
pub const SKIPPED: &str = "Skipped";

/// How the rows of a stored table are categorized.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub table: String,
    pub list_id: String,
    /// The columns that say what a row is about.
    pub identifying: Vec<String>,
    /// More columns that help the AI model, such as the amount.
    pub context: Vec<String>,
    /// The columns to show of similar rows, or none for the identifying ones. The interface gets them
    /// together with these rows.
    #[serde(skip)]
    pub preview: Vec<String>,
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
                    context: Vec::new(),
                    preview: Vec::new(),
                    category: row.get(1)?,
                    subcategory: row.get(2)?,
                    origin: row.get(3)?,
                })
            },
        )
        .optional()?;
    let Some(mut setup) = setup else { return Ok(None) };
    for (name, columns) in [
        ("identifying_columns", &mut setup.identifying),
        ("context_columns", &mut setup.context),
        ("preview_columns", &mut setup.preview),
    ] {
        *columns = connection
            .prepare(&format!(
                "SELECT column_name FROM categories.{name} WHERE table_name = ? ORDER BY position"
            ))?
            .query_map([table], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
    }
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
    for (name, columns) in [
        ("identifying_columns", &setup.identifying),
        ("context_columns", &setup.context),
        ("preview_columns", &setup.preview),
    ] {
        let mut statement =
            connection.prepare(&format!("INSERT INTO categories.{name} VALUES (?, ?, ?)"))?;
        for (position, column) in columns.iter().enumerate() {
            statement.execute(params![setup.table, position, column])?;
        }
    }
    Ok(())
}

/// Forgets how a table is categorized. The list stays, so it can be used again.
pub fn delete(connection: &Connection, table: &str) -> AppResult<()> {
    for name in ["tables", "identifying_columns", "context_columns", "preview_columns"] {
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

/// Follows a column that the setup uses. Results are never renamed.
pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    let Some(mut setup) = find(connection, table)? else { return Ok(()) };
    let Setup { identifying, context, preview, .. } = &mut setup;
    for name in identifying.iter_mut().chain(context).chain(preview) {
        if name == from {
            *name = to.to_string();
        }
    }
    save(connection, &setup)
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
    setup.context.retain(exists);
    setup.preview.retain(exists);
    save(connection, &setup)
}

/// Renames result columns from before they had the name of the app in theirs, and everything that
/// uses them. Linked columns keep the names that the user sees there.
pub fn upgrade_names(connection: &mut Connection) -> AppResult<()> {
    let transaction = connection.transaction()?;
    for mut setup in all(&transaction)? {
        let table = setup.table.clone();
        let mut names = UniqueNames::default();
        for column in database::table_columns(&transaction, &table)? {
            names.claim(&column.name);
        }
        let mut is_changed = false;
        for (column, old, new) in [
            (&mut setup.category, "Category", CATEGORY),
            (&mut setup.subcategory, "Subcategory", SUBCATEGORY),
        ] {
            // A number follows if the table already had a column with that name.
            if column != old && !column.starts_with(&format!("{old}_")) {
                continue;
            }
            let name = names.claim(new);
            transaction.execute_batch(&format!(
                "ALTER TABLE main.{} RENAME COLUMN {} TO {}",
                quote(&table),
                quote(column),
                quote(&name)
            ))?;
            linked::column_renamed(&transaction, &table, column, &name)?;
            charts::column_renamed(&transaction, &table, column, &name)?;
            *column = name;
            is_changed = true;
        }
        if is_changed {
            save(&transaction, &setup)?;
        }
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::database::Database;
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;

    #[test]
    fn older_files_get_the_new_column_names() {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE t AS SELECT 'Metro' AS \"Category\", 'Rent' AS \"Category_2\",
                     'Flat' AS \"Subcategory\", 'You' AS \"Categorized by\";
                 INSERT INTO categories.tables
                 VALUES ('t', 'l', 'Category_2', 'Subcategory', 'Categorized by');
                 INSERT INTO categories.identifying_columns VALUES ('t', 0, 'Category');
                 INSERT INTO dashboards.charts
                 VALUES ('c', 'd', '', 'bar', 't', 'Category_2', NULL, 'count', NULL, 'Subcategory',
                     0, 0, 6, 6, '[{\"column\":\"Category_2\",\"operator\":\"isNotEmpty\"}]',
                     '[]', '[]', NULL, NULL, false, NULL, NULL)",
            )
            .unwrap();
        let link = |name: &str, column: &str| LinkedColumn {
            name: name.into(),
            kind: None,
            links: vec![ColumnLink { table: "t".into(), column: column.into() }],
        };
        let columns = vec![link("shop", "Category"), link("kind", "Category_2")];
        let definition = LinkedTable { sources: vec!["t".into()], columns };
        crate::link::create(&state, "linked", &definition).unwrap();
        drop(state);

        // Opening it again must not change anything more.
        for _ in 0..2 {
            let db = Database::open(&dir.path().join(crate::DATABASE_FILE)).unwrap();
            let reader = db.reader().unwrap();
            let setup = find(&reader, "t").unwrap().unwrap();
            assert_eq!([&setup.category, &setup.subcategory], [CATEGORY, SUBCATEGORY]);
            assert_eq!(setup.identifying, ["Category"]);
            let read =
                |sql: &str| -> String { reader.query_row(sql, [], |row| row.get(0)).unwrap() };
            assert_eq!(read("SELECT shop || '/' || kind FROM linked"), "Metro/Rent");
            assert_eq!(read("SELECT \"Fidashy category\" FROM t"), "Rent");
            let chart =
                read("SELECT concat_ws('/', x_column, category_column) FROM dashboards.charts");
            assert_eq!(chart, "Fidashy category/Fidashy subcategory");
            let filters = read("SELECT filters FROM dashboards.charts");
            assert!(filters.contains("\"Fidashy category\""), "{filters}");
        }
    }
}
