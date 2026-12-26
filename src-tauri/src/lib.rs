mod ai;
mod analysis;
mod browse;
mod calculate;
mod catalog;
mod categorize;
mod chart;
mod chat;
mod clean;
mod core;
mod dashboard;
mod enrich;
mod filter;
mod link;
mod merge;
mod structure;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};

use crate::ai::Ai;
use crate::browse::Views;
use crate::core::error::AppResult;
use crate::core::{AppState, database::Database, staging::Staging};

const DATABASE_FILE: &str = "fidashy.duckdb";
const MAIN_WINDOW: &str = "main";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before anything else, because the helper must not open a window or the database.
    if ai::run_if_requested() {
        return;
    }
    tauri::Builder::default()
        // DuckDB allows one process per database file, so a second start shows the open window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(open_state(app)?);
            app.manage(Views::default());
            app.manage(chat::Profiles::default());
            app.manage(open_ai(app)?);
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed) {
                window_closed(window);
            }
        })
        .invoke_handler(tauri::generate_handler![
            analysis::controller::analyze_file,
            analysis::controller::check_duplicates,
            analysis::controller::discard_datasets,
            merge::controller::suggest_merge,
            merge::controller::check_merge,
            merge::controller::merge_datasets,
            enrich::controller::match_tables,
            enrich::controller::check_enrich,
            enrich::controller::check_append,
            enrich::controller::append_to_table,
            enrich::controller::enrich_table,
            catalog::controller::list_tables,
            catalog::controller::create_table,
            catalog::controller::rename_table,
            catalog::controller::drop_table,
            catalog::controller::save_layout,
            link::controller::create_linked_table,
            link::controller::update_linked_table,
            link::controller::suggest_links,
            structure::controller::list_structures,
            structure::controller::create_structure,
            structure::controller::rename_structure,
            structure::controller::delete_structure,
            structure::controller::add_to_structure,
            structure::controller::remove_from_structure,
            structure::controller::save_positions,
            structure::controller::reset_positions,
            structure::controller::drop_column,
            structure::controller::check_column_type,
            structure::controller::change_column_type,
            clean::controller::find_duplicates,
            clean::controller::remove_duplicates,
            browse::controller::open_view,
            browse::controller::fetch_rows,
            browse::controller::close_view,
            browse::controller::locate_row,
            calculate::controller::formula_functions,
            calculate::controller::check_formula,
            calculate::controller::suggest_formula,
            calculate::controller::save_calculated_column,
            categorize::controller::list_categories,
            categorize::controller::save_category_list,
            categorize::controller::delete_category_list,
            categorize::controller::use_category_list,
            categorize::controller::suggest_categories,
            categorize::controller::count_open_rows,
            categorize::controller::categorize_rows,
            categorize::controller::categorize_with_ai,
            categorize::controller::clear_automatic_categories,
            categorize::controller::assign_category,
            categorize::controller::find_similar_rows,
            categorize::controller::show_similar_columns,
            categorize::controller::assign_similar_rows,
            categorize::controller::remember_category,
            ai::controller::ai_status,
            ai::controller::choose_ai_model,
            ai::controller::download_ai_model,
            ai::controller::remove_ai_model,
            ai::controller::stop_ai,
            chart::controller::chart_data,
            chat::controller::ask_about_table,
            filter::controller::check_filters,
            filter::controller::filter_choices,
            dashboard::controller::list_dashboards,
            dashboard::controller::create_dashboard,
            dashboard::controller::rename_dashboard,
            dashboard::controller::delete_dashboard,
            dashboard::controller::list_dashboard_filters,
            dashboard::controller::set_dashboard_filters,
            dashboard::controller::dashboard_date_slice,
            dashboard::controller::set_dashboard_date_slice,
            dashboard::controller::list_charts,
            dashboard::controller::create_chart,
            dashboard::controller::update_chart,
            dashboard::controller::delete_chart,
            dashboard::controller::place_charts,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Other windows only show rows and charts, so they close together with the main window.
fn window_closed(window: &tauri::Window) {
    let app = window.app_handle();
    if window.label() == MAIN_WINDOW {
        // The helper would only notice after its current answer that the app is gone.
        app.state::<Ai>().stop();
        for other in app.webview_windows().values() {
            let _ = other.destroy();
        }
        return;
    }
    let (state, views) =
        (app.state::<AppState>().inner().clone(), app.state::<Views>().inner().clone());
    let label = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || browse::close_all(&state, &views, &label));
}

fn open_ai(app: &tauri::App) -> AppResult<Ai> {
    Ok(Ai::new(folder(app.path().app_local_data_dir())?.join("models")))
}

fn open_state(app: &tauri::App) -> AppResult<AppState> {
    let data = folder(app.path().app_local_data_dir())?;
    let cache = folder(app.path().app_cache_dir())?;
    std::fs::create_dir_all(&data)?;
    Ok(AppState {
        db: Arc::new(Database::open(&data.join(DATABASE_FILE))?),
        staging: Arc::new(Staging::open(&cache.join("staging"))?),
    })
}

fn folder(path: tauri::Result<std::path::PathBuf>) -> AppResult<std::path::PathBuf> {
    path.map_err(|error| core::error::AppError::Internal(error.to_string()))
}
