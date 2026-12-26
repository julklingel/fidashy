use tauri::State;

use super::{
    arrange,
    model::{Structure, TablePosition, TypeChange, TypeCheck},
    service,
};
use crate::core::{AppState, error::AppResult, run_blocking};

/// Deletes a column. From a linked table, only the column with its links disappears.
#[tauri::command]
pub async fn drop_column(
    state: State<'_, AppState>,
    table: String,
    column: String,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::drop_column(&state, &table, &column)).await
}

/// Counts the values that would not survive a change of type.
#[tauri::command]
pub async fn check_column_type(
    state: State<'_, AppState>,
    change: TypeChange,
) -> AppResult<TypeCheck> {
    let state = state.inner().clone();
    run_blocking(move || service::check_type(&state, &change)).await
}

#[tauri::command]
pub async fn change_column_type(state: State<'_, AppState>, change: TypeChange) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::change_type(&state, &change)).await
}

#[tauri::command]
pub async fn list_structures(state: State<'_, AppState>) -> AppResult<Vec<Structure>> {
    let state = state.inner().clone();
    run_blocking(move || arrange::list(&state)).await
}

#[tauri::command]
pub async fn create_structure(state: State<'_, AppState>, name: String) -> AppResult<Structure> {
    let state = state.inner().clone();
    run_blocking(move || arrange::create(&state, &name)).await
}

#[tauri::command]
pub async fn rename_structure(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::rename(&state, &id, &name)).await
}

/// Deletes a structure. Its tables stay as they are.
#[tauri::command]
pub async fn delete_structure(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::delete(&state, &id)).await
}

#[tauri::command]
pub async fn add_to_structure(
    state: State<'_, AppState>,
    id: String,
    tables: Vec<String>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::add_tables(&state, &id, &tables)).await
}

/// Takes a table out of a structure, but does not delete it.
#[tauri::command]
pub async fn remove_from_structure(
    state: State<'_, AppState>,
    id: String,
    table: String,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::remove_table(&state, &id, &table)).await
}

#[tauri::command]
pub async fn save_positions(
    state: State<'_, AppState>,
    id: String,
    tables: Vec<TablePosition>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::save_positions(&state, &id, &tables)).await
}

#[tauri::command]
pub async fn reset_positions(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || arrange::reset_positions(&state, &id)).await
}
