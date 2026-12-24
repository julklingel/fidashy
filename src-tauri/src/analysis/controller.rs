use tauri::State;

use super::{model::Analysis, service};
use crate::core::{AppState, error::AppResult, run_blocking};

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
