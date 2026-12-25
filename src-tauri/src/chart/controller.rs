use tauri::State;

use super::{model::ChartData, service};
use crate::core::charts::ChartSpec;
use crate::core::filters::Filter;
use crate::core::{AppState, error::AppResult, run_blocking};

/// Reads the current data of a chart.
#[tauri::command]
pub async fn chart_data(state: State<'_, AppState>, spec: ChartSpec) -> AppResult<ChartData> {
    let state = state.inner().clone();
    run_blocking(move || service::data(&state, &spec)).await
}

/// Fails if a table cannot be filtered like this.
#[tauri::command]
pub async fn check_filters(
    state: State<'_, AppState>,
    table: String,
    filters: Vec<Filter>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::check_filters(&state, &table, &filters)).await
}
