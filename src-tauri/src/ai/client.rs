//! The app's side of the helper.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use super::helper::ARGUMENT;
use super::protocol::{Judge, Question, Reader, Request, Response, Writer};
use super::{Process, Task, lock};
use crate::core::error::{AppError, AppResult};

/// A running helper. It ends together with the task, unless it is kept for the next one.
pub struct Helper {
    requests: ChildStdin,
    responses: BufReader<ChildStdout>,
}

impl Helper {
    /// Starts the helper and waits until the model is loaded.
    pub fn start(model: &Path, task: &Task) -> AppResult<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg(ARGUMENT)
            .arg(model)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        *lock(&task.helper) = Some(Process(child));
        let (requests, responses) = pipes.ok_or_else(gone)?;
        // The task may have been stopped before the helper could be ended with it.
        if task.is_stopped() {
            task.end_helper();
        }
        let mut helper = Self { requests, responses: BufReader::new(responses) };
        helper.expect_ready()?;
        Ok(helper)
    }

    fn send(&mut self, request: &Request) -> AppResult<()> {
        let mut line = serde_json::to_string(request).map_err(|_| gone())?;
        line.push('\n');
        self.requests.write_all(line.as_bytes()).map_err(|_| gone())
    }

    fn receive(&mut self) -> AppResult<Response> {
        let mut line = String::new();
        self.responses.read_line(&mut line).map_err(|_| gone())?;
        match serde_json::from_str(&line).map_err(|_| gone())? {
            Response::Failed(message) => Err(AppError::Internal(message)),
            response => Ok(response),
        }
    }

    fn expect_ready(&mut self) -> AppResult<()> {
        match self.receive()? {
            Response::Ready => Ok(()),
            _ => Err(gone()),
        }
    }
}

impl Judge for Helper {
    fn choose_from(&mut self, options: &[String]) -> AppResult<()> {
        self.send(&Request::Options(options.to_vec()))?;
        self.expect_ready()
    }

    fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>> {
        self.send(&Request::Questions(questions.to_vec()))?;
        match self.receive()? {
            Response::Answers(answers) if answers.len() == questions.len() => Ok(answers),
            _ => Err(gone()),
        }
    }
}

impl Writer for Helper {
    fn write(
        &mut self,
        request: &str,
        grammar: &str,
        on_text: &mut dyn FnMut(&str),
    ) -> AppResult<()> {
        self.send(&Request::Write { request: request.into(), grammar: grammar.into() })?;
        loop {
            match self.receive()? {
                Response::Text(text) => on_text(&text),
                Response::Ready => return Ok(()),
                _ => return Err(gone()),
            }
        }
    }
}

impl Reader for Helper {
    fn remember(&mut self, background: &str) -> AppResult<()> {
        self.send(&Request::Background(background.into()))?;
        self.expect_ready()
    }
}

fn gone() -> AppError {
    AppError::Internal(
        "The AI model stopped unexpectedly. The computer may not have enough free memory.".into(),
    )
}
