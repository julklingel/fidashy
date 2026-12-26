use tauri::State;
use tauri::ipc::Channel;

use super::model::{
    AiProgress, Categories, Categorization, Category, CategoryList, RowPlace, RunOutcome,
    SimilarRows,
};
use super::{lists, rows, run, suggest};
use crate::ai::{Ai, Helper};
use crate::core::{AppState, error::AppResult, run_blocking};

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>) -> AppResult<Categories> {
    let state = state.inner().clone();
    run_blocking(move || lists::list(&state)).await
}

#[tauri::command]
pub async fn save_category_list(state: State<'_, AppState>, list: CategoryList) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || lists::save(&state, &list)).await
}

#[tauri::command]
pub async fn delete_category_list(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || lists::delete(&state, &id)).await
}

/// Uses a list of categories for a table.
#[tauri::command]
pub async fn use_category_list(
    state: State<'_, AppState>,
    categorization: Categorization,
) -> AppResult<()> {
    let state = state.inner().clone();
    run_blocking(move || lists::assign_to_table(&state, &categorization)).await
}

/// Lets the AI model suggest categories for a table, in addition to the existing ones. Nothing is
/// stored. Returns false if `stop_ai` ended it.
#[tauri::command]
pub async fn suggest_categories(
    state: State<'_, AppState>,
    ai: State<'_, Ai>,
    table: String,
    existing: Vec<Category>,
    on_category: Channel<Category>,
) -> AppResult<bool> {
    let (state, ai) = (state.inner().clone(), ai.inner().clone());
    run_blocking(move || {
        let model = ai.installed()?;
        ai.run(|task| {
            let start = || Helper::start(&model, task);
            suggest::suggest(&state, &table, &existing, task, start, |category| {
                // The window may be gone.
                let _ = on_category.send(category);
            })
        })
    })
    .await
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

/// Lets the AI model sort the rows that are still open. This can take long, and `stop_ai` ends it.
#[tauri::command]
pub async fn categorize_with_ai(
    state: State<'_, AppState>,
    ai: State<'_, Ai>,
    table: String,
    on_progress: Channel<AiProgress>,
) -> AppResult<AiProgress> {
    let (state, ai) = (state.inner().clone(), ai.inner().clone());
    run_blocking(move || {
        let model = ai.installed()?;
        ai.run(|task| {
            run::run(
                &state,
                &table,
                task,
                || Helper::start(&model, task),
                |progress| {
                    // The window may be gone.
                    let _ = on_progress.send(progress);
                },
            )
        })
    })
    .await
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

/// Remembers which columns to show of similar rows, and reads them for the rows that are shown now.
#[tauri::command]
pub async fn show_similar_columns(
    state: State<'_, AppState>,
    table: String,
    columns: Vec<String>,
    rows: Vec<u64>,
) -> AppResult<Vec<Vec<Option<String>>>> {
    let state = state.inner().clone();
    run_blocking(move || rows::show_columns(&state, &table, &columns, &rows)).await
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
