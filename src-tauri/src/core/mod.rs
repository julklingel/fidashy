//! Building blocks shared by every feature. Nothing in here knows about a specific feature.

pub mod calculated;
pub mod categories;
pub mod charts;
pub mod columns;
pub mod convert;
pub mod database;
pub mod duplicates;
pub mod error;
pub mod filters;
pub mod formula;
pub mod frame;
pub mod grammar;
pub mod layout;
pub mod linked;
pub mod matching;
pub mod periods;
pub mod samples;
pub mod staging;
pub mod structures;

use std::sync::Arc;

use database::Database;
use error::{AppError, AppResult};
use staging::Staging;

/// Everything a feature service needs. Cheap to clone, so it can move into background tasks.
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub staging: Arc<Staging>,
}

/// Runs CPU- or IO-heavy work off the async runtime, so the window stays responsive.
pub async fn run_blocking<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| AppError::Internal(format!("Background task failed: {error}")))?
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// A state backed by a real database file and staging folder in a temporary directory.
    pub fn state() -> (AppState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState {
            // The file name matters, because DuckDB derives the name of the database from it.
            db: Arc::new(Database::open(&dir.path().join(crate::DATABASE_FILE)).unwrap()),
            staging: Arc::new(Staging::open(&dir.path().join("staging")).unwrap()),
        };
        (state, dir)
    }

    pub fn write(dir: &tempfile::TempDir, name: &str, content: &str) -> String {
        let path = dir.path().join(name);
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Reads a whole table as text, in stored order.
    pub fn rows(state: &AppState, sql: &str) -> Vec<Vec<Option<String>>> {
        let connection = state.db.reader().unwrap();
        let mut statement = connection.prepare(sql).unwrap();
        let mut rows = statement.query([]).unwrap();
        let width = rows.as_ref().unwrap().column_count();
        let mut result = Vec::new();
        while let Some(row) = rows.next().unwrap() {
            result.push((0..width).map(|i| row.get(i).unwrap()).collect());
        }
        result
    }
}
