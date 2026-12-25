use duckdb::Connection;

use super::model::*;
use crate::core::AppState;
use crate::core::calculated;
use crate::core::categories::{self, Setup};
use crate::core::database::{self, TableColumn, literal, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::linked;

/// Sets of duplicates that are shown as examples.
const MAX_SETS: usize = 5;
/// Rows that are shown of each set.
const MAX_ROWS: usize = 4;

pub fn find(state: &AppState, plan: &DuplicatesPlan) -> AppResult<DuplicateRows> {
    let connection = state.db.reader()?;
    let duplicates = Duplicates::new(&connection, plan)?;
    Ok(DuplicateRows {
        rows: database::row_count(&connection, &plan.table)?,
        removed: duplicates.count(&connection)?,
        examples: duplicates.examples(&connection)?,
    })
}

pub fn remove(state: &AppState, plan: &DuplicatesPlan) -> AppResult<u64> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let duplicates = Duplicates::new(&transaction, plan)?;
    if duplicates.count(&transaction)? == 0 {
        return Ok(0);
    }
    let before = database::row_count(&transaction, &plan.table)?;
    // Writing the table anew instead of deleting rows leaves no gaps in the row ids. Views of the
    // whole table depend on that to be fast.
    transaction.execute_batch(&format!(
        "CREATE OR REPLACE TABLE {table} AS SELECT * FROM {table} AS t
         WHERE {} OR rowid IN (SELECT kept FROM ({})) ORDER BY rowid",
        duplicates.incomparable(),
        duplicates.sets(),
        table = duplicates.table,
    ))?;
    linked::sync(&transaction, &plan.table)?;
    let after = database::row_count(&transaction, &plan.table)?;
    transaction.commit()?;
    Ok(before - after)
}

/// The SQL that finds rows that are the same. Empty values count as equal, like in
/// `core::duplicates`, which does this for files.
struct Duplicates {
    table: String,
    columns: Vec<TableColumn>,
    /// Quoted names of the columns that are compared.
    compared: Vec<String>,
    chosen: bool,
    /// Picks the row that stays from a set.
    kept: String,
}

impl Duplicates {
    fn new(connection: &Connection, plan: &DuplicatesPlan) -> AppResult<Self> {
        if linked::find(connection, &plan.table)?.is_some() {
            return Err(AppError::invalid(
                "A linked table has no rows of its own. Remove the duplicates from its source tables.",
            ));
        }
        let columns = database::table_columns(connection, &plan.table)?;
        // DuckDB would read the column instead of the ids of the rows, and the wrong rows would go.
        if let Some(column) = columns.iter().find(|c| c.name.eq_ignore_ascii_case("rowid")) {
            return Err(AppError::Invalid(format!(
                "Duplicates cannot be removed from a table with a column named “{}”.",
                column.name
            )));
        }
        let setup = categories::find(connection, &plan.table)?;
        // Calculated columns add nothing to the others, but may depend on the categories.
        let formulas = calculated::formulas(connection, &plan.table)?;
        let is_derived = |name: &String| {
            formulas.contains_key(name) || setup.as_ref().is_some_and(|setup| setup.is_result(name))
        };
        let (compared, kept) = match &plan.compare {
            None => (
                columns.iter().map(|c| &c.name).filter(|name| !is_derived(name)).collect(),
                setup.as_ref().map_or("min(rowid)".into(), best_categorized),
            ),
            Some(names) => {
                for name in names {
                    database::find_column(&columns, name)?;
                }
                let kept = match plan.keep {
                    Keep::First => "min(rowid)",
                    Keep::Last => "max(rowid)",
                };
                (names.iter().collect::<Vec<_>>(), kept.into())
            }
        };
        if compared.is_empty() {
            return Err(AppError::invalid("Choose at least one column to compare."));
        }
        Ok(Self {
            table: format!("main.{}", quote(&plan.table)),
            compared: compared.into_iter().map(|name| quote(name)).collect(),
            chosen: plan.compare.is_some(),
            columns,
            kept,
        })
    }

    /// Whether a row is empty in all of the chosen columns. It could be anything, so it never counts
    /// as a duplicate.
    fn incomparable(&self) -> String {
        if !self.chosen {
            return "false".into();
        }
        let empty: Vec<_> = self.compared.iter().map(|name| format!("{name} IS NULL")).collect();
        format!("({})", empty.join(" AND "))
    }

    /// Selects one line per set of rows that are the same: the id of the row that stays as `kept`,
    /// and how many rows there are as `size`. A row without duplicates is a set as well.
    fn sets(&self) -> String {
        format!(
            "SELECT {} AS kept, count(*) AS size FROM {} WHERE NOT {} GROUP BY {}",
            self.kept,
            self.table,
            self.incomparable(),
            self.compared.join(", "),
        )
    }

    /// Counts the rows that do not stay.
    fn count(&self, connection: &Connection) -> AppResult<u64> {
        let sql = format!("SELECT coalesce(sum(size - 1), 0)::UBIGINT FROM ({})", self.sets());
        Ok(connection.query_row(&sql, [], |row| row.get(0))?)
    }

    fn examples(&self, connection: &Connection) -> AppResult<Vec<DuplicateSet>> {
        let sets: Vec<(u64, u64)> = connection
            .prepare(&format!(
                "SELECT kept, size FROM ({}) WHERE size > 1 ORDER BY kept LIMIT {MAX_SETS}",
                self.sets()
            ))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        sets.into_iter()
            .map(|(kept, size)| {
                Ok(DuplicateSet { removed: size - 1, rows: self.rows(connection, kept)? })
            })
            .collect()
    }

    /// Reads the row that stays and the first ones that are the same.
    fn rows(&self, connection: &Connection, kept: u64) -> AppResult<Vec<Vec<Option<String>>>> {
        let values: Vec<_> =
            self.columns.iter().map(|c| format!("CAST(t.{} AS VARCHAR)", quote(&c.name))).collect();
        let same: Vec<_> = self
            .compared
            .iter()
            .map(|name| format!("t.{name} IS NOT DISTINCT FROM k.{name}"))
            .collect();
        let sql = format!(
            "SELECT {} FROM {table} AS t, (SELECT * FROM {table} WHERE rowid = {kept}) AS k
             WHERE {} ORDER BY t.rowid <> {kept}, t.rowid LIMIT {MAX_ROWS}",
            values.join(", "),
            same.join(" AND "),
            table = self.table,
        );
        Ok(connection
            .prepare(&sql)?
            .query_map([], |row| (0..self.columns.len()).map(|index| row.get(index)).collect())?
            .collect::<Result<_, _>>()?)
    }
}

/// Rows that are the same can still have different categories. What the user decided goes first, then
/// any other category.
fn best_categorized(setup: &Setup) -> String {
    let (category, origin) = (quote(&setup.category), quote(&setup.origin));
    let by_user = [categories::BY_USER, categories::SKIPPED].map(literal).join(", ");
    format!(
        "coalesce(min(rowid) FILTER ({origin} IN ({by_user})),
             min(rowid) FILTER ({category} IS NOT NULL), min(rowid))"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;

    fn plan(compare: Option<&[&str]>, keep: Keep) -> DuplicatesPlan {
        let compare = compare.map(|names| names.iter().map(|name| name.to_string()).collect());
        DuplicatesPlan { table: "t".into(), compare, keep }
    }

    fn setup(sql: &str) -> (AppState, tempfile::TempDir) {
        let (state, dir) = testing::state();
        state.db.writer().execute_batch(sql).unwrap();
        (state, dir)
    }

    fn lines(state: &AppState, table: &str) -> Vec<String> {
        testing::rows(state, &format!("SELECT concat_ws('/', COLUMNS(*)) FROM {table}"))
            .into_iter()
            .map(|row| row.into_iter().flatten().collect::<Vec<_>>().join("/"))
            .collect()
    }

    const ORDERS: &str = "CREATE TABLE t (id INTEGER, price DECIMAL(8, 2), note VARCHAR);
        INSERT INTO t VALUES (1, 5, 'a'), (2, 6, NULL), (1, 5, 'a'), (2, 6, NULL), (1, 7, 'a'),
            (NULL, 8, 'x'), (NULL, 8, 'y'), (1, 5, 'A'), (1, 5, 'a');";

    fn text(row: [&str; 3]) -> Vec<Option<String>> {
        row.map(|value| (!value.is_empty()).then(|| value.to_string())).to_vec()
    }

    #[test]
    fn removes_rows_that_are_the_same_in_all_columns() {
        let (state, _dir) = setup(ORDERS);
        let all = plan(None, Keep::First);
        let found = find(&state, &all).unwrap();
        assert_eq!((found.rows, found.removed), (9, 3));
        let a = text(["1", "5.00", "a"]);
        let empty = text(["2", "6.00", ""]);
        assert_eq!(
            found.examples,
            [
                DuplicateSet { removed: 2, rows: vec![a.clone(), a.clone(), a] },
                DuplicateSet { removed: 1, rows: vec![empty.clone(), empty] },
            ]
        );

        assert_eq!(remove(&state, &all).unwrap(), 3);
        let left = testing::rows(&state, "SELECT id::VARCHAR, price::VARCHAR, note FROM t");
        assert_eq!(
            left,
            [
                text(["1", "5.00", "a"]),
                text(["2", "6.00", ""]),
                text(["1", "7.00", "a"]),
                text(["", "8.00", "x"]),
                text(["", "8.00", "y"]),
                text(["1", "5.00", "A"]),
            ]
        );
        let ids = testing::rows(&state, "SELECT max(rowid)::VARCHAR FROM t");
        assert_eq!(ids, [[Some("5".to_string())]]);
        let columns = database::table_columns(&state.db.reader().unwrap(), "t").unwrap();
        assert_eq!(columns[1].sql_type, "DECIMAL(8,2)");

        assert_eq!(remove(&state, &all).unwrap(), 0);
        assert_eq!(find(&state, &all).unwrap().examples, []);
    }

    #[test]
    fn keeps_the_first_or_last_row_with_the_same_chosen_columns() {
        for (keep, expected) in [
            (Keep::First, ["1/5.00/old", "2/6.00/", "/8.00/x", "/8.00/y"]),
            (Keep::Last, ["2/6.00/", "/8.00/x", "/8.00/y", "1/7.00/new"]),
        ] {
            let (state, _dir) = setup(
                "CREATE TABLE t (id INTEGER, price DECIMAL(8, 2), note VARCHAR);
                 INSERT INTO t VALUES (1, 5, 'old'), (2, 6, NULL), (NULL, 8, 'x'), (1, 5, 'b'),
                     (NULL, 8, 'y'), (1, 5, 'c'), (1, 5, 'd'), (1, 7, 'new');",
            );
            let by_id = plan(Some(&["id"]), keep);
            let found = find(&state, &by_id).unwrap();
            let [set] = &found.examples[..] else { panic!("{found:?}") };
            assert_eq!((found.removed, set.removed, set.rows.len()), (4, 4, MAX_ROWS));
            let stays = if keep == Keep::First { "old" } else { "new" };
            assert_eq!(set.rows[0][2].as_deref(), Some(stays));
            assert_eq!(remove(&state, &by_id).unwrap(), 4);
            // Rows without an id could be anything, so they stay.
            assert_eq!(lines(&state, "t"), expected);
        }
    }

    #[test]
    fn rejects_what_cannot_be_compared() {
        let (state, _dir) = setup(ORDERS);
        assert!(find(&state, &plan(Some(&[]), Keep::First)).is_err());
        assert!(remove(&state, &plan(Some(&["nope"]), Keep::First)).is_err());
        assert_eq!(lines(&state, "t").len(), 9);
    }

    #[test]
    fn keeps_the_row_with_the_category_of_the_user() {
        let (state, _dir) = setup(
            "CREATE TABLE t (shop VARCHAR, c VARCHAR, s VARCHAR, o VARCHAR);
             INSERT INTO t VALUES ('Metro', NULL, NULL, NULL), ('Metro', 'Food', NULL, 'AI'),
                 ('Metro', 'Home', NULL, 'You'), ('Aldi', NULL, NULL, NULL), ('Aldi', 'Food', NULL, 'AI'),
                 ('Rewe', 'Food', NULL, 'AI'), ('Rewe', NULL, NULL, 'Skipped');
             INSERT INTO categories.tables VALUES ('t', 'l', 'c', 's', 'o');",
        );
        assert_eq!(remove(&state, &plan(None, Keep::First)).unwrap(), 4);
        assert_eq!(lines(&state, "t"), ["Metro/Home//You", "Aldi/Food//AI", "Rewe///Skipped"]);
        assert!(categories::find(&state.db.reader().unwrap(), "t").unwrap().is_some());
    }

    #[test]
    fn calculated_columns_do_not_tell_rows_apart() {
        let (state, _dir) = setup(
            "CREATE TABLE t (shop VARCHAR, c VARCHAR, s VARCHAR, o VARCHAR, x VARCHAR);
             INSERT INTO t VALUES ('Metro', NULL, NULL, NULL, 'open'),
                 ('Metro', 'Home', NULL, 'You', 'done');
             INSERT INTO categories.tables VALUES ('t', 'l', 'c', 's', 'o');",
        );
        let formula = "IF(ISBLANK([c]), \"open\", \"done\")";
        calculated::save(&state.db.writer(), "t", "x", formula).unwrap();
        assert_eq!(remove(&state, &plan(None, Keep::First)).unwrap(), 1);
        assert_eq!(lines(&state, "t"), ["Metro/Home//You/done"]);
        assert_eq!(calculated::formulas(&state.db.reader().unwrap(), "t").unwrap().len(), 1);
        assert_eq!(remove(&state, &plan(Some(&["x"]), Keep::First)).unwrap(), 0);
    }

    #[test]
    fn linked_tables_follow_but_have_no_rows_to_remove() {
        let (state, _dir) = setup(ORDERS);
        let links = vec![ColumnLink { table: "t".into(), column: "id".into() }];
        let columns = vec![LinkedColumn { name: "number".into(), kind: None, links }];
        let definition = LinkedTable { sources: vec!["t".into()], columns };
        crate::link::create(&state, "linked", &definition).unwrap();

        let linked = DuplicatesPlan { table: "linked".into(), ..plan(None, Keep::First) };
        assert!(remove(&state, &linked).is_err());
        remove(&state, &plan(None, Keep::First)).unwrap();
        assert_eq!(lines(&state, "linked").len(), 6);
    }

    #[test]
    fn columns_may_have_any_name() {
        let (state, _dir) = setup(
            "CREATE TABLE t AS SELECT 1 AS \"kept\", 2 AS \"size\", 3 AS \"it's \"\"odd\"\"\"
             FROM range(3)",
        );
        assert_eq!(find(&state, &plan(None, Keep::First)).unwrap().removed, 2);
        let odd = plan(Some(&["kept", "size", "it's \"odd\""]), Keep::Last);
        assert_eq!(remove(&state, &odd).unwrap(), 2);

        let (state, _dir) = setup("CREATE TABLE t AS SELECT 7 AS \"RowId\" FROM range(3)");
        assert!(remove(&state, &plan(None, Keep::First)).is_err());
    }
}
