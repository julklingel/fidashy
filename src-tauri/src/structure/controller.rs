use tauri::State;

use super::{
    model::{TypeChange, TypeCheck},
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
