//! Calculated columns: columns whose values are worked out from others in the same row.
//!
//! The values are stored in the table, so sorting, filters, charts and linked tables treat them like
//! all others. In return, whoever changes a table calls [`sync`] in the same transaction, or
//! [`refresh`] if only values of some columns are different.

use std::collections::{HashMap, HashSet};

use duckdb::Connection;

use super::database::{self, TableColumn, quote};
use super::error::{AppError, AppResult};
use super::formula::{self, Compiled, is_same_column};

/// The formulas of a table by the names of their columns.
pub fn formulas(connection: &Connection, table: &str) -> AppResult<HashMap<String, String>> {
    Ok(connection
        .prepare("SELECT column_name, formula FROM meta.calculated_columns WHERE table_name = ?")?
        .query_map([table], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// Stores the formula of a column that exists already, without working out its values. Call it in a
/// transaction, like everything below.
pub fn save(connection: &Connection, table: &str, column: &str, formula: &str) -> AppResult<()> {
    connection.execute(
        "INSERT INTO meta.calculated_columns VALUES (?, ?, ?)
         ON CONFLICT (table_name, column_name) DO UPDATE SET formula = excluded.formula",
        [table, column, formula],
    )?;
    Ok(())
}

/// Forgets all formulas of a table.
pub fn delete(connection: &Connection, table: &str) -> AppResult<()> {
    connection.execute("DELETE FROM meta.calculated_columns WHERE table_name = ?", [table])?;
    Ok(())
}

pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    let formulas = formulas(connection, from)?;
    delete(connection, from)?;
    formulas.iter().try_for_each(|(column, formula)| save(connection, to, column, formula))
}

/// Renames a column in the formulas that read it, and its own formula follows if it has one.
pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    let formulas = formulas(connection, table)?;
    delete(connection, table)?;
    for (column, formula) in &formulas {
        let formula = formula::rename_columns(formula, |name| {
            if is_same_column(name, from) { to.to_string() } else { name.to_string() }
        })?;
        save(connection, table, if column == from { to } else { column }, &formula)?;
    }
    Ok(())
}

/// Forgets the formula of a column that is about to be deleted. Fails if other formulas read it.
pub fn column_deleted(connection: &Connection, table: &str, column: &str) -> AppResult<()> {
    for (user, formula) in formulas(connection, table)? {
        if user != column && reads(&formula, column)? {
            return Err(AppError::Invalid(format!(
                "The calculated column “{user}” uses “{column}”. Change or delete it first."
            )));
        }
    }
    connection.execute(
        "DELETE FROM meta.calculated_columns WHERE table_name = ? AND column_name = ?",
        [table, column],
    )?;
    Ok(())
}

/// Fails if a column would depend on itself with this formula.
pub fn ensure_no_circle(
    connection: &Connection,
    table: &str,
    column: &str,
    formula: &str,
) -> AppResult<()> {
    let mut formulas = formulas(connection, table)?;
    formulas.insert(column.to_string(), formula.to_string());
    in_order(&formulas).map(drop)
}

/// Works out all calculated columns after rows were added or types changed. A formula that no longer
/// fits its columns is an error, so that the change as a whole does not happen.
pub fn sync(connection: &Connection, table: &str) -> AppResult<()> {
    update(connection, table, None)
}

/// Works out the calculated columns that depend on some columns, including these themselves.
pub fn refresh(connection: &Connection, table: &str, changed: &[&str]) -> AppResult<()> {
    update(connection, table, Some(changed.iter().map(|name| name.to_lowercase()).collect()))
}

fn update(
    connection: &Connection,
    table: &str,
    mut changed: Option<HashSet<String>>,
) -> AppResult<()> {
    let formulas = formulas(connection, table)?;
    for name in in_order(&formulas)? {
        let formula = &formulas[name];
        if let Some(changed) = &mut changed {
            let references = formula::references(formula)?;
            let is_affected = changed.contains(&name.to_lowercase())
                || references.iter().any(|reference| changed.contains(&reference.to_lowercase()));
            if !is_affected {
                continue;
            }
            changed.insert(name.to_lowercase());
        }
        // Read again for each formula, because the one before may have changed a type.
        let columns = database::table_columns(connection, table)?;
        let compiled = formula::compile(formula, table, &columns).map_err(|error| {
            AppError::Invalid(format!(
                "The calculated column “{name}” does not fit any more. {error}"
            ))
        })?;
        store(connection, table, database::find_column(&columns, name)?, &compiled)?;
    }
    Ok(())
}

fn store(
    connection: &Connection,
    table: &str,
    column: &TableColumn,
    Compiled { sql, kind }: &Compiled,
) -> AppResult<()> {
    let (table, name, sql_type) = (quote(table), quote(&column.name), kind.to_sql());
    if column.sql_type != sql_type {
        // The formula cannot be part of this statement, see `convert`.
        connection.execute_batch(&format!(
            "ALTER TABLE main.{table} ALTER COLUMN {name} TYPE {sql_type}
             USING CAST(NULL AS {sql_type})"
        ))?;
    }
    // Most rows usually have the right value already, and rewriting them would take longer.
    connection.execute_batch(&format!(
        "UPDATE main.{table} SET {name} = {sql} WHERE {name} IS DISTINCT FROM {sql}"
    ))?;
    Ok(())
}

/// The calculated columns, each one after those that it reads.
fn in_order(formulas: &HashMap<String, String>) -> AppResult<Vec<&String>> {
    let mut names: Vec<_> = formulas.keys().collect();
    names.sort();
    let mut waiting = names
        .into_iter()
        .map(|name| {
            let references = formula::references(&formulas[name])?;
            let needed: Vec<_> = formulas
                .keys()
                .filter(|other| references.iter().any(|reference| is_same_column(reference, other)))
                .collect();
            Ok((name, needed))
        })
        .collect::<AppResult<Vec<_>>>()?;
    let mut ordered: Vec<&String> = Vec::new();
    while !waiting.is_empty() {
        let (ready, rest): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .partition(|(_, needed)| needed.iter().all(|name| ordered.contains(name)));
        if ready.is_empty() {
            return Err(AppError::Invalid(format!(
                "The formula of “{}” would depend on its own result.",
                rest[0].0
            )));
        }
        ordered.extend(ready.into_iter().map(|(name, _)| name));
        waiting = rest;
    }
    Ok(ordered)
}

fn reads(formula: &str, column: &str) -> AppResult<bool> {
    Ok(formula::references(formula)?.iter().any(|name| is_same_column(name, column)))
}
