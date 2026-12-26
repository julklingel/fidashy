use tauri::State;

use super::model::{Chart, ChartContent, ChartPlace, Dashboard, DateSlice, Place, TableFilters};
use super::service;
use crate::core::filters::Filter;
use crate::core::{AppState, error::AppResult, run_blocking};

#[tauri::command]
pub async fn list_dashboards(state: State<'_, AppState>) -> AppResult<Vec<Dashboard>> {
    let state = state.inner().clone();
    run_blocking(move || service::list(&state)).await
}

#[tauri::command]
pub async fn create_dashboard(state: State<'_, AppState>, name: String) -> AppResult<Dashboard> {
    let state = state.inner().clone();
    run_blocking(move || service::create(&state, &name)).await
}

#[tauri::command]
pub async fn rename_dashboard(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::rename(&state, &id, &name)).await
}

/// Deletes a dashboard with its charts. The connected tables stay as they are.
#[tauri::command]
pub async fn delete_dashboard(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::delete(&state, &id)).await
}

#[tauri::command]
pub async fn list_dashboard_filters(
    state: State<'_, AppState>,
    dashboard_id: String,
) -> AppResult<Vec<TableFilters>> {
    let state = state.inner().clone();
    run_blocking(move || service::list_filters(&state, &dashboard_id)).await
}

/// Filters all charts of a dashboard that show the table.
#[tauri::command]
pub async fn set_dashboard_filters(
    state: State<'_, AppState>,
    dashboard_id: String,
    table: String,
    filters: Vec<Filter>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::set_filters(&state, &dashboard_id, &table, &filters)).await
}

#[tauri::command]
pub async fn dashboard_date_slice(
    state: State<'_, AppState>,
    dashboard_id: String,
) -> AppResult<DateSlice> {
    let state = state.inner().clone();
    run_blocking(move || service::date_slice(&state, &dashboard_id)).await
}

/// Limits all charts of a dashboard to a period.
#[tauri::command]
pub async fn set_dashboard_date_slice(
    state: State<'_, AppState>,
    dashboard_id: String,
    slice: DateSlice,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::set_date_slice(&state, &dashboard_id, &slice)).await
}

#[tauri::command]
pub async fn list_charts(
    state: State<'_, AppState>,
    dashboard_id: String,
) -> AppResult<Vec<Chart>> {
    let state = state.inner().clone();
    run_blocking(move || service::list_charts(&state, &dashboard_id)).await
}

#[tauri::command]
pub async fn create_chart(
    state: State<'_, AppState>,
    dashboard_id: String,
    content: ChartContent,
    place: Place,
) -> AppResult<Chart> {
    let state = state.inner().clone();
    run_blocking(move || service::create_chart(&state, &dashboard_id, content, place)).await
}

#[tauri::command]
pub async fn update_chart(
    state: State<'_, AppState>,
    id: String,
    content: ChartContent,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::update_chart(&state, &id, &content)).await
}

#[tauri::command]
pub async fn delete_chart(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::delete_chart(&state, &id)).await
}

/// Remembers where charts are after dragging or resizing one of them.
#[tauri::command]
pub async fn place_charts(state: State<'_, AppState>, places: Vec<ChartPlace>) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::place_charts(&state, &places)).await
}
