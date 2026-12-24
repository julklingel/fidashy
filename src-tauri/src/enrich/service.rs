use duckdb::Connection;
use polars::prelude::*;

use super::model::*;
use crate::core::AppState;
use crate::core::columns::{ColumnType, UniqueNames, align};
use crate::core::database::{self, TableColumn, parquet_source, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::frame::{self, column};
use crate::core::matching::{self, JoinCheck, Side};
use crate::core::staging::{Dataset, DatasetColumn};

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

pub fn match_tables(state: &AppState, dataset_id: &str) -> AppResult<Vec<TableMatch>> {
    let dataset = state.staging.get(dataset_id)?;
    let connection = state.db.reader()?;
    let tables = connection
        .prepare(
            "SELECT table_name FROM duckdb_tables()
             WHERE database_name = current_database() AND schema_name = 'main'
             ORDER BY lower(table_name)",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;

    let mut matches = tables
        .iter()
        .map(|table| match_table(state, &connection, &dataset, table))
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
    let targets = targets(&columns, dataset, None);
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
    let suggestion = match (linked, similar) {
        // Known rows with nothing new to add would only become duplicates when appended.
        (true, _) if !new_columns.is_empty() || similar => Suggestion::Enrich,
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
    let key = table_column(&database::table_columns(&connection, table)?, table_key)?;
    let kind = key.kind.common(dataset_column(&dataset, dataset_key)?.kind);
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

pub fn append(state: &AppState, dataset_id: &str, table: &str) -> AppResult<Outcome> {
    let dataset = state.staging.get(dataset_id)?;
    let mut connection = state.db.writer();
    let columns = database::table_columns(&connection, table)?;
    let before = database::row_count(&connection, table)?;
    let targets = targets(&columns, &dataset, None);
    let incoming: Vec<_> = targets.iter().filter(|t| t.in_dataset.is_some()).collect();

    let aligned = state.staging.temp_file("parquet");
    let selection: Vec<_> = incoming.iter().map(|target| from_dataset(target)).collect();
    frame::sink(frame::scan(&dataset.path)?.select(selection), &aligned)?;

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
    transaction.commit()?;

    Ok(Outcome {
        table: table.to_string(),
        row_count: before + dataset.row_count,
        rows_added: dataset.row_count,
        columns_added,
    })
}

pub fn enrich(state: &AppState, plan: &EnrichPlan) -> AppResult<Outcome> {
    const KEY: &str = "__fidashy_key";
    let theirs = |index: usize| format!("__fidashy_new_{index}");

    let dataset = state.staging.get(&plan.dataset_id)?;
    // Holding the connection for the whole operation keeps other writes out until it is done.
    let mut connection = state.db.writer();
    let columns = database::table_columns(&connection, &plan.table)?;
    let before = database::row_count(&connection, &plan.table)?;
    let table_key = table_column(&columns, &plan.table_key)?;
    let key_type = table_key.kind.common(dataset_column(&dataset, &plan.dataset_key)?.kind);

    let mut targets = targets(&columns, &dataset, Some((&plan.table_key, &plan.dataset_key)));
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
    transaction.commit()?;

    Ok(Outcome {
        table: plan.table.clone(),
        row_count,
        rows_added: row_count - before,
        columns_added: targets.iter().filter(|t| t.in_table.is_none()).count() as u64,
    })
}

/// The columns of the table followed by the ones only the dataset has. `key` pairs two columns
/// whose names may differ.
fn targets(columns: &[TableColumn], dataset: &Dataset, key: Option<(&str, &str)>) -> Vec<Target> {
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
            let incoming = dataset.columns.iter().find(|c| pairs.get(&c.name) == Some(&own.name));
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

fn table_column(columns: &[TableColumn], name: &str) -> AppResult<TableColumn> {
    columns
        .iter()
        .find(|column| column.name == name)
        .cloned()
        .ok_or_else(|| AppError::NotFound(format!("The table has no column “{name}”.")))
}

fn dataset_column<'a>(dataset: &'a Dataset, name: &str) -> AppResult<&'a DatasetColumn> {
    dataset
        .columns
        .iter()
        .find(|column| column.name == name)
        .ok_or_else(|| AppError::NotFound(format!("“{}” has no column “{name}”.", dataset.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze_file;
    use crate::catalog::create_table;
    use crate::core::testing;
    use tempfile::TempDir;

    fn stage(state: &AppState, dir: &TempDir, content: &str) -> String {
        let path = testing::write(dir, "file.csv", content);
        analyze_file(state, &path, None).unwrap().dataset.id
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let id = stage(&state, &dir, "id,name,city\n1,anna,Berlin\n2,ben,\n3,cem,Paris\n");
        create_table(&state, &id, "people").unwrap();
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
        let found = &match_tables(&state, &id).unwrap()[0];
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
        let found = &match_tables(&state, &id).unwrap()[0];
        assert_eq!(found.suggestion, Suggestion::Append);
        let id = stage(&state, &dir, "color,weight\nred,7\n");
        assert_eq!(match_tables(&state, &id).unwrap()[0].suggestion, Suggestion::None);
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
        let outcome = append(&state, &id, "people").unwrap();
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
        assert!(append(&state, &id, "people").is_err());
        assert_eq!(table(&state), ["1"]);
        assert!(!state.staging.get(&id).unwrap().preview.is_empty());
    }
}
