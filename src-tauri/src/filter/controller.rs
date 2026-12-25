use tauri::State;

use super::service;
use crate::core::filters::Filter;
use crate::core::{AppState, error::AppResult, run_blocking};

/// Fails if a table cannot be filtered like this.
#[tauri::command]
pub async fn check_filters(
    state: State<'_, AppState>,
    table: String,
    filters: Vec<Filter>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::check(&state, &table, &filters)).await
}

/// The values of a column, or nothing if there are too many to choose from.
#[tauri::command]
pub async fn filter_choices(
    state: State<'_, AppState>,
    table: String,
    column: String,
) -> AppResult<Option<Vec<String>>> {
    let state = state.inner().clone();
    run_blocking(move || service::choices(&state, &table, &column)).await
}
