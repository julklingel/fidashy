use std::sync::Arc;

use duckdb::Connection;

use super::action::{self, Action};
use super::model::{ChatRequest, Outcome, Reply, Step};
use super::profile::Profile;
use super::query::{Calculation, Queries};
use crate::ai::Reader;
use crate::core::error::AppResult;

/// Answers one question. `writer` keeps what it has read about the table, so that the next question
/// only takes as long as the question itself.
pub fn answer(
    connection: &Connection,
    profile: &Arc<Profile>,
    request: &ChatRequest,
    today: &str,
    writer: &mut dyn Reader,
    on_step: &dyn Fn(Step),
) -> AppResult<Reply> {
    let mut question = action::check(&request.text)?.to_string();
    writer.remember(&action::background(profile, today))?;
    on_step(Step::Understand);
    if let Some(completion) = action::completion(request) {
        let completed = write(writer, &completion, action::COMPLETION_GRAMMAR)?;
        // Some models repeat what the line starts with.
        let completed = completed.rsplit(" = ").next().unwrap_or_default().trim();
        // A tiny model may write nonsense. It only has to put two requests together.
        let last = request.earlier.last().map_or(0, String::len);
        if !completed.is_empty() && completed.len() <= last + question.len() + 20 {
            question = completed.to_string();
        }
    }
    let text = write(writer, &action::question(&question), &action::grammar(profile, &question))?;
    let mut action = action::read(&text)?;
    action::keep_founded(&mut action, &question)?;
    on_step(Step::Query);
    let outcome = carry_out(&Queries { connection, profile }, &action)?;
    Ok(Reply { question, outcome })
}

fn write(writer: &mut dyn Reader, request: &str, grammar: &str) -> AppResult<String> {
    let mut text = String::new();
    writer.write(request, grammar, &mut |piece| text.push_str(piece))?;
    Ok(text)
}

fn carry_out(queries: &Queries, action: &Action) -> AppResult<Outcome> {
    Ok(match action {
        Action::Calculate { measure, of, money, time, per, order, filters } => {
            let calculation = Calculation {
                measure: *measure,
                of: of.as_deref(),
                money: *money,
                per: per.as_deref(),
                order: *order,
            };
            match queries.filters(Some(time), filters)? {
                Ok(filters) => queries.calculate(&calculation, filters)?,
                Err(unknown) => unknown,
            }
        }
        Action::List { sort, of, money, count, time, filters } => {
            match queries.filters(Some(time), filters)? {
                Ok(filters) => {
                    let count = count.parse().unwrap_or(5);
                    queries.list(*sort, of.as_deref(), *money, count, filters)?
                }
                Err(unknown) => unknown,
            }
        }
        Action::SetDates { time } => Outcome::SetPeriod { period: time.period.clone() },
        Action::SetFilters { filters } => match queries.filters(None, filters)? {
            Ok(filters) => Outcome::SetFilters { filters },
            Err(unknown) => unknown,
        },
        Action::Categorize => Outcome::Categorize,
        Action::Answer { text } => Outcome::Text { text: text.clone() },
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::ai::{self, Writer};
    use crate::chat::model::{Money, Rows, Values};
    use crate::core::error::AppError;
    use crate::core::filters::{Filter, Operator};
    use crate::core::{AppState, testing};
    use tempfile::TempDir;

    const TODAY: &str = "2026-01-05";

    /// Payments with a known pattern, in as many rows as it takes to see that nothing is slow.
    fn payments(rows: usize) -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(&format!(
                r#"CREATE TABLE payments AS
                   SELECT i AS "Booking no",
                       DATE '2023-01-01' + CAST(i % 1096 AS INTEGER) AS "Booking date",
                       CASE i % 50 WHEN 0 THEN 'Bofrost GmbH' WHEN 1 THEN 'ALDI SÜD'
                           WHEN 2 THEN 'Aldi Nord' WHEN 3 THEN 'Metro AG'
                           ELSE 'Vendor ' || i % 4001 END AS "Payee",
                       ['External vendors', 'Internal transfer', 'Payroll', 'Utilities', 'Rent',
                           'Frozen goods', 'Fresh produce', 'Beverages'][1 + i % 8] AS "Category",
                       CASE WHEN i % 8 = 0 THEN ['Consulting', 'Logistics'][1 + i // 8 % 2]
                           WHEN i % 8 = 5 THEN ['Fish', 'Vegetables'][1 + i // 8 % 2]
                           END AS "Subcategory",
                       ['Berlin', 'Cologne', 'Munich'][1 + i % 3] AS "Store",
                       CASE WHEN i % 11 = 0 THEN 1 ELSE -1 END * (i % 997 + 0.5)::DOUBLE AS "Amount"
                   FROM range({rows}) numbers(i)"#
            ))
            .unwrap();
        (state, dir)
    }

    fn request(text: &str) -> ChatRequest {
        ChatRequest {
            table: "payments".into(),
            text: text.into(),
            date_column: None,
            earlier: Vec::new(),
        }
    }

    /// Picks a fixed action.
    struct Fake<'a> {
        action: &'a str,
        read: &'a RefCell<Vec<String>>,
    }

    impl Writer for Fake<'_> {
        fn write(
            &mut self,
            request: &str,
            grammar: &str,
            on_text: &mut dyn FnMut(&str),
        ) -> AppResult<()> {
            self.read.borrow_mut().extend([request.to_string(), grammar.to_string()]);
            if grammar == action::COMPLETION_GRAMMAR {
                on_text("How much in 2023? ");
            } else {
                self.action.split_inclusive(',').for_each(on_text);
            }
            Ok(())
        }
    }

    impl Reader for Fake<'_> {
        fn remember(&mut self, background: &str) -> AppResult<()> {
            self.read.borrow_mut().push(background.into());
            Ok(())
        }
    }

    fn reply(state: &AppState, text: &str, action: &str) -> AppResult<Outcome> {
        let connection = state.db.reader().unwrap();
        let profile = Arc::new(Profile::read(&connection, "payments", None).unwrap());
        let read = RefCell::default();
        let mut fake = Fake { action, read: &read };
        answer(&connection, &profile, &request(text), TODAY, &mut fake, &|_| {})
            .map(|reply| reply.outcome)
    }

    fn number(state: &AppState, sql: &str) -> f64 {
        state.db.reader().unwrap().query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn values(outcome: Outcome) -> Values {
        match outcome {
            Outcome::Values(values) => values,
            other => panic!("{other:?}"),
        }
    }

    fn rows(outcome: Outcome) -> Rows {
        match outcome {
            Outcome::Rows(rows) => rows,
            other => panic!("{other:?}"),
        }
    }

    fn is(column: &str, operator: Operator, values: &[&str]) -> Filter {
        let values = values.iter().map(|value| value.to_string()).collect();
        Filter { column: column.into(), operator, values }
    }

    #[test]
    fn works_out_what_was_spent() {
        let (state, _dir) = payments(20_000);
        let outcome = reply(
            &state,
            "How much did we spend at aldi in 2024?",
            r#"{"do":"calculate","measure":"sum","of":"Amount","money":"paid","when":"in 2024","period":"2024","per":null,"order":"highest","filters":[{"words":"aldi","column":"Payee","is":"contains","value":"Aldi"},{"words":"Berlin","column":"Store","is":"equals","value":"Berlin"},{"words":"aldi","column":"Payee","is":"contains","value":"ALDI"}]}"#,
        );
        let result = values(outcome.unwrap());
        // Nobody asked for Berlin.
        assert_eq!(
            result.source.filters,
            [
                is("Booking date", Operator::During, &["2024"]),
                is("Payee", Operator::Contains, &["Aldi"]),
                is("Amount", Operator::LessThan, &["0"]),
            ]
        );
        let expected = number(
            &state,
            r#"SELECT -sum("Amount") FROM payments WHERE "Amount" < 0 AND "Payee" ILIKE 'aldi%'
                   AND year("Booking date") = 2024"#,
        );
        assert_eq!(result.groups[0].value, Some(expected));
        assert_eq!((result.money, result.hidden), (Money::Paid, 0));
    }

    #[test]
    fn compares_groups_and_periods() {
        let (state, _dir) = payments(20_000);
        let calculate = |per: &str, order: &str| {
            let action = format!(
                r#"{{"do":"calculate","measure":"count","of":null,"money":"both","when":null,"period":null,"per":"{per}","order":"{order}","filters":[]}}"#
            );
            values(reply(&state, "?", &action).unwrap())
        };
        let payees = calculate("Payee", "lowest");
        assert_eq!((payees.groups.len(), payees.lowest_first), (12, true));
        assert!(payees.hidden > 3_000);
        assert!(payees.groups[0].value <= payees.groups[11].value);

        let action = r#"{"do":"calculate","measure":"sum","of":"Amount","money":"both","when":null,"period":null,"per":"Store","order":"highest","filters":[]}"#;
        let stores = values(reply(&state, "?", action).unwrap());
        // All of them paid more than they received.
        assert!(stores.groups[0].value.unwrap() < stores.groups[2].value.unwrap());

        let years = calculate("year of Booking date", "highest");
        assert_eq!(years.per.as_deref(), Some("Booking date"));
        let labels: Vec<_> = years.groups.iter().filter_map(|group| group.label.clone()).collect();
        assert_eq!(labels, ["2023-01-01T00:00:00", "2024-01-01T00:00:00", "2025-01-01T00:00:00"]);
    }

    #[test]
    fn shows_the_highest_rows() {
        let (state, _dir) = payments(20_000);
        let action = r#"{"do":"calculate","measure":"max","of":"Amount","money":"paid","when":"May 2024","period":"2024-05","per":null,"order":"highest","filters":[{"words":"frozen goods","column":"Category","is":"equals","value":"Frozen goods"}]}"#;
        let text = "What was my highest transaction in the category frozen goods in May 2024?";
        let result = rows(reply(&state, text, action).unwrap());
        assert_eq!(result.columns[..3], ["Amount", "Booking date", "Category"]);
        assert_eq!(result.rows.len(), 5);
        let lowest = number(
            &state,
            r#"SELECT min("Amount") FROM payments WHERE "Category" = 'Frozen goods'
                   AND "Booking date" BETWEEN '2024-05-01' AND '2024-05-31'"#,
        );
        assert_eq!(result.rows[0][0].as_ref().unwrap().parse(), Ok(lowest));

        let newest = r#"{"do":"list","sort":"newest","of":null,"money":"both","count":"3","when":null,"period":null,"filters":[]}"#;
        let result = rows(reply(&state, "newest", newest).unwrap());
        assert_eq!((result.column.as_str(), result.rows.len()), ("Booking date", 3));
        assert_eq!(result.rows[0][0].as_deref(), Some("2025-12-31"));
    }

    #[test]
    fn suggests_names_that_exist() {
        let (state, _dir) = payments(20_000);
        let action = r#"{"do":"setFilters","filters":[{"words":"bofrsot","column":"Payee","is":"contains","value":"bofrsot"}]}"#;
        let expected = Outcome::Unknown {
            column: "Payee".into(),
            value: "bofrsot".into(),
            suggestions: vec!["Bofrost GmbH".into()],
        };
        assert_eq!(reply(&state, "Only show Bofrsot", action).unwrap(), expected);
    }

    #[test]
    fn leaves_changes_to_the_interface() {
        let (state, _dir) = payments(100);
        let text = "Only Berlin and Munich, but not Aldi, and only 2025";
        let filters = r#"{"do":"setFilters","filters":[{"words":"berlin","column":"Store","is":"equals","value":"Berlin"},{"words":"munich","column":"Store","is":"equals","value":"Munich"},{"words":"aldi","column":"Payee","is":"not","value":"aldi"}]}"#;
        let Outcome::SetFilters { mut filters } = reply(&state, text, filters).unwrap() else {
            panic!()
        };
        filters[1].values.sort();
        assert_eq!(
            filters,
            [
                is("Store", Operator::Equals, &["Berlin", "Munich"]),
                is("Payee", Operator::NotEquals, &["ALDI SÜD", "Aldi Nord"]),
            ]
        );
        let dates = |when: &str| {
            let action = format!(r#"{{"do":"setDates","when":"{when}","period":"2025"}}"#);
            reply(&state, text, &action)
        };
        assert_eq!(dates("2025").unwrap(), Outcome::SetPeriod { period: Some("2025".into()) });
        // The model made this up.
        assert!(matches!(dates("last year"), Err(AppError::Invalid(_))));
        let error = reply(&state, "?", "{}").unwrap_err();
        assert!(matches!(error, AppError::Internal(_)));
        assert!(matches!(reply(&state, " ", "").unwrap_err(), AppError::Invalid(_)));
    }

    #[test]
    fn tells_the_model_what_is_in_the_table() {
        let (state, _dir) = payments(1_000);
        let connection = state.db.reader().unwrap();
        let profile = Arc::new(Profile::read(&connection, "payments", None).unwrap());
        let read = RefCell::default();
        let mut fake = Fake { action: r#"{"do":"categorize"}"#, read: &read };
        let mut request = request("and in 2023?");
        request.earlier = ["one", "two", "three", "four"].map(String::from).to_vec();
        let reply = answer(&connection, &profile, &request, TODAY, &mut fake, &|_| {}).unwrap();
        assert_eq!(reply.question, "How much in 2023?");
        let read = read.borrow();
        let [background, completion, _, question, grammar] = &read[..] else { panic!() };
        assert!(background.contains(r#""Store": text, one of "Berlin", "Cologne", "Munich""#));
        assert!(background.contains("different values, such as \""));
        assert!(background.contains(r#""Amount": number, from -"#));
        assert!(completion.contains("requests:\n- two\n- three\n- four\n"));
        assert!(completion.contains("\nfour / and in 2023? = "));
        assert!(question.ends_with("The request is:\nHow much in 2023?"));
        assert!(grammar.contains(r#""\"month of Booking date\"""#));
    }

    #[test]
    fn copes_with_any_table() {
        let (state, _dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                r#"CREATE TABLE payments AS SELECT 'it''s "odd" \ ' AS "a ""b"" \", NULL::VARCHAR AS nothing,
                       true AS yes"#,
            )
            .unwrap();
        let action = r#"{"do":"calculate","measure":"count","of":null,"money":"both","when":null,"period":null,"per":null,"order":"highest","filters":[{"words":"odd","column":"a \"b\" \\","is":"equals","value":"it's \"odd\" \\ "}]}"#;
        let result = values(reply(&state, "how many odd ones", action).unwrap());
        assert_eq!(result.groups[0].value, Some(1.0));
    }

    /// Set `FIDASHY_MODEL` to the path of a model.
    #[test]
    #[ignore = "needs the model"]
    fn the_model_answers_questions() {
        let (state, _dir) = payments(3_000_000);
        let connection = state.db.reader().unwrap();
        let start = std::time::Instant::now();
        let profile = Arc::new(Profile::read(&connection, "payments", None).unwrap());
        println!("Read the table in {:?}", start.elapsed());
        let spent = |condition: &str| {
            format!(r#"SELECT -sum("Amount") FROM payments WHERE "Amount" < 0 AND {condition}"#)
        };
        let year = |year: u32| format!(r#"year("Booking date") = {year}"#);
        // Each question with a query for the right number, or with what the outcome has to contain.
        let questions = [
            ("How much money was spent on Bofrost in 2024?", spent(&format!(r#""Payee" = 'Bofrost GmbH' AND {}"#, year(2024)))),
            ("What was my highest transaction in the category frozen goods in May 2024?", r#"SELECT max_by("Amount", abs("Amount")) FROM payments WHERE "Category" = 'Frozen goods' AND "Booking date" BETWEEN '2024-05-01' AND '2024-05-31'"#.into()),
            ("How much did we spend on external vendors in 2025?", spent(&format!(r#""Category" = 'External vendors' AND {}"#, year(2025)))),
            ("Wie viel haben wir 2025 für Tiefkühlware ausgegeben?", spent(&format!(r#""Category" = 'Frozen goods' AND {}"#, year(2025)))),
            ("How many bookings did the Berlin store have last year?", format!(r#"SELECT count(*)::DOUBLE FROM payments WHERE "Store" = 'Berlin' AND {}"#, year(2025))),
            ("What did we spend at Aldi in total?", spent(r#""Payee" ILIKE 'aldi%'"#)),
            ("Average amount we paid for rent in Cologne in 2023", format!(r#"SELECT -avg("Amount") FROM payments WHERE "Amount" < 0 AND "Category" = 'Rent' AND "Store" = 'Cologne' AND {}"#, year(2023))),
            ("Which payee did we spend the most on in 2024, apart from internal transfers?", format!(r#"SELECT max(total) FROM (SELECT -sum("Amount") AS total FROM payments WHERE "Amount" < 0 AND "Category" <> 'Internal transfer' AND {} GROUP BY "Payee")"#, year(2024))),
            ("Which store received the most money in Q1 2025?", r#"SELECT max(total) FROM (SELECT sum("Amount") AS total FROM payments WHERE "Amount" > 0 AND "Booking date" BETWEEN '2025-01-01' AND '2025-03-31' GROUP BY "Store")"#.into()),
            ("Wie viele Buchungen gab es im März 2025 mit Metro?", r#"SELECT count(*)::DOUBLE FROM payments WHERE "Payee" = 'Metro AG' AND "Booking date" BETWEEN '2025-03-01' AND '2025-03-31'"#.into()),
            ("Total spending on salaries in Q3 2024", spent(r#""Category" = 'Payroll' AND "Booking date" BETWEEN '2024-07-01' AND '2024-09-30'"#)),
            ("Show our spending per month in 2024", spent(r#""Booking date" BETWEEN '2024-01-01' AND '2024-01-31'"#)),
            ("Please change the date filter in all graphs to 2025", r#"SetPeriod { period: Some("2025") }"#.into()),
            ("Zeig in allen Diagrammen nur noch Berlin", r#"SetFilters { filters: [Filter { column: "Store", operator: Equals, values: ["Berlin"] }] }"#.into()),
            ("Show only the last 90 days everywhere", r#"SetPeriod { period: Some("last90Days") }"#.into()),
            ("Remove the date filter from the charts", "SetPeriod { period: None }".into()),
            ("Please categorize the rows that have no category yet", "Categorize".into()),
            ("What will the weather be tomorrow?", "Text { text:".into()),
        ];
        let mut wrong = Vec::new();
        ai::with_model(|writer| {
            for (text, expected) in &questions {
                let start = std::time::Instant::now();
                let reply = answer(&connection, &profile, &request(text), TODAY, writer, &|_| {})
                    .unwrap_or_else(|error| Reply {
                        question: error.to_string(),
                        outcome: Outcome::Categorize,
                    });
                let shown = format!("{:?}", reply.outcome);
                let is_right = if expected.starts_with("SELECT") {
                    let expected = number(&state, expected);
                    let found: Vec<f64> = match &reply.outcome {
                        Outcome::Values(values) => {
                            values.groups.iter().take(1).filter_map(|group| group.value).collect()
                        }
                        Outcome::Rows(rows) => rows
                            .rows
                            .iter()
                            .take(1)
                            .filter_map(|row| row[0].as_ref()?.parse().ok())
                            .collect(),
                        _ => Vec::new(),
                    };
                    // A payment can be as high as an amount that was received.
                    found.iter().any(|value| (value.abs() - expected.abs()).abs() < 0.01)
                } else {
                    shown.starts_with(expected)
                };
                let mark = if is_right { "right" } else { "WRONG" };
                println!("{mark} {:.1?} {text}\n    {shown:.300}", start.elapsed());
                if !is_right {
                    wrong.push(*text);
                }
            }
        });
        // Some are hard for a small model.
        assert!(wrong.len() <= 3, "{wrong:#?}");
    }

    /// Like the one above, for questions that only make sense after another one.
    #[test]
    #[ignore = "needs the model"]
    fn the_model_follows_a_conversation() {
        let (state, _dir) = payments(100_000);
        let connection = state.db.reader().unwrap();
        let profile = Arc::new(Profile::read(&connection, "payments", None).unwrap());
        let spent = |condition: &str| {
            format!(r#"SELECT -sum("Amount") FROM payments WHERE "Amount" < 0 AND {condition}"#)
        };
        let questions = [
            (
                "How much money was spent on Bofrost in 2024?",
                spent(r#""Payee" = 'Bofrost GmbH' AND year("Booking date") = 2024"#),
            ),
            ("And in 2025?", spent(r#""Payee" = 'Bofrost GmbH' AND year("Booking date") = 2025"#)),
            ("What about Metro?", spent(r#""Payee" = 'Metro AG' AND year("Booking date") = 2025"#)),
            (
                "How many bookings are there in Munich?",
                r#"SELECT count(*)::DOUBLE FROM payments WHERE "Store" = 'Munich'"#.into(),
            ),
            (
                "und in Köln?",
                r#"SELECT count(*)::DOUBLE FROM payments WHERE "Store" = 'Cologne'"#.into(),
            ),
        ];
        let mut wrong = Vec::new();
        ai::with_model(|writer| {
            let mut request = request("");
            for (text, expected) in &questions {
                request.text = text.to_string();
                let reply =
                    answer(&connection, &profile, &request, TODAY, writer, &|_| {}).unwrap();
                println!(
                    "{text}\n    {} -> {:.300}",
                    reply.question,
                    format!("{:?}", reply.outcome)
                );
                let found = match &reply.outcome {
                    Outcome::Values(values) => values.groups.first().and_then(|group| group.value),
                    _ => None,
                };
                if !found.is_some_and(|found| (found - number(&state, expected)).abs() < 0.01) {
                    wrong.push(*text);
                }
                request.earlier.push(reply.question);
            }
        });
        assert!(wrong.len() <= 1, "{wrong:#?}");
    }
}
