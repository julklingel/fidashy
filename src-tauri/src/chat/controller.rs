use std::sync::{Arc, Mutex, PoisonError};

use tauri::State;
use tauri::ipc::Channel;

use super::model::{ChatRequest, Reply, Step};
use super::profile::Profile;
use super::service;
use crate::ai::Ai;
use crate::core::{AppState, error::AppResult, run_blocking};

/// What is known about the table of the last question, until something in the database changes.
#[derive(Clone, Default)]
pub struct Profiles(Arc<Mutex<Option<Known>>>);

struct Known {
    table: String,
    dates: Option<String>,
    version: u64,
    profile: Arc<Profile>,
}

/// Answers a question about a table. Returns nothing if it was stopped. `version` is another number
/// after each change in the database.
#[tauri::command]
pub async fn ask_about_table(
    state: State<'_, AppState>,
    ai: State<'_, Ai>,
    profiles: State<'_, Profiles>,
    request: ChatRequest,
    version: u64,
    on_step: Channel<Step>,
) -> AppResult<Option<Reply>> {
    let (state, ai) = (state.inner().clone(), ai.inner().clone());
    let profiles = profiles.inner().clone();
    run_blocking(move || {
        // The window may be gone.
        let on_step = |step| {
            let _ = on_step.send(step);
        };
        on_step(Step::ReadTable);
        let connection = state.db.reader()?;
        let profile = profiles.get(&connection, &request, version)?;
        on_step(Step::PrepareModel);
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let mut was_stopped = false;
        let result = ai.converse(|task, helper| {
            let result = service::answer(&connection, &profile, &request, &today, helper, &on_step);
            // Stopping ends the helper, which looks like a failure from here.
            was_stopped = task.is_stopped();
            result
        });
        if was_stopped { Ok(None) } else { result.map(Some) }
    })
    .await
}

impl Profiles {
    fn get(
        &self,
        connection: &duckdb::Connection,
        request: &ChatRequest,
        version: u64,
    ) -> AppResult<Arc<Profile>> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = known.as_ref()
            && known.table == request.table
            && known.dates == request.date_column
            && known.version == version
        {
            return Ok(known.profile.clone());
        }
        let dates = request.date_column.clone();
        let profile = Arc::new(Profile::read(connection, &request.table, dates.as_deref())?);
        let table = request.table.clone();
        *known = Some(Known { table, dates, version, profile: profile.clone() });
        Ok(profile)
    }
}
