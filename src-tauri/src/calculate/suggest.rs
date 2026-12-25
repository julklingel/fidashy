//! Lets the AI model write a formula that the user described in words.

use super::model::CalculatedColumn;
use super::service;
use crate::ai::{Task, Writer};
use crate::core::AppState;
use crate::core::columns::ColumnType;
use crate::core::database::{self, TableColumn};
use crate::core::error::{AppError, AppResult};
use crate::core::formula::{self, FUNCTIONS};
use crate::core::samples;

/// How often the model may try. It sees the mistake in its last formula.
const ATTEMPTS: usize = 3;
const MAX_WISH_LENGTH: usize = 1_000;
/// Characters for what is in the columns. Further columns are only listed by name.
const MAX_DESCRIPTIONS: usize = 8_000;
/// Shows how functions and operators go together. There is no `FORMAT`, which the model would use
/// for some of these.
const COMMON: [(&str, &str); 8] = [
    ("Text in front of a number, such as No. 7", r#""No. " & [Number]"#),
    ("Quarter such as Q1", r#""Q" & QUARTER([Date])"#),
    ("Year and month such as 202401", "YEAR([Date]) * 100 + MONTH([Date])"),
    ("Month and year such as 1/2024", r#"MONTH([Date]) & "/" & YEAR([Date])"#),
    ("Net amount of a gross amount with 19% tax, rounded", "ROUND([Number] / (1 + 19 / 100), 2)"),
    ("A week later. Dates count in days", "[Date] + 7"),
    ("Weekend or not", r#"IF(WEEKDAY([Date], 2) >= 6, "Weekend", "Weekday")"#),
    ("Last day of the month", "DATE(YEAR([Date]), MONTH([Date]) + 1, 1) - 1"),
];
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
    let example = |formula: &str| with_columns(formula, columns);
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
        text.push_str(&format!("{}: {}\n", example(function.example), function.description));
    }
    text.push_str("\nFormulas that are often needed:\n");
    for (meaning, formula) in COMMON {
        text.push_str(&format!("{meaning}: {}\n", example(formula)));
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
         - Do everything that is asked for, such as rounding, and nothing else.\n\
         - A formula cannot see other rows, so there is no total, average, count or rank of a \
         column, and no row before. Answer {IMPOSSIBLE} if the request needs one of these, or \
         something that no column has.\n\n"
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

/// An example with columns of the table, as far as it has some that fit. The model would otherwise
/// look for columns with the names in the examples.
fn with_columns(example: &str, columns: &[TableColumn]) -> String {
    let fits = |placeholder: &str, kind: ColumnType| match placeholder {
        "Text" => kind == ColumnType::Text,
        "Number" => matches!(kind, ColumnType::Decimal | ColumnType::Integer),
        _ => matches!(kind, ColumnType::Date | ColumnType::Timestamp),
    };
    let name = |placeholder: &str| {
        let column = columns.iter().find(|column| fits(placeholder, column.kind));
        column.map_or_else(|| placeholder.to_string(), |column| column.name.clone())
    };
    formula::rename_columns(example, name).unwrap_or_else(|_| example.to_string())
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
        assert!(asked.contains("\nABS([amount]): The number without its sign.\n"));
        assert!(asked.ends_with("The request is:\noutgoing is negative"));
        // The table has no date.
        assert!(asked.contains("\nYEAR([Date]): The year of a date.\n"));
        assert!(!asked.contains("so far"));
        let (_, asked) = ask(&state, &column("[amount] * 2"), &[SIGNED]);
        assert!(asked[0].contains("so far. The request can be a change to it:\n[amount] * 2\n"));
    }

    #[test]
    fn common_formulas_work() {
        let (state, _dir) = testing::state();
        let sql = "CREATE TABLE bank AS SELECT 7 AS \"Number\", DATE '2024-01-15' AS \"Date\"";
        state.db.writer().execute_batch(sql).unwrap();
        let result = |formula: &str| {
            service::check(&state, &column(formula)).unwrap().rows[0].last().cloned().flatten()
        };
        let results: Vec<_> = COMMON.iter().map(|(_, formula)| result(formula).unwrap()).collect();
        assert_eq!(
            results,
            ["No. 7", "Q1", "202401", "1/2024", "5.88", "2024-01-22", "Weekday", "2024-01-31"]
        );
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

    /// Set `FIDASHY_MODEL` to the path of the model. The results count, because there are many ways
    /// to write a formula.
    #[test]
    #[ignore = "needs the model"]
    fn the_model_writes_formulas() {
        let (state, _dir) = testing::state();
        let sql = "CREATE TABLE bank AS SELECT * FROM (VALUES
                 ('OUT', 'Miete Lager', 1200.0::DOUBLE, DATE '2024-01-31', 19, NULL),
                 ('IN', 'Rechnung 12', 80.5, DATE '2024-05-02', 7, 'EUR'),
                 ('FEE', 'Kontoführung', 4.9, DATE '2023-12-24', 0, 'USD')
             ) t(\"Richtung\", \"Text\", \"Betrag\", \"Datum\", \"MwSt %\", \"Währung\")";
        state.db.writer().execute_batch(sql).unwrap();
        let cases: &[(&str, &str, [&str; 3])] = &[
            ("", "If the direction is OUT, multiply the amount by -1", ["-1200.0", "80.5", "4.9"]),
            ("", "Ausgänge und Gebühren sollen negativ sein", ["-1200.0", "80.5", "-4.9"]),
            (
                "",
                "if direction is OUT then negative amount, if it is FEE then 0, otherwise amount",
                ["-1200.0", "80.5", "0.0"],
            ),
            (
                "",
                "Label the amount: above 1000 is large, 50 to 1000 is medium, the rest is small",
                ["large", "medium", "small"],
            ),
            (
                "",
                "large when outgoing and above 500, small when outgoing otherwise, fee for fees, \
                 income for everything that comes in",
                ["large", "income", "fee"],
            ),
            ("", "Jahr und Monat als Zahl, zum Beispiel 202401", ["202401", "202405", "202312"]),
            ("", "Quarter with a Q in front, like Q1", ["Q1", "Q2", "Q4"]),
            (
                "",
                "Amount without VAT, the amount includes it. Round to 2 places",
                ["1008.4", "75.23", "4.9"],
            ),
            ("", "Wenn die Währung fehlt, nimm EUR", ["EUR", "EUR", "USD"]),
            ("", "true if the text contains miete", ["true", "false", "false"]),
            ("", "The first three letters of the text in capitals", ["MIE", "REC", "KON"]),
            ("", "Weekend or weekday", ["weekday", "weekday", "weekend"]),
            ("", "Betrag plus Mehrwertsteuer, auf 2 Stellen gerundet", ["1428.0", "86.14", "4.9"]),
            ("", "30 days after the date", ["2024-03-01", "2024-06-01", "2024-01-23"]),
            ("", "Date of the day before", ["2024-01-30", "2024-05-01", "2023-12-23"]),
            (
                "",
                "Show the word fixed if the text contains Miete or Konto, otherwise variable",
                ["fixed", "variable", "fixed"],
            ),
            (
                "",
                "Betrag mal 1,1 wenn die Währung nicht USD ist, sonst den Betrag. Auf 2 Stellen runden",
                ["1320.0", "88.55", "4.9"],
            ),
            ("", "Month and year with a slash, like 1/2024", ["1/2024", "5/2024", "12/2023"]),
            (
                "IF([Richtung] = \"OUT\", [Betrag] * -1, [Betrag])",
                "also make FEE negative",
                ["-1200.0", "80.5", "-4.9"],
            ),
        ];
        let failed = crate::ai::with_model(|model| {
            let run = |model: &mut (dyn Writer + '_), present: &str, wish: &str| {
                let started = std::time::Instant::now();
                let column = column(present);
                let start = || Ok(model);
                let result = suggest(&state, &column, wish, &Task::default(), start);
                println!("{wish}\n  {result:?} {:?}", started.elapsed());
                result.map(Option::unwrap)
            };
            let mut failed = 0;
            for (present, wish, expected) in cases {
                let values = run(&mut *model, present, wish).and_then(|formula| {
                    service::check(&state, &column(&formula)).map(|check| {
                        check
                            .rows
                            .into_iter()
                            .map(|mut row| row.pop().flatten().map(|value| value.to_lowercase()))
                            .collect()
                    })
                });
                let values: Vec<_> = values.unwrap_or_default();
                if values != expected.map(|value| Some(value.to_lowercase())) {
                    println!("  WRONG {values:?}");
                    failed += 1;
                }
            }
            for wish in ["Share of the total of all rows", "The age of the customer"] {
                failed += usize::from(run(&mut *model, "", wish).is_ok());
            }
            failed
        });
        // The user checks the results, so a wrong one is not the end.
        assert!(failed <= 2, "{failed} wrong formulas");
    }
}
