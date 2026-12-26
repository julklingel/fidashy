//! Runs a language model on the user's computer. It picks from a list of options, or writes a text
//! whose form is given. Nothing that it reads leaves the computer.
//!
//! There are several models to choose from (`catalog.rs`), and one of them does the work.
//!
//! The model lives in a process of its own: the app starts itself again as a helper. A crash of the
//! model cannot take the app down, and its memory is free again as soon as the helper is gone.

mod catalog;
mod client;
pub mod controller;
mod download;
mod helper;
mod model;
mod protocol;

use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub use client::Helper;
pub use helper::run_if_requested;
#[cfg(test)]
pub use helper::with_model;
pub use protocol::{Example, Judge, Question, Reader, Writer};

use crate::core::error::{AppError, AppResult};

/// Where the models are, and what is being done with it. Cheap to clone.
#[derive(Clone)]
pub struct Ai {
    folder: PathBuf,
    /// There is only one at a time, because the model takes the whole computer.
    task: Arc<Mutex<Option<Task>>>,
    kept: Arc<Mutex<Option<Kept>>>,
}

/// Loading a model takes long, so a conversation keeps it for a while after each answer.
struct Kept {
    model: PathBuf,
    helper: Helper,
    process: Process,
    since: Instant,
}

/// The process of a helper. It ends at once when this is dropped, not after its current answer.
struct Process(Child);

impl Process {
    fn is_running(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How long the memory stays in use after the last answer.
const KEEP: Duration = Duration::from_secs(5 * 60);

/// Something that takes long and can be stopped: a download, or a run of the model.
#[derive(Clone, Default)]
pub struct Task {
    stopped: Arc<AtomicBool>,
    helper: Arc<Mutex<Option<Process>>>,
}

impl Task {
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.end_helper();
    }

    fn end_helper(&self) {
        drop(lock(&self.helper).take());
    }
}

impl Ai {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, task: Arc::default(), kept: Arc::default() }
    }

    /// Runs a task, unless there is one already.
    pub fn run<T>(&self, work: impl FnOnce(&Task) -> AppResult<T>) -> AppResult<T> {
        self.start(|task| {
            // There may not be enough memory for two.
            drop(lock(&self.kept).take());
            work(task)
        })
    }

    /// Like `run`, but the helper stays for a while, so that the next question gets a quick answer.
    pub fn converse<T>(
        &self,
        work: impl FnOnce(&Task, &mut Helper) -> AppResult<T>,
    ) -> AppResult<T> {
        self.start(|task| {
            let model = self.installed()?;
            let mut helper = match self.take_kept(&model, task) {
                Some(helper) => helper,
                None => Helper::start(&model, task)?,
            };
            let result = work(task, &mut helper)?;
            // It is gone if the task was stopped.
            if let Some(process) = lock(&task.helper).take() {
                self.keep(Kept { model, helper, process, since: Instant::now() });
            }
            Ok(result)
        })
    }

    /// Hands the helper of the last conversation to a task, if it has the right model.
    fn take_kept(&self, model: &Path, task: &Task) -> Option<Helper> {
        let mut kept = lock(&self.kept).take()?;
        if kept.model != model || !kept.process.is_running() {
            return None;
        }
        *lock(&task.helper) = Some(kept.process);
        Some(kept.helper)
    }

    fn keep(&self, kept: Kept) {
        *lock(&self.kept) = Some(kept);
        let place = self.kept.clone();
        std::thread::spawn(move || {
            std::thread::sleep(KEEP);
            let mut kept = lock(&place);
            // It may have been used again since.
            if kept.as_ref().is_some_and(|kept| kept.since.elapsed() >= KEEP) {
                kept.take();
            }
        });
    }

    fn start<T>(&self, work: impl FnOnce(&Task) -> AppResult<T>) -> AppResult<T> {
        let task = {
            let mut current = lock(&self.task);
            if current.is_some() {
                return Err(AppError::invalid("The AI model is already busy."));
            }
            current.insert(Task::default()).clone()
        };
        let _end = End(self);
        work(&task)
    }

    pub fn stop(&self) {
        drop(lock(&self.kept).take());
        if let Some(task) = lock(&self.task).as_ref() {
            task.stop();
        }
    }
}

/// Ends the task even if its work panics. Otherwise the model would stay busy forever.
struct End<'a>(&'a Ai);

impl Drop for End<'_> {
    fn drop(&mut self) {
        if let Some(task) = lock(&self.0.task).take() {
            task.end_helper();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_one_thing_at_a_time() {
        let ai = Ai::new(PathBuf::new());
        ai.run(|task| {
            assert!(ai.run(|_| Ok(())).is_err());
            assert!(!task.is_stopped());
            ai.stop();
            assert!(task.is_stopped());
            Ok(())
        })
        .unwrap();
        let failed = std::panic::catch_unwind(|| ai.run(|_| -> AppResult<()> { panic!("oh") }));
        assert!(failed.is_err());
        assert!(!ai.run(|task| Ok(task.is_stopped())).unwrap());
    }
}
