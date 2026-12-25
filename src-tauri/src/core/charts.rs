//! What a chart shows. This lives in core because dashboards store it, `chart` reads its data, and
//! renaming a table has to update it.

use duckdb::Connection;
use serde::{Deserialize, Serialize};

use super::error::AppResult;
use super::filters::Filter;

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
