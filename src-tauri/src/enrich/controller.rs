use tauri::State;

use super::model::{EnrichPlan, Outcome, TableMatch};
use super::service;
use crate::core::{AppState, error::AppResult, matching::JoinCheck, run_blocking};

/// Compares a staged dataset with every table, best fit first.
#[tauri::command]
pub async fn match_tables(
    state: State<'_, AppState>,
    dataset_id: String,
) -> AppResult<Vec<TableMatch>> {
    let state = state.inner().clone();
    run_blocking(move || service::match_tables(&state, &dataset_id)).await
}

/// Predicts how many rows match on a key.
#[tauri::command]
pub async fn check_enrich(
    state: State<'_, AppState>,
    dataset_id: String,
    table: String,
    table_key: String,
    dataset_key: String,
) -> AppResult<JoinCheck> {
    let state = state.inner().clone();
    run_blocking(move || service::check(&state, &dataset_id, &table, &table_key, &dataset_key))
        .await
}

/// Adds the rows of a dataset to the end of a table.
#[tauri::command]
pub async fn append_to_table(
    state: State<'_, AppState>,
    dataset_id: String,
    table: String,
) -> AppResult<Outcome> {
    let state = state.inner().clone();
    run_blocking(move || service::append(&state, &dataset_id, &table)).await
}

/// Matches rows on a key and adds values from the dataset to them.
#[tauri::command]
pub async fn enrich_table(state: State<'_, AppState>, plan: EnrichPlan) -> AppResult<Outcome> {
    let state = state.inner().clone();
    run_blocking(move || service::enrich(&state, &plan)).await
}
