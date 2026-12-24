use std::collections::HashMap;

use polars::prelude::*;

use super::model::*;
use crate::core::AppState;
use crate::core::columns::{ColumnType, UniqueNames, align};
use crate::core::error::{AppError, AppResult};
use crate::core::frame::{self, column};
use crate::core::matching::{self, Side};
use crate::core::staging::Dataset;

/// Share of columns two files need in common to look like parts of the same table.
const STACK_THRESHOLD: f64 = 0.6;
const JOIN_OVERLAP: f64 = 0.3;
const SOURCE_COLUMN: &str = "source_file";

pub fn suggest(state: &AppState, ids: &[String], base_id: Option<&str>) -> AppResult<Suggestion> {
    let datasets = load(state, ids)?;
    let first = &datasets[0];

    let mut shared: Vec<String> = names(first).map(str::to_string).collect();
    let mut similar = true;
    for other in &datasets[1..] {
        let pairs = align(names(first), names(other));
        similar &= pairs.len() as f64
            >= first.columns.len().max(other.columns.len()) as f64 * STACK_THRESHOLD;
        shared.retain(|name| pairs.values().any(|target| target == name));
    }

    // Facts such as orders have the most rows, and joining keeps all of them.
    let largest = datasets.iter().rev().max_by_key(|d| d.row_count).expect("checked by load");
    let base = datasets.iter().find(|d| Some(d.id.as_str()) == base_id).unwrap_or(largest);
    let base_side = side(base)?;
    let links = datasets
        .iter()
        .filter(|dataset| dataset.id != base.id)
        .map(|dataset| {
            let keys = matching::find_keys(&base_side, &side(dataset)?)?;
            Ok(Link { dataset_id: dataset.id.clone(), keys })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let joinable = links
        .iter()
        .all(|link| link.keys.first().is_some_and(|k| k.unique && k.overlap >= JOIN_OVERLAP));
    let strategy = match (similar, joinable) {
        (true, _) => Strategy::Stack,
        (_, true) => Strategy::Join,
        _ => Strategy::Separate,
    };
    Ok(Suggestion { strategy, shared_columns: shared, base_id: base.id.clone(), links })
}

pub fn check(state: &AppState, base_id: &str, joins: &[JoinStep]) -> AppResult<Vec<StepCheck>> {
    let base = state.staging.get(base_id)?;
    let base_data = frame::scan(&base.path)?;
    joins
        .iter()
        .map(|step| {
            let other = state.staging.get(&step.dataset_id)?;
            let kind = key_type(&base, &step.base_key)?.common(key_type(&other, &step.key)?);
            let other_data = frame::scan(&other.path)?;
            let check =
                matching::check_join(&base_data, &step.base_key, &other_data, &step.key, kind)?;
            Ok(StepCheck { dataset_id: other.id, check })
        })
        .collect()
}

pub fn merge(state: &AppState, plan: MergePlan, name: &str) -> AppResult<Dataset> {
    let merged = match plan {
        MergePlan::Stack { dataset_ids, columns, add_source, drop_duplicates } => {
            stack(&load(state, &dataset_ids)?, columns, add_source, drop_duplicates)?
        }
        MergePlan::Join { base_id, joins, rows } => join(state, &base_id, &joins, rows)?,
    };
    state.staging.add(name, merged)
}

fn stack(
    datasets: &[Dataset],
    columns: StackColumns,
    add_source: bool,
    drop_duplicates: bool,
) -> AppResult<LazyFrame> {
    // Columns of the result in order of first appearance, and where each file has them.
    let mut result: Vec<(String, ColumnType)> = Vec::new();
    let mut mappings: Vec<HashMap<String, String>> = Vec::new();
    for dataset in datasets {
        let pairs = align(result.iter().map(|(name, _)| name.as_str()), names(dataset));
        let mut mapping = HashMap::new();
        for incoming in &dataset.columns {
            if let Some(target) = pairs.get(&incoming.name) {
                let entry = result.iter_mut().find(|(name, _)| name == target);
                let (_, kind) = entry.expect("aligned names come from the result");
                // A column without any values must not turn numbers into text.
                if incoming.empty_count < dataset.row_count {
                    *kind = kind.common(incoming.kind);
                }
                mapping.insert(target.clone(), incoming.name.clone());
            } else {
                result.push((incoming.name.clone(), incoming.kind));
                mapping.insert(incoming.name.clone(), incoming.name.clone());
            }
        }
        mappings.push(mapping);
    }
    if matches!(columns, StackColumns::Shared) {
        result.retain(|(name, _)| mappings.iter().all(|mapping| mapping.contains_key(name)));
        if result.is_empty() {
            return Err(AppError::invalid("These files have no columns in common."));
        }
    }

    let mut unique = UniqueNames::default();
    result.iter().for_each(|(name, _)| drop(unique.claim(name)));
    let source_column = unique.claim(SOURCE_COLUMN);

    let parts = datasets
        .iter()
        .zip(&mappings)
        .map(|(dataset, mapping)| {
            let mut selection: Vec<Expr> = result
                .iter()
                .map(|(name, kind)| {
                    let value = mapping.get(name).map_or_else(|| lit(NULL), |own| column(own));
                    value.cast(kind.to_polars()).alias(name)
                })
                .collect();
            if add_source {
                selection.push(lit(dataset.name.as_str()).alias(&source_column));
            }
            Ok(frame::scan(&dataset.path)?.select(selection))
        })
        .collect::<AppResult<Vec<_>>>()?;

    let stacked = concat(parts, UnionArgs { maintain_order: true, ..Default::default() })?;
    if !drop_duplicates {
        return Ok(stacked);
    }
    // The same row in two files is still a duplicate, so the source column does not count.
    let compared = result.iter().map(|(name, _)| column(name)).collect();
    Ok(stacked.unique_stable_generic(Some(compared), UniqueKeepStrategy::First))
}

fn join(
    state: &AppState,
    base_id: &str,
    steps: &[JoinStep],
    rows: JoinRows,
) -> AppResult<LazyFrame> {
    const KEY: &str = "__fidashy_key";
    const OTHER_KEY: &str = "__fidashy_other_key";

    if steps.is_empty() {
        return Err(AppError::invalid("Choose at least one file to join."));
    }
    let base = state.staging.get(base_id)?;
    let mut data = frame::scan(&base.path)?;
    let mut unique = UniqueNames::default();
    names(&base).for_each(|name| drop(unique.claim(name)));
    let mut key_types: HashMap<&str, ColumnType> = HashMap::new();

    for step in steps {
        let other = state.staging.get(&step.dataset_id)?;
        let base_type = match key_types.get(step.base_key.as_str()) {
            Some(kind) => *kind,
            None => key_type(&base, &step.base_key)?,
        };
        let kind = base_type.common(key_type(&other, &step.key)?);

        let mut selection = vec![column(&step.key).cast(kind.to_polars()).alias(OTHER_KEY)];
        for incoming in other.columns.iter().filter(|c| c.name != step.key) {
            let name = if names(&base).any(|n| n.eq_ignore_ascii_case(&incoming.name)) {
                unique.claim(&format!("{}_{}", incoming.name, other.name))
            } else {
                unique.claim(&incoming.name)
            };
            selection.push(column(&incoming.name).alias(name));
        }
        let how = match rows {
            JoinRows::Base => JoinType::Left,
            JoinRows::Matched => JoinType::Inner,
            JoinRows::All => JoinType::Full,
        };
        data = data
            .with_columns([column(&step.base_key).cast(kind.to_polars()).alias(KEY)])
            .join_builder()
            .with(frame::scan(&other.path)?.select(selection))
            .left_on([column(KEY)])
            .right_on([column(OTHER_KEY)])
            .how(how)
            .coalesce(JoinCoalesce::KeepColumns)
            .maintain_order(MaintainOrderJoin::LeftRight)
            .finish();
        if matches!(rows, JoinRows::All) {
            // Rows that only exist in the other file still need a value in the key column.
            data = data
                .with_columns([coalesce(&[column(KEY), column(OTHER_KEY)]).alias(&step.base_key)]);
            key_types.insert(&step.base_key, kind);
        }
        data = data.drop(by_name([KEY, OTHER_KEY], true, false));
    }
    Ok(data)
}

fn load(state: &AppState, ids: &[String]) -> AppResult<Vec<Dataset>> {
    if ids.len() < 2 {
        return Err(AppError::invalid("Merging needs at least two files."));
    }
    ids.iter().map(|id| state.staging.get(id)).collect()
}

fn names(dataset: &Dataset) -> impl Iterator<Item = &str> + Clone {
    dataset.columns.iter().map(|column| column.name.as_str())
}

fn side(dataset: &Dataset) -> AppResult<Side> {
    Ok(Side {
        frame: frame::scan(&dataset.path)?,
        columns: dataset.columns.iter().map(|c| (c.name.clone(), c.kind)).collect(),
    })
}

fn key_type(dataset: &Dataset, key: &str) -> AppResult<ColumnType> {
    dataset
        .columns
        .iter()
        .find(|column| column.name == key)
        .map(|column| column.kind)
        .ok_or_else(|| AppError::NotFound(format!("“{}” has no column “{key}”.", dataset.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze_file;
    use crate::core::testing;
    use tempfile::TempDir;

    fn stage(state: &AppState, dir: &TempDir, name: &str, content: &str) -> Dataset {
        let path = testing::write(dir, &format!("{name}.csv"), content);
        analyze_file(state, &path, None).unwrap().dataset
    }

    fn text(dataset: &Dataset) -> Vec<String> {
        dataset
            .preview
            .iter()
            .map(|row| {
                row.iter().map(|c| c.as_deref().unwrap_or("∅")).collect::<Vec<_>>().join("|")
            })
            .collect()
    }

    fn columns(dataset: &Dataset) -> Vec<&str> {
        names(dataset).collect()
    }

    #[test]
    fn stacks_similar_files() {
        let (state, dir) = testing::state();
        let a = stage(&state, &dir, "jan", "Order ID,amount\n1,5\n2,6\n");
        let b = stage(&state, &dir, "feb", "amount,order_id,note\n1.5,3,x\n6,2,y\n");
        let ids = vec![a.id.clone(), b.id.clone()];

        let suggestion = suggest(&state, &ids, None).unwrap();
        assert_eq!(suggestion.strategy, Strategy::Stack);
        assert_eq!(suggestion.shared_columns, ["Order ID", "amount"]);

        let plan = |columns, add_source, drop_duplicates| MergePlan::Stack {
            dataset_ids: ids.clone(),
            columns,
            add_source,
            drop_duplicates,
        };
        let all = merge(&state, plan(StackColumns::All, true, false), "all").unwrap();
        assert_eq!(columns(&all), ["Order ID", "amount", "note", "source_file"]);
        assert_eq!(text(&all), ["1|5.0|∅|jan", "2|6.0|∅|jan", "3|1.5|x|feb", "2|6.0|y|feb"]);

        let shared = merge(&state, plan(StackColumns::Shared, true, true), "shared").unwrap();
        assert_eq!(text(&shared), ["1|5.0|jan", "2|6.0|jan", "3|1.5|feb"]);
    }

    #[test]
    fn joins_related_files() {
        let (state, dir) = testing::state();
        let customers = stage(&state, &dir, "customers", "id,name\n1,anna\n2,ben\n4,dora\n");
        let orders = stage(
            &state,
            &dir,
            "orders",
            "order,customer_id,name\n10,1,desk\n11,2,lamp\n12,3,chair\n13,1,mat\n",
        );
        let ids = [customers.id.clone(), orders.id.clone()];

        let suggestion = suggest(&state, &ids, None).unwrap();
        assert_eq!(suggestion.strategy, Strategy::Join);
        assert_eq!(suggestion.base_id, orders.id);
        let key = &suggestion.links[0].keys[0];
        assert_eq!((key.left.as_str(), key.right.as_str()), ("customer_id", "id"));

        let joins = vec![JoinStep {
            dataset_id: customers.id.clone(),
            base_key: "customer_id".into(),
            key: "id".into(),
        }];
        let check = &check(&state, &orders.id, &joins).unwrap()[0].check;
        assert_eq!((check.left_rows, check.matched_left_rows, check.joined_rows), (4, 3, 4));
        assert_eq!((check.unmatched_right_rows, check.repeated_right_keys), (1, 0));

        let run = |rows| {
            let plan = MergePlan::Join { base_id: orders.id.clone(), joins: joins.clone(), rows };
            merge(&state, plan, "joined").unwrap()
        };
        let base = run(JoinRows::Base);
        assert_eq!(columns(&base), ["order", "customer_id", "name", "name_customers"]);
        assert_eq!(
            text(&base),
            ["10|1|desk|anna", "11|2|lamp|ben", "12|3|chair|∅", "13|1|mat|anna"]
        );
        assert_eq!(run(JoinRows::Matched).row_count, 3);
        let all = run(JoinRows::All);
        assert_eq!(all.row_count, 5);
        assert!(text(&all).contains(&"∅|4|∅|dora".to_string()));
    }

    #[test]
    fn repeated_keys_are_reported() {
        let (state, dir) = testing::state();
        let a = stage(&state, &dir, "a", "k,v\nx,1\ny,2\n,3\n");
        let b = stage(&state, &dir, "b", "k,w\nx,1\nx,2\n,3\n,4\n");
        let joins = [JoinStep { dataset_id: b.id, base_key: "k".into(), key: "k".into() }];
        let check = &check(&state, &a.id, &joins).unwrap()[0].check;
        // Empty keys never match each other.
        assert_eq!(check.repeated_right_keys, 1);
        assert_eq!((check.matched_left_rows, check.joined_rows), (1, 4));
        assert_eq!(check.unmatched_right_rows, 2);
    }

    #[test]
    fn unrelated_files_stay_separate() {
        let (state, dir) = testing::state();
        let a = stage(&state, &dir, "a", "city,people\nBerlin,1\nParis,2\n");
        let b = stage(&state, &dir, "b", "color,weight\nred,1\nblue,2\n");
        assert_eq!(suggest(&state, &[a.id, b.id], None).unwrap().strategy, Strategy::Separate);
    }
}
