//! What the app and the helper tell each other, as one line of JSON per message.

use serde::{Deserialize, Serialize};

use crate::core::error::AppResult;

/// Picks one of several options for a text. Tests have one that needs no model.
pub trait Judge {
    /// Sets the options of all questions that follow.
    fn choose_from(&mut self, options: &[String]) -> AppResult<()>;

    /// Returns for each question how likely each option is. The last number is for “none of them”.
    fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>>;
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
    Options(Vec<String>),
    Questions(Vec<Question>),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    /// The model is loaded, or the options are set.
    Ready,
    Answers(Vec<Vec<f32>>),
    /// Written for the user.
    Failed(String),
}
