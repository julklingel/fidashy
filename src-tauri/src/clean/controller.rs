use tauri::State;

use super::model::{DuplicateRows, DuplicatesPlan};
use super::service;
use crate::core::{AppState, error::AppResult, run_blocking};

/// Counts the rows that `remove_duplicates` would delete, and shows some of them.
#[tauri::command]
pub async fn find_duplicates(
    state: State<'_, AppState>,
    plan: DuplicatesPlan,
) -> AppResult<DuplicateRows> {
    let state = state.inner().clone();
    run_blocking(move || service::find(&state, &plan)).await
}

/// Keeps one of the rows that are the same and returns how many others were deleted.
#[tauri::command]
pub async fn remove_duplicates(state: State<'_, AppState>, plan: DuplicatesPlan) -> AppResult<u64> {
    let state = state.inner().clone();
    run_blocking(move || service::remove(&state, &plan)).await
}
