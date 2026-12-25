use tauri::State;

use super::model::{Query, RowPlace, View};
use super::service::{self, Views};
use crate::core::{AppState, error::AppResult, run_blocking};

/// Prepares a query. Sorting and filtering happen once here, not again for every page.
#[tauri::command]
pub async fn open_view(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    views: State<'_, Views>,
    query: Query,
) -> AppResult<View> {
    let (state, views) = (state.inner().clone(), views.inner().clone());
    run_blocking(move || service::open(&state, &views, window.label(), &query)).await
}

/// Reads rows by position, as display text in the column order of the table.
#[tauri::command]
pub async fn fetch_rows(
    state: State<'_, AppState>,
    views: State<'_, Views>,
    view_id: String,
    offset: u64,
    limit: u64,
) -> AppResult<Vec<Vec<Option<String>>>> {
    let (state, views) = (state.inner().clone(), views.inner().clone());
    run_blocking(move || service::fetch(&state, &views, &view_id, offset, limit)).await
}

/// Finds the stored row at a position of a view.
#[tauri::command]
pub async fn locate_row(
    state: State<'_, AppState>,
    views: State<'_, Views>,
    view_id: String,
    position: u64,
) -> AppResult<RowPlace> {
    let (state, views) = (state.inner().clone(), views.inner().clone());
    run_blocking(move || service::locate(&state, &views, &view_id, position)).await
}

#[tauri::command]
pub async fn close_view(
    state: State<'_, AppState>,
    views: State<'_, Views>,
    view_id: String,
) -> AppResult<()> {
    let (state, views) = (state.inner().clone(), views.inner().clone());
    run_blocking(move || service::close(&state, &views, &view_id)).await
}
