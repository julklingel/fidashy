use tauri::State;

use super::{model::Analysis, service};
use crate::core::{AppState, duplicates::DuplicateCheck, error::AppResult, run_blocking};

/// Reads one CSV file and stages it. `has_header` overrides the detected value.
#[tauri::command]
pub async fn analyze_file(
    state: State<'_, AppState>,
    path: String,
    has_header: Option<bool>,
) -> AppResult<Analysis> {
    let state = state.inner().clone();
    run_blocking(move || service::analyze_file(&state, &path, has_header)).await
}

/// Counts the rows of a staged dataset that repeat an earlier one. `compare` names the columns that
/// decide, all of them if missing.
#[tauri::command]
pub async fn check_duplicates(
    state: State<'_, AppState>,
    dataset_id: String,
    compare: Option<Vec<String>>,
) -> AppResult<DuplicateCheck> {
    let state = state.inner().clone();
    run_blocking(move || service::check_duplicates(&state, &dataset_id, compare.as_deref())).await
}

/// Forgets staged datasets that are no longer needed.
#[tauri::command]
pub async fn discard_datasets(state: State<'_, AppState>, ids: Vec<String>) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || {
        ids.iter().for_each(|id| state.staging.remove(id));
        Ok(())
    })
    .await
}
