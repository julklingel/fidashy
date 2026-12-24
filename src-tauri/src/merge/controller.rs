use tauri::State;

use super::model::{JoinStep, MergePlan, StepCheck, Suggestion};
use super::service;
use crate::core::{AppState, error::AppResult, run_blocking, staging::Dataset};

/// Proposes how to merge datasets. `base_id` asks for join keys relative to a specific dataset.
#[tauri::command]
pub async fn suggest_merge(
    state: State<'_, AppState>,
    dataset_ids: Vec<String>,
    base_id: Option<String>,
) -> AppResult<Suggestion> {
    let state = state.inner().clone();
    run_blocking(move || service::suggest(&state, &dataset_ids, base_id.as_deref())).await
}

/// Predicts how many rows match for each step of a join.
#[tauri::command]
pub async fn check_merge(
    state: State<'_, AppState>,
    base_id: String,
    joins: Vec<JoinStep>,
) -> AppResult<Vec<StepCheck>> {
    let state = state.inner().clone();
    run_blocking(move || service::check(&state, &base_id, &joins)).await
}

/// Runs the merge and stages the result as a new dataset.
#[tauri::command]
pub async fn merge_datasets(
    state: State<'_, AppState>,
    plan: MergePlan,
    name: String,
) -> AppResult<Dataset> {
    let state = state.inner().clone();
    run_blocking(move || service::merge(&state, plan, &name)).await
}
