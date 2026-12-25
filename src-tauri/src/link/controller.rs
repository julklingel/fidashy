use tauri::State;

use super::service;
use super::suggest::{self, Match};
use crate::ai::{Ai, Helper};
use crate::core::linked::LinkedTable;
use crate::core::{AppState, error::AppResult, run_blocking};

/// Creates a linked table and returns its name.
#[tauri::command]
pub async fn create_linked_table(
    state: State<'_, AppState>,
    name: String,
    definition: LinkedTable,
) -> AppResult<String> {
    let state = state.inner().clone();
    run_blocking(move || service::create(&state, &name, &definition)).await
}

/// Changes the sources and columns of a linked table.
#[tauri::command]
pub async fn update_linked_table(
    state: State<'_, AppState>,
    name: String,
    definition: LinkedTable,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || service::update(&state, &name, &definition)).await
}

/// Lets the AI model find columns with different names that belong together. Nothing is stored.
/// Returns nothing if `stop_ai` ended it.
#[tauri::command]
pub async fn suggest_links(
    state: State<'_, AppState>,
    ai: State<'_, Ai>,
    definition: LinkedTable,
) -> AppResult<Option<Vec<Match>>> {
    let (state, ai) = (state.inner().clone(), ai.inner().clone());
    run_blocking(move || {
        let model = ai.installed()?;
        ai.run(|task| suggest::suggest(&state, &definition, task, || Helper::start(&model, task)))
    })
    .await
}
