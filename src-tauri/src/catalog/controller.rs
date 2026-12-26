use tauri::State;

use super::{
    model::{NewTable, SavedRows, Table},
    service,
};
use crate::core::layout::{ColumnPlace, Place};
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
pub async fn save_layout(
    state: State<'_, AppState>,
    table: String,
    place: Place,
    columns: Vec<ColumnPlace>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::save_layout(&state, &table, place, &columns)).await
}
