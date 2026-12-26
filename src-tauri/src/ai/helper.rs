//! The helper process. It loads the model, answers what the app asks on standard input, and ends
//! when the app closes that.

use std::io::{BufRead, Write};
use std::num::NonZeroU32;
use std::path::Path;

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;

use super::protocol::{Judge, Question, Reader, Request, Response, Writer};
use crate::core::error::{AppError, AppResult};

/// The app starts itself with this argument and the path of the model.
pub const ARGUMENT: &str = "--fidashy-model-helper";

/// Questions that are answered in one go. They share the memory for the context.
const PARALLEL: usize = 8;
/// Tokens that fit into the context, for the options and all questions of one go.
const CONTEXT: usize = 8192;
/// Tokens that are read in one step.
const STEP: usize = 2048;
/// Tokens that are written at most.
const MAX_TEXT: usize = 1500;
/// A longer text says nothing more about its category.
const MAX_QUESTION: usize = 700;

const INTRO: &str = "Sort a row of a table into one category. Most tables list payments, in English \
                     or German. A negative amount is money that was paid, a positive amount is \
                     money that was received.\n\nCategories:\n";
/// How the model expects a request, and where its answer starts. The empty thought keeps it from
/// thinking first.
const START: &str = "<|im_start|>user\n";
const ANSWER: &str = "\n<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n";

const NONE: &str = "None of these";

/// Does the work of the helper if this process was started as one.
pub fn run_if_requested() -> bool {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_none_or(|argument| argument != ARGUMENT) {
        return false;
    }
    let path = arguments.next().unwrap_or_default();
    // Nobody is left to tell about a problem with the pipes.
    let _ = run(Path::new(&path));
    true
}

fn run(path: &Path) -> std::io::Result<()> {
    let input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let loaded = LlamaBackend::init().map_err(failure).and_then(|mut backend| {
        backend.void_logs();
        // Has no effect without a graphics chip that the build supports.
        let parameters = LlamaModelParams::default().with_n_gpu_layers(u32::MAX);
        let model = LlamaModel::load_from_file(&backend, path, &parameters).map_err(failure)?;
        Ok((backend, model))
    });
    let judge = loaded.as_ref().map_err(ToString::to_string).and_then(|(backend, model)| {
        ModelJudge::new(backend, model).map_err(|error| error.to_string())
    });
    match judge {
        Ok(judge) => serve(input, output, judge),
        Err(message) => send(&mut output, &Response::Failed(message)),
    }
}

fn serve(
    input: impl BufRead,
    mut output: impl Write,
    mut model: impl Judge + Reader,
) -> std::io::Result<()> {
    send(&mut output, &Response::Ready)?;
    for line in input.lines() {
        let response = match serde_json::from_str(&line?)? {
            Request::Options(options) => model.choose_from(&options).map(|()| Response::Ready),
            Request::Questions(questions) => model.ask(&questions).map(Response::Answers),
            Request::Background(text) => model.remember(&text).map(|()| Response::Ready),
            Request::Write { request, grammar } => {
                let mut sent = Ok(());
                let result = model.write(&request, &grammar, &mut |text| {
                    if sent.is_ok() {
                        sent = send(&mut output, &Response::Text(text.into()));
                    }
                });
                sent?;
                result.map(|()| Response::Ready)
            }
        };
        let response = response.unwrap_or_else(|error| Response::Failed(error.to_string()));
        send(&mut output, &response)?;
    }
    Ok(())
}

fn send(output: &mut impl Write, response: &Response) -> std::io::Result<()> {
    let mut line = serde_json::to_string(response)?;
    line.push('\n');
    output.write_all(line.as_bytes())?;
    output.flush()
}

/// Asks for the label of an option and compares how likely each label is as the next word. That
/// takes a single pass, and no other answer is possible.
struct ModelJudge<'a> {
    model: &'a LlamaModel,
    context: LlamaContext<'a>,
    labels: Vec<(String, LlamaToken)>,
    /// Number of options, with “none of them”.
    options: usize,
    /// Tokens that all questions share, or the background of all texts. They stay in the first
    /// sequence of the context.
    shared: usize,
    /// The text of the shared tokens, if they are a background.
    background: Option<String>,
}

impl<'a> ModelJudge<'a> {
    fn new(backend: &LlamaBackend, model: &'a LlamaModel) -> AppResult<Self> {
        let threads = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
        let parameters = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT as u32))
            .with_n_batch(STEP as u32)
            .with_n_seq_max(PARALLEL as u32 + 1)
            // Each question could only use its share of the context otherwise.
            .with_kv_unified(true)
            .with_n_threads(threads as i32)
            .with_n_threads_batch(threads as i32);
        let context = model.new_context(backend, parameters).map_err(failure)?;
        let mut judge =
            Self { model, context, labels: Vec::new(), options: 0, shared: 0, background: None };
        judge.labels = judge.find_labels();
        Ok(judge)
    }

    /// “A” to “Z”, and then pairs of letters that the model knows as one token.
    fn find_labels(&self) -> Vec<(String, LlamaToken)> {
        let letters = || ('A'..='Z').map(String::from);
        letters()
            .chain(letters().flat_map(|first| letters().map(move |second| first.clone() + &second)))
            .filter_map(|label| match self.plain(&label)[..] {
                [token] => Some((label, token)),
                _ => None,
            })
            .collect()
    }

    /// The tokens of our own text, which may contain control tokens.
    fn template(&self, text: &str) -> Vec<LlamaToken> {
        self.model.vocab().tokenize(text.as_bytes(), false, true)
    }

    /// The tokens of the user's text. Control tokens in it are read as ordinary characters, so a
    /// payment cannot pretend to be an instruction.
    fn plain(&self, text: &str) -> Vec<LlamaToken> {
        self.model.vocab().tokenize(text.as_bytes(), false, false)
    }

    fn question(&self, question: &Question) -> Vec<LlamaToken> {
        let mut text = String::new();
        if !question.examples.is_empty() {
            text.push_str("Similar rows that were sorted before:\n");
            for example in &question.examples {
                text.push_str(&format!("{} -> {}\n", example.text, self.labels[example.option].0));
            }
            text.push('\n');
        }
        text.push_str(&question.text);
        let mut tokens = self.plain(&text);
        // The row itself is at the end.
        tokens.drain(..tokens.len().saturating_sub(MAX_QUESTION));
        tokens.extend(self.template(ANSWER));
        tokens
    }

    /// Reads a text into a sequence of the context, from the position `start`.
    fn read(&mut self, tokens: &[LlamaToken], start: usize, sequence: i32) -> AppResult<()> {
        for (step, part) in tokens.chunks(STEP).enumerate() {
            let mut batch = LlamaBatch::new(STEP, 1);
            for (index, token) in part.iter().enumerate() {
                let position = step * STEP + index;
                let is_last = position + 1 == tokens.len();
                batch
                    .add(*token, (start + position) as i32, &[sequence], is_last)
                    .map_err(failure)?;
            }
            self.context.decode(&mut batch).map_err(failure)?;
        }
        Ok(())
    }

    /// The most likely token that the grammar allows. The same request then gets the same text.
    fn next_token(&self, grammar: &mut LlamaSampler) -> LlamaToken {
        // Checking every token takes about as long as the model itself, and the most likely one is
        // mostly right.
        let likely = self.context.token_data_array().sample_token_greedy();
        let mut checked =
            LlamaTokenDataArray::new(vec![LlamaTokenData::new(likely, 0.0, 0.0)], false);
        grammar.apply(&mut checked);
        let token = if checked.data[0].logit().is_finite() {
            likely
        } else {
            let mut tokens = self.context.token_data_array();
            grammar.apply(&mut tokens);
            tokens.sample_token_greedy()
        };
        grammar.accept(token);
        token
    }

    /// Reads questions that fit into the context together.
    fn answer(&mut self, questions: &[Vec<LlamaToken>]) -> AppResult<Vec<Vec<f32>>> {
        let mut answers = vec![Vec::new(); questions.len()];
        for sequence in 1..=questions.len() {
            self.context.clear_kv_cache_seq(Some(sequence as u32), None, None).map_err(failure)?;
            self.context.copy_kv_cache_seq(0, sequence as i32, None, None).map_err(failure)?;
        }
        let tokens: Vec<_> = questions
            .iter()
            .enumerate()
            .flat_map(|(index, tokens)| {
                tokens.iter().enumerate().map(move |(position, token)| {
                    (index, position, *token, position + 1 == tokens.len())
                })
            })
            .collect();
        for step in tokens.chunks(STEP) {
            let mut batch = LlamaBatch::new(STEP, 1);
            let mut ends = Vec::new();
            for &(index, position, token, is_last) in step {
                let position = (self.shared + position) as i32;
                batch.add(token, position, &[index as i32 + 1], is_last).map_err(failure)?;
                if is_last {
                    ends.push((index, batch.n_tokens() - 1));
                }
            }
            self.context.decode(&mut batch).map_err(failure)?;
            for (index, end) in ends {
                let scores = self.context.get_logits_ith(end);
                let scores: Vec<f32> = self.labels[..self.options]
                    .iter()
                    .map(|(_, token)| scores[token.0 as usize])
                    .collect();
                answers[index] = probabilities(&scores);
            }
        }
        Ok(answers)
    }
}

impl Judge for ModelJudge<'_> {
    fn choose_from(&mut self, options: &[String]) -> AppResult<()> {
        self.options = 0;
        self.background = None;
        if options.len() >= self.labels.len() {
            return Err(AppError::invalid("There are too many categories for the AI."));
        }
        let list: String = options
            .iter()
            .map(String::as_str)
            .chain([NONE])
            .zip(&self.labels)
            .map(|(option, (label, _))| format!("{label}. {option}\n"))
            .collect();
        let mut tokens = self.template(START);
        tokens.extend(self.plain(&format!("{INTRO}{list}\nAnswer with the letters only.\n\n")));
        // Every question still has to fit.
        if tokens.len() + 2 * MAX_QUESTION > CONTEXT {
            return Err(AppError::invalid("The categories are too long for the AI."));
        }
        self.context.clear_kv_cache();
        self.read(&tokens, 0, 0)?;
        self.shared = tokens.len();
        self.options = options.len() + 1;
        Ok(())
    }

    fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>> {
        if self.options == 0 {
            return Err(AppError::invalid("There are no categories to choose from."));
        }
        let questions: Vec<_> = questions.iter().map(|question| self.question(question)).collect();
        let mut answers = Vec::with_capacity(questions.len());
        let mut rest = &questions[..];
        while !rest.is_empty() {
            let mut free = CONTEXT - self.shared;
            let fitting = rest
                .iter()
                .take(PARALLEL)
                .take_while(|tokens| {
                    let fits = tokens.len() <= free;
                    free = free.saturating_sub(tokens.len());
                    fits
                })
                .count()
                .max(1);
            answers.extend(self.answer(&rest[..fitting])?);
            rest = &rest[fitting..];
        }
        Ok(answers)
    }
}

impl Writer for ModelJudge<'_> {
    fn write(
        &mut self,
        request: &str,
        grammar: &str,
        on_text: &mut dyn FnMut(&str),
    ) -> AppResult<()> {
        // The options are gone from the context afterwards.
        self.options = 0;
        let (start, sequence) = if self.background.is_some() { (self.shared, 1) } else { (0, 0) };
        let mut tokens = if start == 0 { self.template(START) } else { Vec::new() };
        tokens.extend(self.plain(request));
        tokens.extend(self.template(ANSWER));
        let end = start + tokens.len();
        if end + MAX_TEXT > CONTEXT {
            return Err(AppError::invalid("This is too much text for the AI."));
        }
        if start == 0 {
            self.context.clear_kv_cache();
        } else {
            // The background itself stays as it is for the next text.
            self.context.clear_kv_cache_seq(Some(1), None, None).map_err(failure)?;
            self.context.copy_kv_cache_seq(0, 1, None, None).map_err(failure)?;
        }
        self.read(&tokens, start, sequence)?;
        let mut grammar = LlamaSampler::grammar(self.model, grammar, "root").map_err(failure)?;
        let vocabulary = self.model.vocab();
        // A letter such as “ü” can be spread over two tokens.
        let mut bytes = Vec::new();
        for position in end..end + MAX_TEXT {
            let token = self.next_token(&mut grammar);
            if vocabulary.is_eog(token) {
                break;
            }
            vocabulary.token_to_piece_into(token, &mut bytes, false, None);
            if let Ok(text) = std::str::from_utf8(&bytes) {
                on_text(text);
                bytes.clear();
            }
            let mut batch = LlamaBatch::new(1, 1);
            batch.add(token, position as i32, &[sequence], true).map_err(failure)?;
            self.context.decode(&mut batch).map_err(failure)?;
        }
        Ok(())
    }
}

impl Reader for ModelJudge<'_> {
    fn remember(&mut self, background: &str) -> AppResult<()> {
        // Reading takes much longer than answering.
        if self.background.as_deref() == Some(background) {
            return Ok(());
        }
        self.options = 0;
        self.background = None;
        let mut tokens = self.template(START);
        tokens.extend(self.plain(background));
        if tokens.len() + 2 * MAX_TEXT > CONTEXT {
            return Err(AppError::invalid("This is too much text for the AI."));
        }
        self.context.clear_kv_cache();
        self.read(&tokens, 0, 0)?;
        self.shared = tokens.len();
        self.background = Some(background.into());
        Ok(())
    }
}

fn probabilities(scores: &[f32]) -> Vec<f32> {
    let highest = scores.iter().copied().fold(f32::MIN, f32::max);
    let weights: Vec<_> = scores.iter().map(|score| (score - highest).exp()).collect();
    let sum: f32 = weights.iter().sum();
    weights.into_iter().map(|weight| weight / sum).collect()
}

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("The AI model could not be used: {error}"))
}

/// Gives a test the real model, whose path is in `FIDASHY_MODEL`.
#[cfg(test)]
pub fn with_model<T>(test: impl FnOnce(&mut (dyn Reader + '_)) -> T) -> T {
    let path = std::env::var_os("FIDASHY_MODEL").expect("path of the model");
    let mut backend = LlamaBackend::init().unwrap();
    backend.void_logs();
    let model = LlamaModel::load_from_file(&backend, path, &LlamaModelParams::default()).unwrap();
    test(&mut ModelJudge::new(&backend, &model).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::protocol::Example;

    /// Finds each question's text among the options.
    struct Echo(Vec<String>);

    impl Judge for Echo {
        fn choose_from(&mut self, options: &[String]) -> AppResult<()> {
            if options.is_empty() {
                return Err(AppError::invalid("empty"));
            }
            self.0 = options.to_vec();
            Ok(())
        }

        fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>> {
            let score = |question: &Question| {
                self.0.iter().map(|option| f32::from(*option == question.text)).collect()
            };
            Ok(questions.iter().map(score).collect())
        }
    }

    impl Writer for Echo {
        fn write(
            &mut self,
            request: &str,
            grammar: &str,
            on_text: &mut dyn FnMut(&str),
        ) -> AppResult<()> {
            on_text(request);
            on_text(grammar);
            Ok(())
        }
    }

    impl Reader for Echo {
        fn remember(&mut self, background: &str) -> AppResult<()> {
            self.0 = vec![background.into()];
            Ok(())
        }
    }

    #[test]
    fn answers_line_by_line_until_the_input_ends() {
        let question = |text: &str| Question {
            text: text.into(),
            examples: vec![Example { text: "line\nbreak".into(), option: 0 }],
        };
        let input: String = [
            Request::Options(vec![]),
            Request::Options(vec!["a".into(), "b".into()]),
            Request::Questions(vec![question("b"), question("a")]),
            Request::Background("z".into()),
            Request::Write { request: "x".into(), grammar: "y\n".into() },
        ]
        .iter()
        .map(|request| serde_json::to_string(request).unwrap() + "\n")
        .collect();
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, Echo(vec![])).unwrap();
        assert_eq!(
            String::from_utf8(output).unwrap().lines().collect::<Vec<_>>(),
            [
                r#""Ready""#,
                r#"{"Failed":"empty"}"#,
                r#""Ready""#,
                r#"{"Answers":[[0.0,1.0],[1.0,0.0]]}"#,
                r#""Ready""#,
                r#"{"Text":"x"}"#,
                r#"{"Text":"y\n"}"#,
                r#""Ready""#
            ]
        );
    }

    #[test]
    fn turns_scores_into_probabilities() {
        let result = probabilities(&[90.0, 90.0, -200.0]);
        assert_eq!(result, [0.5, 0.5, 0.0]);
    }

    /// Set `FIDASHY_MODEL` to the path of the model.
    #[test]
    #[ignore = "needs the model"]
    fn the_model_sorts_payments() {
        let path = std::env::var_os("FIDASHY_MODEL").expect("path of the model");
        let mut backend = LlamaBackend::init().unwrap();
        backend.void_logs();
        let model =
            LlamaModel::load_from_file(&backend, path, &LlamaModelParams::default()).unwrap();
        let mut judge = ModelJudge::new(&backend, &model).unwrap();
        assert!(judge.labels.len() > 100, "{}", judge.labels.len());
        assert!(judge.ask(&[]).is_err());
        let options = ["Rent", "Insurance", "Insurance: Car insurance", "Energy"];
        judge.choose_from(&options.map(String::from)).unwrap();
        let ask = |text: &str| Question { text: text.into(), examples: vec![] };
        let long = format!("{} Stadtwerke Köln Strom Abschlag", "x ".repeat(3 * MAX_QUESTION));
        let mut questions = vec![
            ask("Immobilien Nord GmbH, Ladenmiete\nAmount: -4200"),
            ask("Allianz, Kfz-Versicherung\nAmount: -128"),
            ask(&long),
        ];
        // More than fit at once, and more than one step.
        questions.extend((0..9).map(|_| ask("Hausverwaltung Krüger, Miete Lager")));
        let best = |answer: &Vec<f32>| {
            assert_eq!(answer.len(), 5);
            (0..5).max_by(|&a, &b| answer[a].total_cmp(&answer[b])).unwrap()
        };
        let answers = judge.ask(&questions).unwrap();
        let expected = [vec![0, 2, 3], vec![0; 9]].concat();
        assert_eq!(answers.iter().map(best).collect::<Vec<_>>(), expected);
        let mut text = String::new();
        let grammar = r#"root ::= "Name: " [a-z]{2,20} "\n""#;
        let request = "Translate the German word “Miete” into one English word.";
        judge.write(request, grammar, &mut |piece| text += piece).unwrap();
        assert!(text.starts_with("Name: ") && text.contains("rent"), "{text}");
        assert!(judge.ask(&questions).is_err());
        // Other options do not see the ones from before. These fill much of the context.
        let mut options = vec!["Energy".to_string(), "Rent".to_string()];
        options.extend((0..40).map(|number| {
            format!("Project {number} ({})", "Tools and paint for this project ".repeat(5))
        }));
        judge.choose_from(&options).unwrap();
        assert!(judge.shared > CONTEXT / PARALLEL, "{}", judge.shared);
        let answers = judge.ask(&questions[..1]).unwrap();
        assert!(answers[0].len() == 43 && answers[0][1] > 0.5, "{answers:?}");
    }
}
