//! What a chart shows. This lives in core because dashboards store it, `chart` reads its data, and
//! renaming a table has to update it.

use std::collections::HashMap;

use duckdb::Connection;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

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
    /// Column of the x axis, of the slices of a pie, or of the rows of a matrix. Empty for tables,
    /// and for cards that combine all rows at once.
    pub x: String,
    /// How finely dates on the x axis are grouped. Fits the data if missing.
    pub grain: Option<Grain>,
    pub aggregate: Aggregate,
    /// Column that is aggregated. Only counting rows works without one.
    pub y: Option<String>,
    /// Column that splits each x value, into the parts of a stacked bar or into several lines, or the columns of a
    /// matrix.
    pub category: Option<String>,
    /// Column that splits each row of a matrix into further rows, which open below it. Can be the
    /// same as `x` to split years into months.
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub detail_grain: Option<Grain>,
    /// How finely dates are grouped in the columns of a matrix. Fits the data if missing.
    #[serde(default)]
    pub category_grain: Option<Grain>,
    /// How a card combines the values that `aggregate` gives for each x value, like the average of
    /// the totals per month.
    #[serde(default)]
    pub across: Option<Aggregate>,
    /// Whether a matrix ends with totals.
    #[serde(default)]
    pub totals: bool,
    /// The chart only uses rows that fit all of them.
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// What a table shows, in this order.
    #[serde(default)]
    pub columns: Vec<ShownColumn>,
    /// The rows at the end of a table.
    #[serde(default)]
    pub summaries: Vec<Aggregate>,
}

/// A column of a table on a dashboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownColumn {
    pub name: String,
    /// Whether the rows at the end have a value for it. Adding up ids makes no sense.
    pub summarized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    Bar,
    HorizontalBar,
    Line,
    Area,
    Pie,
    /// A ring for each x value.
    Radial,
    /// A single number.
    Card,
    /// The rows themselves, with summaries at the end.
    Table,
    /// A value for each pair of an x value and a category.
    Matrix,
    /// Answers questions about the table. Only the table is of use for it.
    Chat,
}

impl ChartKind {
    /// Slices and rings have no axis, and each has a color of its own.
    pub fn is_round(self) -> bool {
        matches!(self, Self::Pie | Self::Radial)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Aggregate {
    /// Number of rows.
    Count,
    Sum,
    Average,
    /// Only for cards, tables and matrices, because groups cannot be combined into one.
    Median,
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
    for choices in ["table_filters", "date_columns"] {
        // A deleted table may have left some under the new name.
        connection
            .execute(&format!("DELETE FROM dashboards.{choices} WHERE table_name = ?"), [to])?;
        connection.execute(
            &format!("UPDATE dashboards.{choices} SET table_name = ? WHERE table_name = ?"),
            [to, from],
        )?;
    }
    Ok(())
}

/// Keeps charts and filters connected to a column that got another name. Call it in the same
/// transaction.
pub fn column_renamed(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    for role in ["x_column", "y_column", "category_column", "detail_column"] {
        connection.execute(
            &format!("UPDATE dashboards.charts SET {role} = ? WHERE table_name = ? AND {role} = ?"),
            [to, table, from],
        )?;
    }
    connection.execute(
        "UPDATE dashboards.date_columns SET column_name = ?
         WHERE table_name = ? AND column_name = ?",
        [to, table, from],
    )?;
    change_saved(connection, "charts", "columns", table, |column: &mut ShownColumn| {
        rename(&mut column.name, from, to)
    })?;
    change_filters(connection, table, |filter| rename(&mut filter.column, from, to))
}

/// Returns whether it was the name in question.
fn rename(name: &mut String, from: &str, to: &str) -> bool {
    let is_affected = name == from;
    if is_affected {
        *name = to.to_string();
    }
    is_affected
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
        change_saved(connection, owner, "filters", table, &change)?;
    }
    Ok(())
}

/// Changes the items of a list that is stored as JSON in the field `field` of `owner`.
fn change_saved<T: Serialize + DeserializeOwned>(
    connection: &Connection,
    owner: &str,
    field: &str,
    table: &str,
    change: impl Fn(&mut T) -> bool,
) -> AppResult<()> {
    let saved = connection
        .prepare(&format!("SELECT DISTINCT {field} FROM dashboards.{owner} WHERE table_name = ?"))?
        .query_map([table], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    // All changes are known before the first one is made, so that none is applied twice.
    let mut changes = Vec::new();
    for before in saved {
        let Ok(mut items) = serde_json::from_str::<Vec<T>>(&before) else { continue };
        let mut is_changed = false;
        for item in &mut items {
            is_changed |= change(item);
        }
        if is_changed {
            let after = serde_json::to_string(&items)
                .map_err(|error| AppError::Internal(error.to_string()))?;
            changes.push(format!("({}, {})", literal(&before), literal(&after)));
        }
    }
    if !changes.is_empty() {
        connection.execute(
            &format!(
                "UPDATE dashboards.{owner} SET {field} = after
                 FROM (VALUES {}) changes(before, after)
                 WHERE table_name = ? AND {field} = before",
                changes.join(", ")
            ),
            [table],
        )?;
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
                     VALUES (?, 'd', '', 'bar', ?, 'x', NULL, 'count', NULL, NULL, 0, 0, 6, 6, '[]',
                         '[]', '[]', NULL, NULL, false, NULL, NULL)",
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
    fn tables_follow_a_renamed_column() {
        let (state, _dir) = testing::state();
        let connection = state.db.writer();
        connection
            .execute_batch(
                r#"INSERT INTO dashboards.charts
                   SELECT name, 'd', '', 'table', name, '', NULL, 'count', NULL, NULL, 0, 0, 6, 6,
                       '[]', '[{"name":"a","summarized":true},{"name":"b","summarized":false}]', '[]',
                       NULL, NULL, false, 'a', NULL
                   FROM (VALUES ('orders'), ('stores')) tables(name)"#,
            )
            .unwrap();
        connection
            .execute_batch("INSERT INTO dashboards.date_columns VALUES ('d', 'orders', 'a')")
            .unwrap();
        column_renamed(&connection, "orders", "a", "it's").unwrap();
        assert_eq!(
            testing::rows(&state, "SELECT column_name FROM dashboards.date_columns"),
            [[Some("it's".into())]]
        );
        assert_eq!(
            testing::rows(&state, "SELECT detail_column FROM dashboards.charts ORDER BY id"),
            [[Some("it's".into())], [Some("a".into())]]
        );
        assert_eq!(
            testing::rows(&state, "SELECT columns FROM dashboards.charts ORDER BY id"),
            [
                r#"[{"name":"it's","summarized":true},{"name":"b","summarized":false}]"#,
                r#"[{"name":"a","summarized":true},{"name":"b","summarized":false}]"#
            ]
            .map(|columns| [Some(columns.to_string())])
        );
    }

    #[test]
    fn opens_charts_from_before_there_were_filters_and_tables() {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "ALTER TABLE dashboards.charts DROP COLUMN filters;
                 ALTER TABLE dashboards.charts DROP COLUMN columns;
                 ALTER TABLE dashboards.charts DROP COLUMN summaries;
                 ALTER TABLE dashboards.charts DROP COLUMN category_grain;
                 ALTER TABLE dashboards.charts DROP COLUMN across;
                 ALTER TABLE dashboards.charts DROP COLUMN totals;
                 ALTER TABLE dashboards.charts DROP COLUMN detail_column;
                 ALTER TABLE dashboards.charts DROP COLUMN detail_grain;
                 INSERT INTO dashboards.charts
                 VALUES ('c', 'd', '', 'bar', 't', 'x', NULL, 'count', NULL, NULL, 0, 0, 6, 6)",
            )
            .unwrap();
        drop(state);
        let path = dir.path().join(crate::DATABASE_FILE);
        let added = |database: &Database| -> String {
            let sql = "SELECT filters || columns || summaries || totals FROM dashboards.charts";
            database.reader().unwrap().query_row(sql, [], |row| row.get(0)).unwrap()
        };
        assert_eq!(added(&Database::open(&path).unwrap()), "[][][]false");
        assert_eq!(added(&Database::open(&path).unwrap()), "[][][]false");
    }
}
