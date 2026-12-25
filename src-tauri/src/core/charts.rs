//! What a chart shows. This lives in core because dashboards store it, `chart` reads its data, and
//! renaming a table has to update it.

use std::collections::HashMap;

use duckdb::Connection;
use serde::{Deserialize, Serialize};

use super::database::literal;
use super::error::{AppError, AppResult};
use super::filters::{Filter, Operator};

/// Connects a chart with the columns of a table. Names are kept as they are in the table, so a
/// chart finds its table again when it is deleted and imported anew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSpec {
    pub kind: ChartKind,
    pub table: String,
    /// Column of the x axis, or of the slices of a pie.
    pub x: String,
    /// How finely dates on the x axis are grouped. Fits the data if missing.
    pub grain: Option<Grain>,
    pub aggregate: Aggregate,
    /// Column that is aggregated. Only counting rows works without one.
    pub y: Option<String>,
    /// Column that splits each x value, into the parts of a stacked bar or into several lines.
    pub category: Option<String>,
    /// The chart only uses rows that fit all of them.
    #[serde(default)]
    pub filters: Vec<Filter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    Bar,
    Line,
    Pie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Aggregate {
    /// Number of rows.
    Count,
    Sum,
    Average,
    Min,
    Max,
}

/// From fine to coarse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Grain {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Quarter,
    Year,
    Decade,
    Century,
}

/// Keeps charts and dashboard filters connected to a table that got another name. Call it in the same transaction.
pub fn table_renamed(connection: &Connection, from: &str, to: &str) -> AppResult<()> {
    connection
        .execute("UPDATE dashboards.charts SET table_name = ? WHERE table_name = ?", [to, from])?;
    // A deleted table may have left filters under the new name.
    connection.execute("DELETE FROM dashboards.table_filters WHERE table_name = ?", [to])?;
    connection.execute(
        "UPDATE dashboards.table_filters SET table_name = ? WHERE table_name = ?",
        [to, from],
    )?;
    Ok(())
}

/// Keeps charts and filters connected to a column that got another name. Call it in the same
/// transaction.
pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    for role in ["x_column", "y_column", "category_column"] {
        connection.execute(
            &format!("UPDATE dashboards.charts SET {role} = ? WHERE table_name = ? AND {role} = ?"),
            [to, table, from],
        )?;
    }
    change_filters(connection, table, |filter| {
        let is_affected = filter.column == from;
        if is_affected {
            filter.column = to.to_string();
        }
        is_affected
    })
}

/// Keeps filters working after values of a column got other names. `names` leads from the old names
/// to the new ones. Call it in the transaction that changes the values.
pub fn values_renamed(
    connection: &Connection,
    table: &str,
    column: &str,
    names: &HashMap<String, String>,
) -> AppResult<()> {
    change_filters(connection, table, |filter| {
        let mut is_changed = false;
        if filter.column == column
            && matches!(filter.operator, Operator::Equals | Operator::NotEquals)
        {
            for value in &mut filter.values {
                if let Some(name) = names.get(value) {
                    value.clone_from(name);
                    is_changed = true;
                }
            }
        }
        is_changed
    })
}

/// Changes the saved filters of a table. `change` returns whether it did something.
fn change_filters(
    connection: &Connection,
    table: &str,
    change: impl Fn(&mut Filter) -> bool,
) -> AppResult<()> {
    for owner in ["charts", "table_filters"] {
        let saved = connection
            .prepare(&format!(
                "SELECT DISTINCT filters FROM dashboards.{owner} WHERE table_name = ?"
            ))?
            .query_map([table], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        // All changes are known before the first one is made, so that none is applied twice.
        let mut changes = Vec::new();
        for before in saved {
            let Ok(mut filters) = serde_json::from_str::<Vec<Filter>>(&before) else { continue };
            let mut is_changed = false;
            for filter in &mut filters {
                is_changed |= change(filter);
            }
            if is_changed {
                let after = serde_json::to_string(&filters)
                    .map_err(|error| AppError::Internal(error.to_string()))?;
                changes.push(format!("({}, {})", literal(&before), literal(&after)));
            }
        }
        if !changes.is_empty() {
            connection.execute(
                &format!(
                    "UPDATE dashboards.{owner} SET filters = after
                     FROM (VALUES {}) changes(before, after)
                     WHERE table_name = ? AND filters = before",
                    changes.join(", ")
                ),
                [table],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::database::Database;
    use crate::core::testing;

    #[test]
    fn charts_follow_a_renamed_table() {
        let (state, _dir) = testing::state();
        let connection = state.db.writer();
        for table in ["orders", "stores"] {
            connection
                .execute(
                    "INSERT INTO dashboards.charts
                     VALUES (?, 'd', '', 'bar', ?, 'x', NULL, 'count', NULL, NULL, 0, 0, 6, 6, '[]')",
                    [table, table],
                )
                .unwrap();
        }
        connection
            .execute_batch(
                "INSERT INTO dashboards.table_filters
                 VALUES ('d', 'orders', 'new'), ('d', 'Bestellungen', 'old'), ('d', 'stores', '')",
            )
            .unwrap();
        table_renamed(&connection, "orders", "Bestellungen").unwrap();
        assert_eq!(
            testing::rows(
                &state,
                "SELECT table_name, filters FROM dashboards.table_filters ORDER BY table_name"
            ),
            [["Bestellungen", "new"], ["stores", ""]].map(|row| row.map(|v| Some(v.to_string())))
        );
        assert_eq!(
            testing::rows(&state, "SELECT table_name FROM dashboards.charts ORDER BY id"),
            [[Some("Bestellungen".into())], [Some("stores".into())]]
        );
    }

    #[test]
    fn opens_charts_from_before_there_were_filters() {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "ALTER TABLE dashboards.charts DROP COLUMN filters;
                 INSERT INTO dashboards.charts
                 VALUES ('c', 'd', '', 'bar', 't', 'x', NULL, 'count', NULL, NULL, 0, 0, 6, 6)",
            )
            .unwrap();
        drop(state);
        let path = dir.path().join(crate::DATABASE_FILE);
        let filters = |database: &Database| -> String {
            let sql = "SELECT filters FROM dashboards.charts";
            database.reader().unwrap().query_row(sql, [], |row| row.get(0)).unwrap()
        };
        assert_eq!(filters(&Database::open(&path).unwrap()), "[]");
        assert_eq!(filters(&Database::open(&path).unwrap()), "[]");
    }
}
