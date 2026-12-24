use tauri::State;
use tauri::ipc::Channel;

use super::model::{AppendPlan, EnrichPlan, MatchProgress, Outcome, TableMatch};
use super::service;
use crate::core::{
    AppState, duplicates::DuplicateCheck, error::AppResult, matching::JoinCheck, run_blocking,
};

/// Compares a staged dataset with every table, best fit first.
#[tauri::command]
pub async fn match_tables(
    state: State<'_, AppState>,
    dataset_id: String,
    on_progress: Channel<MatchProgress>,
) -> AppResult<Vec<TableMatch>> {
    let state = state.inner().clone();
    run_blocking(move || {
        // Progress is only for show, so a closed window is no reason to fail.
        service::match_tables(&state, &dataset_id, |progress| drop(on_progress.send(progress)))
    })
    .await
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

/// Predicts how many rows of a dataset are new to a table.
#[tauri::command]
pub async fn check_append(
    state: State<'_, AppState>,
    plan: AppendPlan,
) -> AppResult<DuplicateCheck> {
    let state = state.inner().clone();
    run_blocking(move || service::check_append(&state, &plan)).await
}

/// Adds the rows of a dataset to the end of a table, all of them or only new ones.
#[tauri::command]
pub async fn append_to_table(state: State<'_, AppState>, plan: AppendPlan) -> AppResult<Outcome> {
    let state = state.inner().clone();
    run_blocking(move || service::append(&state, &plan)).await
}

/// Matches rows on a key and adds values from the dataset to them.
#[tauri::command]
pub async fn enrich_table(state: State<'_, AppState>, plan: EnrichPlan) -> AppResult<Outcome> {
    let state = state.inner().clone();
    run_blocking(move || service::enrich(&state, &plan)).await
}
