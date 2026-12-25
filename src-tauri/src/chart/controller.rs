use tauri::State;

use super::{model::ChartData, service};
use crate::core::{AppState, charts::ChartSpec, error::AppResult, run_blocking};

/// Reads the current data of a chart.
#[tauri::command]
pub async fn chart_data(state: State<'_, AppState>, spec: ChartSpec) -> AppResult<ChartData> {
    let state = state.inner().clone();
    run_blocking(move || service::data(&state, &spec)).await
}
