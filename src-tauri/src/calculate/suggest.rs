//! Lets the AI model write a formula that the user described in words.

use super::model::CalculatedColumn;
use super::service;
use crate::ai::{Task, Writer};
use crate::core::AppState;
use crate::core::database::{self, TableColumn};
use crate::core::error::{AppError, AppResult};
use crate::core::formula::{self, FUNCTIONS};
use crate::core::samples;

/// How often the model may try. It sees the mistake in its last formula.
const ATTEMPTS: usize = 3;
const MAX_WISH_LENGTH: usize = 1_000;
/// Characters for what is in the columns. Further columns are only listed by name.
const MAX_DESCRIPTIONS: usize = 8_000;
/// What the model writes if there is no formula for the wish.
const IMPOSSIBLE: &str = "IMPOSSIBLE";

/// Returns a formula for the user to check, or nothing if it was stopped. The formula that `column`
/// has so far can be what the user wants to change. The result can still have a mistake if the
/// model does not find a better one.
pub fn suggest<W: Writer>(
    state: &AppState,
    column: &CalculatedColumn,
    wish: &str,
    task: &Task,
    start: impl FnOnce() -> AppResult<W>,
) -> AppResult<Option<String>> {
    let wish = wish.trim();
    if wish.is_empty() {
        return Err(AppError::invalid("Describe what the column should show."));
    }
    if wish.chars().count() > MAX_WISH_LENGTH {
        return Err(AppError::Invalid(format!(
            "The description can have at most {MAX_WISH_LENGTH} characters."
        )));
    }
    let (columns, descriptions) = {
        let connection = state.db.reader()?;
        let mut columns = database::table_columns(&connection, &column.table)?;
        // A formula cannot read its own column.
        columns.retain(|other| Some(&other.name) != column.column.as_ref());
        let descriptions = samples::describe(&connection, &column.table, &columns)?;
        (columns, descriptions)
    };
    if columns.is_empty() {
        return Err(AppError::invalid("The table has no other columns to calculate with."));
    }
    let request = request(&columns, &descriptions, &column.formula, wish);
    let grammar = format!("root ::= \"{IMPOSSIBLE}\" | formula\n{}", formula::grammar(&columns));
    let result = start().and_then(|mut writer| {
        write(&mut writer, &request, &grammar, |formula| {
            service::check(state, &CalculatedColumn { formula: formula.into(), ..column.clone() })
                .map(|_| ())
        })
    });
    // Stopping ends the helper, which looks like a failure from here.
    if task.is_stopped() {
        return Ok(None);
    }
    result.map(Some)
}

/// Lets the model try until `check` finds no mistake.
fn write(
    writer: &mut impl Writer,
    request: &str,
    grammar: &str,
    check: impl Fn(&str) -> AppResult<()>,
) -> AppResult<String> {
    let mut last = String::new();
    let mut hint = String::new();
    for _ in 0..ATTEMPTS {
        let mut formula = String::new();
        writer.write(&format!("{request}{hint}"), grammar, &mut |piece| formula.push_str(piece))?;
        let formula = formula.trim().to_string();
        if formula == IMPOSSIBLE {
            return Err(AppError::invalid(
                "The AI found no formula for this. A formula can only use values of the same row. \
                 Try other words, with the names of the columns.",
            ));
        }
        match check(&formula) {
            Ok(()) => return Ok(formula),
            Err(AppError::Invalid(mistake)) if formula != last => {
                hint = format!(
                    "\n\nThis formula was wrong:\n{formula}\nThe mistake: {mistake}\nWrite a \
                     formula without this mistake."
                );
                last = formula;
            }
            // The same mistake again. The user sees it, and may know what to do.
            Err(AppError::Invalid(_)) => return Ok(formula),
            Err(error) => return Err(error),
        }
    }
    Ok(last)
}

fn request(columns: &[TableColumn], descriptions: &[String], present: &str, wish: &str) -> String {
    let mut text = String::from(
        "Write a DAX formula for a calculated column of a table. The formula is worked out for \
         each row on its own. The table has these columns:\n",
    );
    let mut length = 0;
    for (column, description) in columns.iter().zip(descriptions) {
        text.push_str(&format!("[{}]", column.name.replace(']', "]]")));
        length += description.chars().count();
        if length <= MAX_DESCRIPTIONS {
            text.push_str(&format!(": {description}"));
        }
        text.push('\n');
    }
    text.push_str("\nThere are only these functions, each with an example:\n");
    for function in FUNCTIONS {
        text.push_str(&format!("{}: {}\n", function.example, function.description));
    }
    text.push_str(&format!(
        "\nThe operators are + - * / ^ & = <> < <= > >= && || NOT, and IN {{\"A\", \"B\"}} for one \
         of several values.\n\n\
         Rules:\n\
         - Use the columns above. Write text values as they are in the table, even if the request \
         has other words for them. Upper and lower case make no difference when comparing.\n\
         - For more than two cases, use SWITCH(TRUE(), condition, value, condition, value, value \
         for all others). The first condition that is true counts.\n\
         - All values that a formula can give have the same type. BLANK() fits every type.\n\
         - Do only what is asked for. Keep the formula short.\n\
         - Answer {IMPOSSIBLE} if the request needs values of other rows, such as a total of the \
         whole column, or if no column has what it needs.\n\n"
    ));
    if !present.trim().is_empty() {
        text.push_str(&format!(
            "The column has this formula so far. The request can be a change to it:\n{}\n\n",
            present.trim()
        ));
    }
    text.push_str(&format!("Answer with the formula only. The request is:\n{wish}"));
    text
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::core::testing;
    use tempfile::TempDir;

    /// Gives fixed answers one after the other and keeps what it was asked.
    struct Fake<'a> {
        answers: Vec<&'static str>,
        asked: &'a RefCell<Vec<String>>,
    }

    impl Writer for Fake<'_> {
        fn write(
            &mut self,
            request: &str,
            grammar: &str,
            on_text: &mut dyn FnMut(&str),
        ) -> AppResult<()> {
            assert!(grammar.starts_with("root ::= ") && grammar.contains("\"[amount]\""));
            self.asked.borrow_mut().push(request.into());
            self.answers.remove(0).split_inclusive(' ').for_each(on_text);
            Ok(())
        }
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE bank AS SELECT * FROM
                     (VALUES ('Ausgang', 10), ('Eingang', 4)) t(direction, amount)",
            )
            .unwrap();
        (state, dir)
    }

    fn column(formula: &str) -> CalculatedColumn {
        CalculatedColumn {
            table: "bank".into(),
            column: None,
            name: String::new(),
            formula: formula.into(),
        }
    }

    fn ask(
        state: &AppState,
        column: &CalculatedColumn,
        answers: &[&'static str],
    ) -> (AppResult<Option<String>>, Vec<String>) {
        let asked = RefCell::default();
        let start = || Ok(Fake { answers: answers.to_vec(), asked: &asked });
        let result = suggest(state, column, " outgoing is negative ", &Task::default(), start);
        (result, asked.into_inner())
    }

    const SIGNED: &str = r#"IF([direction] = "Ausgang", -[amount], [amount])"#;

    #[test]
    fn writes_a_formula_from_words() {
        let (state, _dir) = setup();
        let (formula, asked) = ask(&state, &column(""), &[SIGNED]);
        assert_eq!(formula.unwrap().unwrap(), SIGNED);
        let [asked] = &asked[..] else { panic!("{asked:?}") };
        assert!(asked.contains("\n[direction]: text, such as \"Ausgang\", \"Eingang\"\n"));
        assert!(asked.contains("\n[amount]: whole number, from 4 to 10\n"), "{asked}");
        assert!(asked.contains("\nABS([Number]): The number without its sign.\n"));
        assert!(asked.ends_with("The request is:\noutgoing is negative"));
        assert!(!asked.contains("so far"));
        let (_, asked) = ask(&state, &column("[amount] * 2"), &[SIGNED]);
        assert!(asked[0].contains("so far. The request can be a change to it:\n[amount] * 2\n"));
    }

    #[test]
    fn mistakes_go_back_to_the_model() {
        let (state, _dir) = setup();
        let wrong = "[direction] * -1";
        let (formula, asked) = ask(&state, &column(""), &[wrong, SIGNED]);
        assert_eq!((formula.unwrap().unwrap().as_str(), asked.len()), (SIGNED, 2));
        assert!(asked[1].contains(&format!("was wrong:\n{wrong}\nThe mistake: ")), "{}", asked[1]);
        // The user gets to see a formula that the model cannot repair.
        let (formula, asked) = ask(&state, &column(""), &[wrong, wrong]);
        assert_eq!((formula.unwrap().unwrap().as_str(), asked.len()), (wrong, 2));
        let (formula, asked) = ask(&state, &column(""), &[wrong, "1 +", "2 +"]);
        assert_eq!((formula.unwrap().unwrap().as_str(), asked.len()), ("2 +", 3));
    }

    #[test]
    fn says_when_there_is_no_formula() {
        let (state, _dir) = setup();
        let fails = |result: AppResult<Option<String>>, part: &str| {
            let message = result.unwrap_err().to_string();
            assert!(message.contains(part), "{message}");
        };
        fails(ask(&state, &column(""), &[IMPOSSIBLE]).0, "same row");
        let start = || -> AppResult<Fake> { panic!("nothing to ask") };
        fails(suggest(&state, &column(""), " ", &Task::default(), start), "Describe");
        let long = "x".repeat(MAX_WISH_LENGTH + 1);
        fails(suggest(&state, &column(""), &long, &Task::default(), start), "at most");
        let task = Task::default();
        task.stop();
        let start = || -> AppResult<Fake> { Err(AppError::Internal("gone".into())) };
        assert_eq!(suggest(&state, &column(""), "x", &task, start).unwrap(), None);
    }
}
