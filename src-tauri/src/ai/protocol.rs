//! What the app and the helper tell each other, as one line of JSON per message.

use serde::{Deserialize, Serialize};

use crate::core::error::AppResult;

/// Picks one of several options for a text. Tests have one that needs no model.
pub trait Judge {
    /// Sets the options of all questions that follow. `task` says what to choose, and comes right
    /// before the list.
    fn choose_from(&mut self, task: &str, options: &[String]) -> AppResult<()>;

    /// Returns for each question how likely each option is. The last number is for “none of them”.
    fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>>;
}

/// Writes a text in a given form.
pub trait Writer {
    /// `grammar` is in the GBNF format of llama.cpp. Hands over the text while it is being written.
    fn write(
        &mut self,
        request: &str,
        grammar: &str,
        on_text: &mut dyn FnMut(&str),
    ) -> AppResult<()>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    /// Similar texts whose option is known.
    pub examples: Vec<Example>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Example {
    pub text: String,
    /// Index of the option.
    pub option: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Options { task: String, options: Vec<String> },
    Questions(Vec<Question>),
    Write { request: String, grammar: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    /// The model is loaded, the options are set, or a text is finished.
    Ready,
    /// The next part of a text.
    Text(String),
    Answers(Vec<Vec<f32>>),
    /// Written for the user.
    Failed(String),
}
