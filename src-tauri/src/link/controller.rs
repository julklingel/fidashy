use tauri::State;

use super::service;
use crate::core::linked::LinkedTable;
use crate::core::{AppState, error::AppResult, run_blocking};

/// Creates a linked table and returns its name.
#[tauri::command]
pub async fn create_linked_table(
    state: State<'_, AppState>,
    name: String,
    definition: LinkedTable,
) -> AppResult<String> {
    let state = state.inner().clone();
    run_blocking(move || service::create(&state, &name, &definition)).await
}

/// Changes the sources and columns of a linked table.
#[tauri::command]
pub async fn update_linked_table(
    state: State<'_, AppState>,
    name: String,
    definition: LinkedTable,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::update(&state, &name, &definition)).await
}
