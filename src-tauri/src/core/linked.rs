//! Linked tables: tables without rows of their own that show the rows of several source tables
//! under common columns.
//!
//! Each one is a view, so it is always up to date and takes no space. The definition in the
//! `meta` schema is the truth, and the view is generated from it. Whoever changes the structure
//! of a table calls [`sync`] in the same transaction, which adapts the definitions and rebuilds
//! the views.

use std::collections::{HashMap, HashSet};

use duckdb::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::columns::ColumnType;
use super::convert::{Format, convert};
use super::database::{self, TableColumn, quote};
use super::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedTable {
    /// The rows appear in this order.
    pub sources: Vec<String>,
    pub columns: Vec<LinkedColumn>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedColumn {
    pub name: String,
    /// Follows the source columns if missing.
    #[serde(rename = "type")]
    pub kind: Option<ColumnType>,
    /// At most one per source. Rows of other sources are empty in this column.
    pub links: Vec<ColumnLink>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnLink {
    pub table: String,
    pub column: String,
}

impl LinkedColumn {
    fn source(&self, table: &str) -> Option<&str> {
        self.links.iter().find(|link| link.table == table).map(|link| link.column.as_str())
    }
}

/// A stored table and the expressions that make up the columns of the table that is being read.
#[derive(Debug, Clone)]
pub struct RowSource {
    pub table: String,
    pub values: Vec<String>,
}

type SourceColumns = HashMap<String, Vec<TableColumn>>;

pub fn find(connection: &Connection, name: &str) -> AppResult<Option<LinkedTable>> {
    id_of(connection, name)?.map(|id| load(connection, &id)).transpose()
}

/// The names of all linked tables.
pub fn names(connection: &Connection) -> AppResult<Vec<String>> {
    strings(connection, "SELECT name FROM meta.linked_tables ORDER BY name", None)
}

/// Where the rows of a table are stored: in itself, or in its sources if it is a linked table.
pub fn row_sources(connection: &Connection, table: &str) -> AppResult<Vec<RowSource>> {
    match find(connection, table)? {
        Some(linked) => {
            let columns = source_columns(connection, &linked.sources)?;
            linked_sources(&linked, &columns)
        }
        None => Ok(vec![RowSource {
            table: table.to_string(),
            values: database::table_columns(connection, table)?
                .iter()
                .map(|column| quote(&column.name))
                .collect(),
        }]),
    }
}

/// Stores the definition and creates or replaces the view. Call it in a transaction.
pub fn save(connection: &Connection, name: &str, linked: &LinkedTable) -> AppResult<()> {
    let columns = source_columns(connection, &linked.sources)?;
    validate(linked, &columns)?;
    let id = match id_of(connection, name)? {
        Some(id) => {
            delete_definition(connection, &id)?;
            id
        }
        None => Uuid::new_v4().to_string(),
    };
    store(connection, &id, name, linked)?;

    let selects = linked_sources(linked, &columns)?
        .iter()
        .map(|source| {
            let values = source
                .values
                .iter()
                .zip(&linked.columns)
                .map(|(value, column)| format!("{value} AS {}", quote(&column.name)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("SELECT {values} FROM main.{}", quote(&source.table))
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    connection
        .execute_batch(&format!("CREATE OR REPLACE VIEW main.{} AS {selects}", quote(name)))?;
    Ok(())
}

/// Deletes the linked table. The sources keep their rows. Call it in a transaction.
pub fn delete(connection: &Connection, name: &str) -> AppResult<()> {
    if let Some(id) = id_of(connection, name)? {
        delete_definition(connection, &id)?;
        connection.execute_batch(&format!("DROP VIEW main.{}", quote(name)))?;
    }
    Ok(())
}

/// Updates the definitions after a linked table or a source got a new name, and rebuilds the
/// views that read from it. Call it in the transaction that renames.
pub fn renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    connection.execute("UPDATE meta.linked_tables SET name = ? WHERE name = ?", [to, from])?;
    connection.execute(
        "UPDATE meta.linked_sources SET table_name = ? WHERE table_name = ?",
        [to, from],
    )?;
    sync(connection, to)
}

/// Updates the links to a column of a source table that got a new name, and rebuilds the views. Call
/// it in the transaction that renames.
pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    for name in names(connection)? {
        let Some(mut linked) = find(connection, &name)? else { continue };
        let links = linked.columns.iter_mut().flat_map(|column| &mut column.links);
        let mut is_changed = false;
        for link in links.filter(|link| link.table == table && link.column == from) {
            link.column = to.to_string();
            is_changed = true;
        }
        if is_changed {
            save(connection, &name, &linked)?;
        }
    }
    Ok(())
}

/// Adapts all linked tables to the current structure of a source table. Links to columns that are
/// gone disappear, and so do linked columns that nothing fills any more. Fails if nothing would be
/// left of a linked table. Call it in the transaction that changes the table.
pub fn sync(connection: &Connection, table: &str) -> AppResult<()> {
    let users = strings(
        connection,
        "SELECT t.name FROM meta.linked_tables t
         JOIN meta.linked_sources s ON s.linked_id = t.id
         WHERE s.table_name = ? ORDER BY t.name",
        Some(table),
    )?;
    if users.is_empty() {
        return Ok(());
    }
    let existing: HashSet<String> = if database::is_stored(connection, table)? {
        database::table_columns(connection, table)?.into_iter().map(|column| column.name).collect()
    } else {
        HashSet::new()
    };
    for name in users {
        let Some(mut linked) = find(connection, &name)? else { continue };
        for column in &mut linked.columns {
            column.links.retain(|link| link.table != table || existing.contains(&link.column));
        }
        without_gaps(&mut linked);
        if linked.columns.is_empty() {
            return Err(AppError::Invalid(format!(
                "Nothing would be left of the linked table “{name}”. Delete it first."
            )));
        }
        save(connection, &name, &linked)?;
    }
    Ok(())
}

/// The linked columns that show a column of a stored table, as pairs of table and column.
pub fn columns_showing(
    connection: &Connection,
    table: &str,
    column: &str,
) -> AppResult<Vec<(String, String)>> {
    let mut found = Vec::new();
    for name in names(connection)? {
        let Some(linked) = find(connection, &name)? else { continue };
        for item in linked.columns {
            if item.source(table) == Some(column) {
                found.push((name.clone(), item.name));
            }
        }
    }
    Ok(found)
}

/// Removes columns without a source, and sources that fill no column.
pub fn without_gaps(linked: &mut LinkedTable) {
    linked.columns.retain(|column| !column.links.is_empty());
    let columns = &linked.columns;
    linked.sources.retain(|table| columns.iter().any(|column| column.source(table).is_some()));
}

fn validate(linked: &LinkedTable, columns: &SourceColumns) -> AppResult<()> {
    let invalid = |message: String| Err(AppError::Invalid(message));
    if linked.columns.is_empty() {
        return invalid("A linked table needs at least one column.".into());
    }
    if columns.len() < linked.sources.len() {
        return invalid("Each source table can only be used once.".into());
    }
    let mut names = HashSet::new();
    for column in &linked.columns {
        let name = &column.name;
        if name.trim().is_empty() {
            return invalid("Every column needs a name.".into());
        }
        // DuckDB ignores case in names.
        if !names.insert(name.to_lowercase()) {
            return invalid(format!("There are two columns named “{name}”."));
        }
        if column.links.is_empty() {
            return invalid(format!("Choose a source column for “{name}”."));
        }
        let mut tables = HashSet::new();
        for link in &column.links {
            if !tables.insert(&link.table) {
                return invalid(format!("“{name}” has two columns from “{}”.", link.table));
            }
            source_column(columns, link)?;
        }
    }
    for table in &linked.sources {
        if linked.columns.iter().all(|column| column.source(table).is_none()) {
            return invalid(format!("No column of “{table}” is used."));
        }
    }
    Ok(())
}

fn linked_sources(linked: &LinkedTable, columns: &SourceColumns) -> AppResult<Vec<RowSource>> {
    let kinds = linked
        .columns
        .iter()
        .map(|column| match column.kind {
            Some(kind) => Ok(kind),
            None => common_kind(column, columns),
        })
        .collect::<AppResult<Vec<_>>>()?;
    linked
        .sources
        .iter()
        .map(|table| {
            let values = linked
                .columns
                .iter()
                .zip(&kinds)
                .map(|(column, &kind)| {
                    let link = column.links.iter().find(|link| link.table == *table);
                    Ok(match link {
                        Some(link) => {
                            convert(source_column(columns, link)?, kind, Format::Standard)
                        }
                        None => format!("CAST(NULL AS {})", kind.to_sql()),
                    })
                })
                .collect::<AppResult<_>>()?;
            Ok(RowSource { table: table.clone(), values })
        })
        .collect()
}

fn common_kind(column: &LinkedColumn, columns: &SourceColumns) -> AppResult<ColumnType> {
    let kinds = column
        .links
        .iter()
        .map(|link| Ok(source_column(columns, link)?.kind))
        .collect::<AppResult<Vec<_>>>()?;
    Ok(kinds.into_iter().reduce(ColumnType::common).unwrap_or(ColumnType::Text))
}

fn source_columns(connection: &Connection, sources: &[String]) -> AppResult<SourceColumns> {
    sources
        .iter()
        .map(|table| {
            // Reading from other linked tables would allow circles.
            if !database::is_stored(connection, table)? {
                return Err(AppError::Invalid(format!("“{table}” cannot be a source table.")));
            }
            Ok((table.clone(), database::table_columns(connection, table)?))
        })
        .collect()
}

fn source_column<'a>(columns: &'a SourceColumns, link: &ColumnLink) -> AppResult<&'a TableColumn> {
    let columns = columns.get(&link.table).ok_or_else(|| {
        AppError::Invalid(format!("“{}” is not one of the source tables.", link.table))
    })?;
    database::find_column(columns, &link.column)
}

fn id_of(connection: &Connection, name: &str) -> AppResult<Option<String>> {
    let sql = "SELECT id FROM meta.linked_tables WHERE name = ?";
    Ok(strings(connection, sql, Some(name))?.pop())
}

fn load(connection: &Connection, id: &str) -> AppResult<LinkedTable> {
    let sources = strings(
        connection,
        "SELECT table_name FROM meta.linked_sources WHERE linked_id = ? ORDER BY position",
        Some(id),
    )?;
    let mut columns = connection
        .prepare(
            "SELECT name, type FROM meta.linked_columns WHERE linked_id = ? ORDER BY position",
        )?
        .query_map([id], |row| {
            let sql_type: Option<String> = row.get(1)?;
            let kind = sql_type.as_deref().map(ColumnType::from_sql);
            Ok(LinkedColumn { name: row.get(0)?, kind, links: Vec::new() })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let links = connection
        .prepare(
            "SELECT l.column_position, s.table_name, l.source_column
             FROM meta.column_links l JOIN meta.linked_sources s
               ON s.linked_id = l.linked_id AND s.position = l.source_position
             WHERE l.linked_id = ? ORDER BY l.column_position, l.source_position",
        )?
        .query_map([id], |row| {
            Ok((row.get::<_, usize>(0)?, ColumnLink { table: row.get(1)?, column: row.get(2)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (position, link) in links {
        if let Some(column) = columns.get_mut(position) {
            column.links.push(link);
        }
    }
    Ok(LinkedTable { sources, columns })
}

fn store(connection: &Connection, id: &str, name: &str, linked: &LinkedTable) -> AppResult<()> {
    connection.execute("INSERT INTO meta.linked_tables VALUES (?, ?)", [id, name])?;
    let mut source = connection.prepare("INSERT INTO meta.linked_sources VALUES (?, ?, ?)")?;
    for (position, table) in linked.sources.iter().enumerate() {
        source.execute(params![id, position, table])?;
    }
    let mut column = connection.prepare("INSERT INTO meta.linked_columns VALUES (?, ?, ?, ?)")?;
    let mut link = connection.prepare("INSERT INTO meta.column_links VALUES (?, ?, ?, ?)")?;
    for (position, item) in linked.columns.iter().enumerate() {
        column.execute(params![id, position, item.name, item.kind.map(ColumnType::to_sql)])?;
        for (source_position, table) in linked.sources.iter().enumerate() {
            if let Some(source_column) = item.source(table) {
                link.execute(params![id, position, source_position, source_column])?;
            }
        }
    }
    Ok(())
}

fn delete_definition(connection: &Connection, id: &str) -> AppResult<()> {
    connection.execute("DELETE FROM meta.linked_tables WHERE id = ?", [id])?;
    for table in ["linked_sources", "linked_columns", "column_links"] {
        connection.execute(&format!("DELETE FROM meta.{table} WHERE linked_id = ?"), [id])?;
    }
    Ok(())
}

fn strings(connection: &Connection, sql: &str, value: Option<&str>) -> AppResult<Vec<String>> {
    Ok(connection
        .prepare(sql)?
        .query_map(duckdb::params_from_iter(value), |row| row.get(0))?
        .collect::<Result<_, _>>()?)
}
