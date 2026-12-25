use std::collections::HashMap;
use std::path::Path;

use duckdb::Connection;
use polars::prelude::*;

use super::model::*;
use crate::core::AppState;
use crate::core::calculated;
use crate::core::columns::{ColumnType, UniqueNames, align};
use crate::core::database::{self, TableColumn, parquet_source, quote};
use crate::core::duplicates::{self, DuplicateCheck, RowIdentity};
use crate::core::error::{AppError, AppResult};
use crate::core::frame::{self, column};
use crate::core::linked;
use crate::core::matching::{self, JoinCheck, Side};
use crate::core::staging::Dataset;

/// Share of the dataset's columns a table needs to have for appending to make sense.
const APPEND_THRESHOLD: f64 = 0.6;
const KEY_OVERLAP: f64 = 0.3;
/// Text columns without a related name that are still compared by value, per table.
const MAX_UNRELATED: usize = 8;

/// A column of the resulting table and where its values come from.
struct Target {
    name: String,
    sql_type: String,
    kind: ColumnType,
    in_table: Option<TableColumn>,
    in_dataset: Option<String>,
}

/// Reports to `progress` before it looks at each table.
pub fn match_tables(
    state: &AppState,
    dataset_id: &str,
    progress: impl Fn(MatchProgress),
) -> AppResult<Vec<TableMatch>> {
    let dataset = state.staging.get(dataset_id)?;
    let connection = state.db.reader()?;
    let tables = database::stored_tables(&connection)?;

    let mut matches = tables
        .iter()
        .enumerate()
        .map(|(done, table)| {
            progress(MatchProgress { table: table.clone(), done, total: tables.len() });
            match_table(state, &connection, &dataset, table)
        })
        .collect::<AppResult<Vec<_>>>()?;
    let quality = |m: &TableMatch| {
        let overlap = m.keys.first().map_or(0.0, |key| key.overlap);
        (m.suggestion != Suggestion::None) as u8 as f64 * 1000.0
            + m.shared_columns.len() as f64
            + overlap
    };
    matches.sort_by(|a, b| quality(b).total_cmp(&quality(a)));
    Ok(matches)
}

fn match_table(
    state: &AppState,
    connection: &Connection,
    dataset: &Dataset,
    table: &str,
) -> AppResult<TableMatch> {
    let columns = database::table_columns(connection, table)?;
    let calculated = calculated::formulas(connection, table)?;
    let targets = targets(&columns, &calculated, dataset, None);
    let shared_columns: Vec<_> = targets
        .iter()
        .filter_map(|target| {
            Some(SharedColumn {
                table_column: target.name.clone(),
                table_type: target.in_table.as_ref()?.kind,
                dataset_column: target.in_dataset.clone()?,
                combined_type: target.kind,
            })
        })
        .collect();
    let new_columns: Vec<_> = targets
        .iter()
        .filter(|target| target.in_table.is_none())
        .filter_map(|target| target.in_dataset.clone())
        .collect();

    let keys = find_keys(state, connection, dataset, table, &columns)?;
    let similar = shared_columns.len() as f64 >= dataset.columns.len() as f64 * APPEND_THRESHOLD;
    let linked = keys.first().is_some_and(|key| key.unique && key.overlap >= KEY_OVERLAP);
    // The key itself is nothing new, even if the table has it under another name.
    let adds_columns = new_columns.iter().any(|name| keys.first().is_none_or(|k| k.right != *name));
    let suggestion = match (linked, similar) {
        (true, _) if adds_columns => Suggestion::Enrich,
        (_, true) => Suggestion::Append,
        _ => Suggestion::None,
    };
    Ok(TableMatch { table: table.to_string(), shared_columns, new_columns, keys, suggestion })
}

fn find_keys(
    state: &AppState,
    connection: &Connection,
    dataset: &Dataset,
    table: &str,
    columns: &[TableColumn],
) -> AppResult<Vec<matching::KeyCandidate>> {
    let dataset_columns: Vec<_> =
        dataset.columns.iter().map(|c| (c.name.clone(), c.kind)).collect();
    // Only columns that could be a key leave the database.
    let mut unrelated = 0;
    let candidates: Vec<_> = columns
        .iter()
        .filter(|column| {
            let own = (column.name.clone(), column.kind);
            let mut comparable =
                dataset_columns.iter().filter(|c| matching::comparable(&own, c)).peekable();
            if comparable.peek().is_none() {
                return false;
            }
            if comparable.any(|c| crate::core::columns::related(&own.0, &c.0)) {
                return true;
            }
            unrelated += 1;
            unrelated <= MAX_UNRELATED
        })
        .cloned()
        .collect();
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let snapshot = state.staging.temp_file("parquet");
    database::export(connection, table, &candidates, &snapshot)?;
    let table_side = Side {
        frame: frame::scan(&snapshot)?,
        columns: candidates.into_iter().map(|c| (c.name, c.kind)).collect(),
    };
    let dataset_side = Side { frame: frame::scan(&dataset.path)?, columns: dataset_columns };
    matching::find_keys(&table_side, &dataset_side)
}

pub fn check(
    state: &AppState,
    dataset_id: &str,
    table: &str,
    table_key: &str,
    dataset_key: &str,
) -> AppResult<JoinCheck> {
    let dataset = state.staging.get(dataset_id)?;
    let connection = state.db.reader()?;
    let key =
        database::find_column(&database::table_columns(&connection, table)?, table_key)?.clone();
    let kind = key.kind.common(dataset.column(dataset_key)?.kind);
    let snapshot = state.staging.temp_file("parquet");
    database::export(&connection, table, &[key], &snapshot)?;
    matching::check_join(
        &frame::scan(&snapshot)?,
        table_key,
        &frame::scan(&dataset.path)?,
        dataset_key,
        kind,
    )
}

/// Counts what `append` would add if it only takes new rows.
pub fn check_append(state: &AppState, plan: &AppendPlan) -> AppResult<DuplicateCheck> {
    let dataset = state.staging.get(&plan.dataset_id)?;
    let connection = state.db.reader()?;
    let columns = database::table_columns(&connection, &plan.table)?;
    let calculated = calculated::formulas(&connection, &plan.table)?;
    let targets = targets(&columns, &calculated, &dataset, None);
    let comparison = Comparison::new(&targets, plan.compare.as_deref())?;
    let known = state.staging.temp_file("parquet");
    database::export(&connection, &plan.table, &comparison.table_columns(), &known)?;

    let (unknown, new_rows) =
        comparison.identity.count(comparison.unknown_rows(&dataset, &known)?)?;
    Ok(DuplicateCheck {
        rows: dataset.row_count,
        new_rows,
        already_in_table: dataset.row_count - unknown,
        repeated_in_dataset: unknown - new_rows,
    })
}

pub fn append(state: &AppState, plan: &AppendPlan) -> AppResult<Outcome> {
    let dataset = state.staging.get(&plan.dataset_id)?;
    let table = plan.table.as_str();
    let mut connection = state.db.writer();
    let columns = database::table_columns(&connection, table)?;
    let before = database::row_count(&connection, table)?;
    let calculated = calculated::formulas(&connection, table)?;
    let targets = targets(&columns, &calculated, &dataset, None);
    let incoming: Vec<_> = targets.iter().filter(|t| t.in_dataset.is_some()).collect();

    let aligned = state.staging.temp_file("parquet");
    if plan.only_new {
        let comparison = Comparison::new(&targets, plan.compare.as_deref())?;
        let known = state.staging.temp_file("parquet");
        database::export(&connection, table, &comparison.table_columns(), &known)?;
        let new = comparison.identity.distinct(comparison.unknown_rows(&dataset, &known)?);
        frame::sink(
            new.select(incoming.iter().map(|t| column(&t.name)).collect::<Vec<_>>()),
            &aligned,
        )?;
    } else {
        let selection: Vec<_> = incoming.iter().map(|target| from_dataset(target)).collect();
        frame::sink(frame::scan(&dataset.path)?.select(selection), &aligned)?;
    }
    let rows = frame::collect(frame::scan(&aligned)?.select([len().alias("rows")]))?;
    let rows_added = frame::number(&rows, "rows")?;
    let rows_skipped = dataset.row_count - rows_added;
    if rows_added == 0 {
        // Without new rows there is no reason to change the columns either.
        return Ok(Outcome {
            table: table.to_string(),
            row_count: before,
            rows_added,
            rows_skipped,
            columns_added: 0,
        });
    }

    let table_name = format!("main.{}", quote(table));
    let transaction = connection.transaction()?;
    let mut columns_added = 0;
    for target in &targets {
        let name = quote(&target.name);
        match &target.in_table {
            None => {
                columns_added += 1;
                transaction.execute_batch(&format!(
                    "ALTER TABLE {table_name} ADD COLUMN {name} {}",
                    target.sql_type
                ))?;
            }
            Some(own) if own.sql_type != target.sql_type => transaction.execute_batch(&format!(
                "ALTER TABLE {table_name} ALTER COLUMN {name} TYPE {}",
                target.sql_type
            ))?,
            Some(_) => {}
        }
    }
    let names = incoming.iter().map(|t| quote(&t.name)).collect::<Vec<_>>().join(", ");
    transaction.execute_batch(&format!(
        "INSERT INTO {table_name} ({names}) SELECT {} FROM {}",
        restored(incoming.iter().copied()),
        parquet_source(&aligned),
    ))?;
    calculated::sync(&transaction, table)?;
    linked::sync(&transaction, table)?;
    transaction.commit()?;

    Ok(Outcome {
        table: table.to_string(),
        row_count: before + rows_added,
        rows_added,
        rows_skipped,
        columns_added,
    })
}

/// Decides which rows of a dataset are new to a table.
struct Comparison<'a> {
    /// Every column the dataset fills.
    incoming: Vec<&'a Target>,
    /// The shared columns that are compared with the table.
    compared: Vec<&'a Target>,
    /// What makes two rows of the dataset the same. Unless columns were chosen, that includes the
    /// ones the table does not have, so that no value gets lost.
    identity: RowIdentity,
}

impl<'a> Comparison<'a> {
    /// Compares the named table columns, or all that the table and the dataset share.
    fn new(targets: &'a [Target], chosen: Option<&[String]>) -> AppResult<Self> {
        let incoming: Vec<_> = targets.iter().filter(|t| t.in_dataset.is_some()).collect();
        let shared = || incoming.iter().copied().filter(|t| t.in_table.is_some());
        let compared: Vec<_> = match chosen {
            None => shared().collect(),
            Some(names) => names
                .iter()
                .map(|name| {
                    shared().find(|t| t.name == *name).ok_or_else(|| {
                        AppError::Invalid(format!(
                            "“{name}” cannot be compared, because it is not in both the table and the file."
                        ))
                    })
                })
                .collect::<AppResult<_>>()?,
        };
        if compared.is_empty() {
            return Err(AppError::Invalid(
                "Finding new rows needs at least one column that is in both the table and the file."
                    .into(),
            ));
        }
        let names =
            |targets: &[&Target]| targets.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let identity = match chosen {
            None => RowIdentity::all(names(&incoming)),
            Some(_) => RowIdentity::chosen(names(&compared)),
        };
        Ok(Self { incoming, compared, identity })
    }

    fn table_columns(&self) -> Vec<TableColumn> {
        self.compared.iter().filter_map(|target| target.in_table.clone()).collect()
    }

    /// The dataset under the names and types of the table, without the rows found in `known`, an
    /// export of `table_columns`.
    fn unknown_rows(&self, dataset: &Dataset, known: &Path) -> AppResult<LazyFrame> {
        let incoming = frame::scan(&dataset.path)?
            .select(self.incoming.iter().map(|target| from_dataset(target)).collect::<Vec<_>>());
        let known = frame::scan(known)?.select(
            self.compared
                .iter()
                .map(|target| column(&target.name).cast(target.kind.to_polars()))
                .chain([duplicates::identified()])
                .collect::<Vec<_>>(),
        );
        let on = duplicates::key(self.compared.iter().map(|target| &target.name));
        Ok(self
            .identity
            .mark(incoming)
            .join_builder()
            .with(known)
            .left_on(&on)
            .right_on(&on)
            .how(JoinType::Anti)
            // Two empty values are the same value here.
            .join_nulls(true)
            .maintain_order(MaintainOrderJoin::Left)
            .finish())
    }
}

pub fn enrich(state: &AppState, plan: &EnrichPlan) -> AppResult<Outcome> {
    const KEY: &str = "__fidashy_key";
    let theirs = |index: usize| format!("__fidashy_new_{index}");

    let dataset = state.staging.get(&plan.dataset_id)?;
    // Holding the connection for the whole operation keeps other writes out until it is done.
    let mut connection = state.db.writer();
    let columns = database::table_columns(&connection, &plan.table)?;
    let before = database::row_count(&connection, &plan.table)?;
    let table_key = database::find_column(&columns, &plan.table_key)?;
    let key_type = table_key.kind.common(dataset.column(&plan.dataset_key)?.kind);

    let calculated = calculated::formulas(&connection, &plan.table)?;
    let key = Some((plan.table_key.as_str(), plan.dataset_key.as_str()));
    let mut targets = targets(&columns, &calculated, &dataset, key);
    targets.retain(|target| {
        target.in_table.is_some()
            || target.in_dataset.as_ref().is_some_and(|name| plan.new_columns.contains(name))
    });
    if plan.shared_values == SharedValues::Keep && !plan.add_unmatched {
        // Nothing is written to existing columns, so their types stay as they are.
        for target in &mut targets {
            if let Some(own) = &target.in_table {
                target.kind = own.kind;
                target.sql_type = own.sql_type.clone();
                target.in_dataset = None;
            }
        }
    }

    let snapshot = state.staging.temp_file("parquet");
    database::export(&connection, &plan.table, &columns, &snapshot)?;
    let table_data = frame::scan(&snapshot)?
        .with_columns([column(&plan.table_key).cast(key_type.to_polars()).alias(KEY)]);
    let incoming = frame::scan(&dataset.path)?
        .with_columns([column(&plan.dataset_key).cast(key_type.to_polars()).alias(KEY)]);

    // One row per key, so that a repeated key cannot multiply the rows of the table.
    let mut selection = vec![column(KEY)];
    for (index, target) in targets.iter().enumerate() {
        if target.in_dataset.is_some() {
            selection.push(from_dataset(target).alias(theirs(index)));
        }
    }
    let lookup = incoming
        .clone()
        .filter(column(KEY).is_not_null())
        .unique_stable_generic(Some(vec![column(KEY)]), UniqueKeepStrategy::First)
        .select(selection);

    let combined = targets.iter().enumerate().map(|(index, target)| {
        let own = target.in_table.as_ref().map(|c| column(&c.name).cast(target.kind.to_polars()));
        let new = target.in_dataset.as_ref().map(|_| column(&theirs(index)));
        let is_key = target.name == plan.table_key;
        match (own, new) {
            (None, Some(new)) => new,
            (Some(own), Some(new)) if !is_key => match plan.shared_values {
                SharedValues::Keep => own,
                SharedValues::FillEmpty => coalesce(&[own, new]),
                // An empty value in the file does not erase what is in the table.
                SharedValues::Overwrite => coalesce(&[new, own]),
            },
            (Some(own), _) => own,
            (None, None) => unreachable!("every column comes from somewhere"),
        }
        .alias(&target.name)
    });
    let matched = table_data
        .clone()
        .join_builder()
        .with(lookup)
        .left_on([column(KEY)])
        .right_on([column(KEY)])
        .how(JoinType::Left)
        .maintain_order(MaintainOrderJoin::Left)
        .finish()
        .select(combined.collect::<Vec<_>>());

    let result = if plan.add_unmatched {
        let unmatched = incoming
            .join_builder()
            .with(table_data.select([column(KEY)]))
            .left_on([column(KEY)])
            .right_on([column(KEY)])
            .how(JoinType::Anti)
            .maintain_order(MaintainOrderJoin::Left)
            .finish()
            .select(targets.iter().map(from_dataset).collect::<Vec<_>>());
        concat([matched, unmatched], UnionArgs { maintain_order: true, ..Default::default() })?
    } else {
        matched
    };
    let staged = state.staging.temp_file("parquet");
    frame::sink(result, &staged)?;

    let transaction = connection.transaction()?;
    transaction.execute_batch(&format!(
        "CREATE OR REPLACE TABLE main.{} AS SELECT {} FROM {}",
        quote(&plan.table),
        restored(&targets),
        parquet_source(&staged),
    ))?;
    let row_count = database::row_count(&transaction, &plan.table)?;
    if row_count < before {
        return Err(AppError::Internal(
            "The result has fewer rows than the table. Nothing was changed.".into(),
        ));
    }
    calculated::sync(&transaction, &plan.table)?;
    linked::sync(&transaction, &plan.table)?;
    transaction.commit()?;

    Ok(Outcome {
        table: plan.table.clone(),
        row_count,
        rows_added: row_count - before,
        rows_skipped: 0,
        columns_added: targets.iter().filter(|t| t.in_table.is_none()).count() as u64,
    })
}

/// The columns of the table followed by the ones only the dataset has. `key` pairs two columns
/// whose names may differ. A dataset column with the name of a calculated one is left out, because
/// the table works out these values itself.
fn targets(
    columns: &[TableColumn],
    calculated: &HashMap<String, String>,
    dataset: &Dataset,
    key: Option<(&str, &str)>,
) -> Vec<Target> {
    let (table_key, dataset_key) = key.unzip();
    let mut pairs = align(
        columns.iter().map(|c| c.name.as_str()).filter(|name| Some(*name) != table_key),
        dataset.columns.iter().map(|c| c.name.as_str()).filter(|name| Some(*name) != dataset_key),
    );
    if let Some((table_key, dataset_key)) = key {
        pairs.insert(dataset_key.to_string(), table_key.to_string());
    }

    let mut unique = UniqueNames::default();
    let mut targets: Vec<Target> = columns
        .iter()
        .map(|own| {
            unique.claim(&own.name);
            let incoming = dataset
                .columns
                .iter()
                .filter(|_| !calculated.contains_key(&own.name))
                .find(|c| pairs.get(&c.name) == Some(&own.name));
            // A dataset column without any values fits every type.
            let kind = incoming
                .filter(|c| c.empty_count < dataset.row_count)
                .map_or(own.kind, |c| own.kind.common(c.kind));
            let sql_type =
                if kind == own.kind { own.sql_type.clone() } else { kind.to_sql().to_string() };
            Target {
                name: own.name.clone(),
                sql_type,
                kind,
                in_table: Some(own.clone()),
                in_dataset: incoming.map(|c| c.name.clone()),
            }
        })
        .collect();
    for incoming in dataset.columns.iter().filter(|c| !pairs.contains_key(&c.name)) {
        targets.push(Target {
            name: unique.claim(&incoming.name),
            sql_type: incoming.kind.to_sql().to_string(),
            kind: incoming.kind,
            in_table: None,
            in_dataset: Some(incoming.name.clone()),
        });
    }
    targets
}

fn from_dataset(target: &Target) -> Expr {
    let value = target.in_dataset.as_ref().map_or_else(|| lit(NULL), |name| column(name));
    value.cast(target.kind.to_polars()).alias(&target.name)
}

/// A SELECT list that casts values back to the exact types of the table.
fn restored<'a>(targets: impl IntoIterator<Item = &'a Target>) -> String {
    targets
        .into_iter()
        .map(|target| {
            let name = quote(&target.name);
            format!("CAST({name} AS {}) AS {name}", target.sql_type)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze_file;
    use crate::catalog::{NewTable, create_table};
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;
    use tempfile::TempDir;

    fn stage(state: &AppState, dir: &TempDir, content: &str) -> String {
        let path = testing::write(dir, "file.csv", content);
        analyze_file(state, &path, None).unwrap().dataset.id
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let id = stage(&state, &dir, "id,name,city\n1,anna,Berlin\n2,ben,\n3,cem,Paris\n");
        create_table(&state, &NewTable::all(&id, "people")).unwrap();
        (state, dir)
    }

    fn table(state: &AppState) -> Vec<String> {
        testing::rows(state, "SELECT * FROM (SELECT COLUMNS(*)::VARCHAR FROM people)")
            .iter()
            .map(|row| {
                row.iter().map(|c| c.as_deref().unwrap_or("∅")).collect::<Vec<_>>().join("|")
            })
            .collect()
    }

    fn every(dataset_id: &str) -> AppendPlan {
        AppendPlan {
            dataset_id: dataset_id.into(),
            table: "people".into(),
            only_new: false,
            compare: None,
        }
    }

    fn only_new(dataset_id: &str, compare: Option<&[&str]>) -> AppendPlan {
        AppendPlan {
            only_new: true,
            compare: compare.map(|names| names.iter().map(|name| name.to_string()).collect()),
            ..every(dataset_id)
        }
    }

    /// Runs the check and the append, and makes sure that they agree.
    /// Returns the rows that are new, already there and repeated.
    fn append_new(state: &AppState, plan: &AppendPlan) -> (u64, u64, u64) {
        let check = check_append(state, plan).unwrap();
        let outcome = append(state, plan).unwrap();
        assert_eq!(outcome.rows_added, check.new_rows);
        assert_eq!(outcome.rows_skipped, check.already_in_table + check.repeated_in_dataset);
        assert_eq!(outcome.row_count, table(state).len() as u64);
        (check.new_rows, check.already_in_table, check.repeated_in_dataset)
    }

    fn plan(dataset_id: &str) -> EnrichPlan {
        EnrichPlan {
            dataset_id: dataset_id.into(),
            table: "people".into(),
            table_key: "id".into(),
            dataset_key: "Person ID".into(),
            new_columns: vec!["age".into()],
            shared_values: SharedValues::Keep,
            add_unmatched: false,
        }
    }

    const EXTRA: &str = "Person ID,age,City\n3,30,Rome\n2,20,Oslo\n2,99,Bonn\n9,90,Wien\n";

    #[test]
    fn suggests_enriching_when_keys_match() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, EXTRA);
        let found = &match_tables(&state, &id, |_| ()).unwrap()[0];
        assert_eq!(found.suggestion, Suggestion::Enrich);
        assert_eq!(found.new_columns, ["Person ID", "age"]);
        assert_eq!((&*found.keys[0].left, &*found.keys[0].right), ("id", "Person ID"));

        let check = check(&state, &id, "people", "id", "Person ID").unwrap();
        assert_eq!((check.left_rows, check.matched_left_rows), (3, 2));
        assert_eq!((check.unmatched_right_rows, check.repeated_right_keys), (1, 1));
    }

    #[test]
    fn suggests_appending_new_rows() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, "id,name,city\n7,gina,Rome\n8,hugo,Oslo\n");
        let found = &match_tables(&state, &id, |_| ()).unwrap()[0];
        assert_eq!(found.suggestion, Suggestion::Append);
        let id = stage(&state, &dir, "color,weight\nred,7\n");
        assert_eq!(match_tables(&state, &id, |_| ()).unwrap()[0].suggestion, Suggestion::None);
    }

    #[test]
    fn adds_columns_without_touching_the_rest() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, EXTRA);
        let outcome = enrich(&state, &plan(&id)).unwrap();
        assert_eq!((outcome.row_count, outcome.rows_added, outcome.columns_added), (3, 0, 1));
        assert_eq!(table(&state), ["1|anna|Berlin|∅", "2|ben|∅|20", "3|cem|Paris|30"]);
    }

    #[test]
    fn fills_overwrites_and_adds_rows() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, EXTRA);
        let fill =
            EnrichPlan { shared_values: SharedValues::FillEmpty, add_unmatched: true, ..plan(&id) };
        assert_eq!(enrich(&state, &fill).unwrap().rows_added, 1);
        assert_eq!(
            table(&state),
            ["1|anna|Berlin|∅", "2|ben|Oslo|20", "3|cem|Paris|30", "9|∅|Wien|90"]
        );

        let overwrite =
            EnrichPlan { shared_values: SharedValues::Overwrite, new_columns: vec![], ..plan(&id) };
        enrich(&state, &overwrite).unwrap();
        assert_eq!(table(&state)[2], "3|cem|Rome|30");
    }

    #[test]
    fn appends_with_new_columns_and_wider_types() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, "ID,city,age\nx4,Rome,41\n");
        let outcome = append(&state, &every(&id)).unwrap();
        assert_eq!((outcome.row_count, outcome.rows_added, outcome.columns_added), (4, 1, 1));
        assert_eq!(
            table(&state),
            ["1|anna|Berlin|∅", "2|ben|∅|∅", "3|cem|Paris|∅", "x4|∅|Rome|41"]
        );
    }

    #[test]
    fn unusual_types_survive() {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE people AS SELECT 1::INTEGER AS id, 1.10::DECIMAL(9,2) AS price,
                 TIME '10:00' AS t, [1, 2] AS list, TIMESTAMPTZ '2024-01-01 00:00:00+00' AS z",
            )
            .unwrap();
        let id = stage(&state, &dir, "Person ID,age\n1,5\n");
        enrich(&state, &plan(&id)).unwrap();
        let types: Vec<_> = database::table_columns(&state.db.reader().unwrap(), "people")
            .unwrap()
            .into_iter()
            .map(|c| c.sql_type)
            .collect();
        assert_eq!(
            types,
            ["INTEGER", "DECIMAL(9,2)", "TIME", "INTEGER[]", "TIMESTAMP WITH TIME ZONE", "BIGINT"]
        );
    }

    #[test]
    fn a_failed_append_changes_nothing() {
        let (state, dir) = testing::state();
        state.db.writer().execute_batch("CREATE TABLE people AS SELECT 1::TINYINT AS id").unwrap();
        let id = stage(&state, &dir, "id,extra\n5000,1\n");
        assert!(append(&state, &every(&id)).is_err());
        assert_eq!(table(&state), ["1"]);
        assert!(!state.staging.get(&id).unwrap().preview.is_empty());
    }

    #[test]
    fn appends_only_rows_that_differ_somewhere() {
        let (state, dir) = setup();
        // Known rows with and without a gap, a changed row, and a new row that appears twice.
        let content = "City,ID,name\n,2,ben\nOslo,9,ida\nRome,3,cem\nParis,3,cem\nOslo,9,ida\n";
        let id = stage(&state, &dir, content);
        assert_eq!(append_new(&state, &only_new(&id, None)), (2, 2, 1));
        assert_eq!(
            table(&state),
            ["1|anna|Berlin", "2|ben|∅", "3|cem|Paris", "9|ida|Oslo", "3|cem|Rome"]
        );
        assert_eq!(append_new(&state, &only_new(&id, None)), (0, 5, 0));
    }

    #[test]
    fn appends_only_rows_with_new_keys() {
        let (state, dir) = setup();
        // Rows without an id cannot be recognized, so all of them are added.
        let content = "id,name,city\n3,cem,Rome\n,x,\n9,ida,Oslo\n9,ida,Bonn\n,x,\n";
        let id = stage(&state, &dir, content);
        assert_eq!(append_new(&state, &only_new(&id, Some(&["id"]))), (3, 1, 1));
        assert_eq!(table(&state)[3..], ["∅|x|∅", "9|ida|Oslo", "∅|x|∅"]);
        // With two columns, a gap in one of them is compared like a value.
        let id = stage(&state, &dir, "id,name\n,x\n,y\n9,ida\n9,x\n");
        assert_eq!(append_new(&state, &only_new(&id, Some(&["id", "name"]))), (2, 2, 0));
    }

    #[test]
    fn compares_across_types_and_keeps_values_of_new_columns() {
        let (state, dir) = setup();
        // “x4” turns the id into text. The two rows for it only differ in the new column.
        let id = stage(&state, &dir, "id,name,age\n1,anna,30\nx4,dora,41\nx4,dora,42\n");
        assert_eq!(append_new(&state, &only_new(&id, None)), (2, 1, 0));
        assert_eq!(table(&state)[3..], ["x4|dora|∅|41", "x4|dora|∅|42"]);
    }

    #[test]
    fn nothing_new_leaves_the_table_alone() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, "id,name,age\n1,anna,30\n");
        assert_eq!(append_new(&state, &only_new(&id, None)), (0, 1, 0));
        assert_eq!(table(&state), ["1|anna|Berlin", "2|ben|∅", "3|cem|Paris"]);

        assert!(append(&state, &only_new(&id, Some(&["age"]))).is_err());
        assert!(append(&state, &only_new(&id, Some(&[]))).is_err());
        let id = stage(&state, &dir, "color\nred\n");
        assert!(check_append(&state, &only_new(&id, None)).is_err());
    }

    #[test]
    fn suggests_appending_a_newer_version_of_the_same_data() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, "id,name,city\n2,ben,\n3,cem,Paris\n4,dora,Rome\n");
        assert_eq!(match_tables(&state, &id, |_| ()).unwrap()[0].suggestion, Suggestion::Append);
    }

    #[test]
    fn linked_tables_follow_their_source() {
        let (state, dir) = setup();
        let links = vec![ColumnLink { table: "people".into(), column: "id".into() }];
        let definition = LinkedTable {
            sources: vec!["people".into()],
            columns: vec![LinkedColumn { name: "number".into(), kind: None, links }],
        };
        crate::link::create(&state, "linked", &definition).unwrap();
        let content = || {
            testing::rows(&state, "SELECT string_agg(number, ',') FROM linked").remove(0).remove(0)
        };
        let id = stage(&state, &dir, EXTRA);
        enrich(&state, &EnrichPlan { add_unmatched: true, ..plan(&id) }).unwrap();
        assert_eq!(content().unwrap(), "1,2,3,9");
        // The id becomes text, which the linked column has to follow.
        append(&state, &every(&stage(&state, &dir, "id\nx4\n"))).unwrap();
        assert_eq!(content().unwrap(), "1,2,3,9,x4");

        // Files are only added to tables that store rows.
        let id = stage(&state, &dir, "number\n1\n");
        let matches = match_tables(&state, &id, |_| ()).unwrap();
        assert_eq!(matches.iter().map(|m| &*m.table).collect::<Vec<_>>(), ["people"]);
    }
}
