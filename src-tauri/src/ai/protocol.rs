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

/// Writes several texts about the same thing.
pub trait Reader: Writer {
    /// Everything that is written afterwards continues this text. It is read only once, which is what
    /// takes longest without a graphics chip.
    fn remember(&mut self, background: &str) -> AppResult<()>;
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
    Background(String),
    Write { request: String, grammar: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    /// The model is loaded, the options are set, the background is read, or a text is finished.
    Ready,
    /// The next part of a text.
    Text(String),
    Answers(Vec<Vec<f32>>),
    /// Written for the user.
    Failed(String),
}

/// Lets several runs in a test share a model, because loading it takes long.
#[cfg(test)]
impl<W: Writer + ?Sized> Writer for &mut W {
    fn write(
        &mut self,
        request: &str,
        grammar: &str,
        on_text: &mut dyn FnMut(&str),
    ) -> AppResult<()> {
        (**self).write(request, grammar, on_text)
    }
}
