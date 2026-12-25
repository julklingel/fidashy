use tauri::State;

use super::{
    model::{NewTable, SavedRows, Table, TablePosition},
    service,
};
use crate::core::layout::ColumnPlace;
use crate::core::{AppState, error::AppResult, run_blocking};

#[tauri::command]
pub async fn list_tables(state: State<'_, AppState>) -> AppResult<Vec<Table>> {
    let state = state.inner().clone();
    run_blocking(move || service::list_tables(&state)).await
}

/// Saves a staged dataset as a new table.
#[tauri::command]
pub async fn create_table(state: State<'_, AppState>, table: NewTable) -> AppResult<SavedRows> {
    let state = state.inner().clone();
    run_blocking(move || service::create_table(&state, &table)).await
}

#[tauri::command]
pub async fn rename_table(state: State<'_, AppState>, from: String, to: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::rename_table(&state, &from, &to)).await
}

#[tauri::command]
pub async fn drop_table(state: State<'_, AppState>, name: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::drop_table(&state, &name)).await
}

#[tauri::command]
pub async fn save_positions(
    state: State<'_, AppState>,
    tables: Vec<TablePosition>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::save_positions(&state, &tables)).await
}

#[tauri::command]
pub async fn reset_positions(state: State<'_, AppState>) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::reset_positions(&state)).await
}

#[tauri::command]
pub async fn save_layout(
    state: State<'_, AppState>,
    table: String,
    columns: Vec<ColumnPlace>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::save_layout(&state, &table, &columns)).await
}
