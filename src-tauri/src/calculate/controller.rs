use tauri::State;

use super::{
    model::{CalculatedColumn, FormulaCheck},
    service,
};
use crate::core::formula::{FUNCTIONS, Function};
use crate::core::{AppState, error::AppResult, run_blocking};

/// The functions that formulas can use.
#[tauri::command]
pub fn formula_functions() -> &'static [Function] {
    FUNCTIONS
}

/// Tries a formula on the first rows. Fails with an explanation if there is a mistake in it.
#[tauri::command]
pub async fn check_formula(
    state: State<'_, AppState>,
    column: CalculatedColumn,
) -> AppResult<FormulaCheck> {
    let state = state.inner().clone();
    run_blocking(move || service::check(&state, &column)).await
}

/// Adds a calculated column or changes one. Returns its name.
#[tauri::command]
pub async fn save_calculated_column(
    state: State<'_, AppState>,
    column: CalculatedColumn,
) -> AppResult<String> {
    let state = state.inner().clone();
    run_blocking(move || service::save(&state, &column)).await
}
