use tauri::State;
use tauri::ipc::Channel;

use super::Ai;
use super::model::{ModelStatus, Progress};
use crate::core::{error::AppResult, run_blocking};

#[tauri::command]
pub async fn ai_model_status(ai: State<'_, Ai>) -> AppResult<ModelStatus> {
    let ai = ai.inner().clone();
    run_blocking(move || Ok(ai.status())).await
}

/// Downloads the model. Returns false if that was stopped.
#[tauri::command]
pub async fn download_ai_model(
    ai: State<'_, Ai>,
    on_progress: Channel<Progress>,
) -> AppResult<bool> {
    let ai = ai.inner().clone();
    run_blocking(move || {
        let last = std::cell::Cell::new(None);
        ai.download(|progress| {
            // The interface shows whole percents.
            let percent = progress.done * 100 / progress.total;
            if last.replace(Some(percent)) != Some(percent) {
                // The window may be gone.
                let _ = on_progress.send(progress);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn remove_ai_model(ai: State<'_, Ai>) -> AppResult<()> {
    let ai = ai.inner().clone();
    run_blocking(move || ai.remove()).await
}

/// Stops a download or a run. What is done so far stays.
#[tauri::command]
pub async fn stop_ai(ai: State<'_, Ai>) -> AppResult<()> {
    let ai = ai.inner().clone();
    run_blocking(move || {
        ai.stop();
        Ok(())
    })
    .await
}
