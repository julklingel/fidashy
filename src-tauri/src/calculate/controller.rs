use tauri::State;

use super::{
    model::{CalculatedColumn, FormulaCheck},
    service, suggest,
};
use crate::ai::{Ai, Helper};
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

/// Lets the AI model write the formula that the user described. Nothing is stored. Returns nothing if
/// `stop_ai` ended it.
#[tauri::command]
pub async fn suggest_formula(
    state: State<'_, AppState>,
    ai: State<'_, Ai>,
    column: CalculatedColumn,
    wish: String,
) -> AppResult<Option<String>> {
    let (state, ai) = (state.inner().clone(), ai.inner().clone());
    run_blocking(move || {
        let model = ai.installed()?;
        ai.run(|task| {
            suggest::suggest(&state, &column, &wish, task, || Helper::start(&model, task))
        })
    })
    .await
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
