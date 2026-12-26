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

use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

pub use client::Helper;
pub use helper::run_if_requested;
#[cfg(test)]
pub use helper::with_model;
pub use protocol::{Example, Judge, Question, Writer};

use crate::core::error::{AppError, AppResult};

/// Where the models are, and what is being done with it. Cheap to clone.
#[derive(Clone)]
pub struct Ai {
    folder: PathBuf,
    /// There is only one at a time, because the model takes the whole computer.
    task: Arc<Mutex<Option<Task>>>,
}

/// Something that takes long and can be stopped: a download, or a run of the model.
#[derive(Clone, Default)]
pub struct Task {
    stopped: Arc<AtomicBool>,
    helper: Arc<Mutex<Option<Child>>>,
}

impl Task {
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.end_helper();
    }

    /// The helper goes away with the task, and at once instead of after its current answer.
    fn end_helper(&self) {
        if let Some(mut child) = lock(&self.helper).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Ai {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, task: Arc::default() }
    }

    /// Runs a task, unless there is one already.
    pub fn run<T>(&self, work: impl FnOnce(&Task) -> AppResult<T>) -> AppResult<T> {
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
