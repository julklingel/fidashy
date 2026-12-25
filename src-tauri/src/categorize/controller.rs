use tauri::State;

use super::model::{Categories, Categorization, RowPlace, RunOutcome, SimilarRows};
use super::{lists, rows};
use crate::core::{AppState, error::AppResult, run_blocking};

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>) -> AppResult<Categories> {
    let state = state.inner().clone();
    run_blocking(move || lists::list(&state)).await
}

/// Stores a list of categories and uses it for a table.
#[tauri::command]
pub async fn save_categories(
    state: State<'_, AppState>,
    categorization: Categorization,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || lists::save(&state, &categorization)).await
}

/// Counts the rows without a category.
#[tauri::command]
pub async fn count_open_rows(state: State<'_, AppState>, table: String) -> AppResult<u64> {
    let state = state.inner().clone();
    run_blocking(move || rows::count_open(&state, &table)).await
}

/// Fills in the category of rows that have none, as far as it is known.
#[tauri::command]
pub async fn categorize_rows(state: State<'_, AppState>, table: String) -> AppResult<RunOutcome> {
    let state = state.inner().clone();
    run_blocking(move || rows::categorize(&state, &table)).await
}

#[tauri::command]
pub async fn clear_automatic_categories(
    state: State<'_, AppState>,
    table: String,
) -> AppResult<u64> {
    let state = state.inner().clone();
    run_blocking(move || rows::clear_automatic(&state, &table)).await
}

/// Sets the category of one row, or removes it.
#[tauri::command]
pub async fn assign_category(
    state: State<'_, AppState>,
    place: RowPlace,
    entry_id: Option<String>,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || rows::assign(&state, &place, entry_id.as_deref())).await
}

/// Finds rows that may need the category of a row as well.
#[tauri::command]
pub async fn find_similar_rows(
    state: State<'_, AppState>,
    place: RowPlace,
    entry_id: String,
) -> AppResult<SimilarRows> {
    let state = state.inner().clone();
    run_blocking(move || rows::find_similar(&state, &place, &entry_id)).await
}

/// Gives all rows of some kinds a category, except for single ones.
#[tauri::command]
pub async fn assign_similar_rows(
    state: State<'_, AppState>,
    table: String,
    entry_id: String,
    patterns: Vec<String>,
    except: Vec<u64>,
) -> AppResult<u64> {
    let state = state.inner().clone();
    run_blocking(move || rows::assign_similar(&state, &table, &entry_id, &patterns, &except)).await
}

#[tauri::command]
pub async fn remember_category(
    state: State<'_, AppState>,
    table: String,
    entry_id: String,
    pattern: String,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || rows::remember(&state, &table, &entry_id, &pattern)).await
}
