//! The actions that the model picks from, and the form in which it writes them.
//!
//! The grammar only lets it use columns and values that exist. That does not keep it from adding a
//! condition that nobody asked for. So it has to pick the words of the question that each one comes
//! from, and `keep_founded` removes those that share their words with another.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::model::{ChatRequest, Money, Sort};
use super::profile::{Column, Profile};
use crate::core::charts::Aggregate;
use crate::core::columns::ColumnType;
use crate::core::error::{AppError, AppResult};
use crate::core::grammar::literal;
use crate::core::periods::Period;

/// The fields are in the order in which the model writes them. What it writes first guides the rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Action {
    /// A number, or one for each group.
    Calculate {
        measure: Aggregate,
        of: Option<String>,
        money: Money,
        #[serde(flatten)]
        time: Time,
        /// One of `Profile::groupings`.
        per: Option<String>,
        order: Order,
        filters: Vec<Condition>,
    },
    List {
        sort: Sort,
        of: Option<String>,
        money: Money,
        count: String,
        #[serde(flatten)]
        time: Time,
        filters: Vec<Condition>,
    },
    SetDates {
        #[serde(flatten)]
        time: Time,
    },
    SetFilters {
        filters: Vec<Condition>,
    },
    Categorize,
    Answer {
        text: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Time {
    /// The words of the question.
    pub when: Option<String>,
    pub period: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    Highest,
    Lowest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    /// The words of the question.
    pub words: String,
    pub column: String,
    pub is: Comparison,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Equals,
    Contains,
    Not,
    MoreThan,
    LessThan,
    Empty,
}

const RELATIVE_PERIODS: [&str; 10] = [
    "thisMonth",
    "lastMonth",
    "thisQuarter",
    "lastQuarter",
    "thisYear",
    "lastYear",
    "last7Days",
    "last30Days",
    "last90Days",
    "last12Months",
];
/// Conditions in one action. More would only invite the model to add some.
const MAX_CONDITIONS: usize = 4;
/// Earlier questions that the model sees.
const EARLIER: usize = 3;
const MAX_QUESTION_LENGTH: usize = 1_000;
/// Words that a condition can come from.
const MAX_SPAN: usize = 5;
/// Words of a question that are looked at. Each one makes the grammar longer.
const MAX_SPAN_STARTS: usize = 80;

/// What the model reads once for all questions about a table.
pub fn background(profile: &Profile, today: &str) -> String {
    let mut text = format!("Today is {today}. {}", profile.describe());
    text.push_str(
        "\nTurn a request about this table into one action, written as JSON:\n\
         calculate: works out a number. \"measure\" says how rows are combined: \"sum\" adds them \
         up, \"count\" counts them, \"max\" is the highest single row and \"min\" the lowest. Who \
         got or gave the most money is a \"sum\" too. \"of\" \
         is the column with the numbers. \"money\" is \"paid\" for spending and costs, \"received\" for income, \
         and \"both\" otherwise. With \"per\" there is a result for each value of a column. Use it \
         for questions with which, and to compare.\n\
         list: shows single rows, such as the newest ones.\n\
         setDates: changes the dates of all charts on the dashboard, or shows all dates again.\n\
         setFilters: changes which rows all charts on the dashboard show. Without filters, it shows \
         all rows again.\n\
         categorize: lets the AI sort the rows that have no category yet.\n\
         answer: a short reply, only if the request is not about the table or the charts.\n\n\
         Rules:\n\
         - \"when\" has the words of the request about time, and \"period\" what they mean: 2024, \
         2024-Q1, 2024-05, 2024-05-01/2024-05-15, lastYear and so on. Both are null if the request \
         names no time. Filters are never about time.\n\
         - Each filter starts with the words of the request that it comes from. Use words only \
         once, and add no filter without such words. Most requests need no filter or one.\n\
         - A value can have another name or language in the request. Take the one with the same \
         meaning, and rather a general one than a special one.\n",
    );
    let examples = examples(profile);
    if !examples.is_empty() {
        text.push_str("\nExamples:\n");
        for (request, action) in examples {
            text.push_str(&format!("{request}\n{}\n", write(&action)));
        }
    }
    text
}

/// Asks for a question that needs no earlier ones, or returns nothing if there are none. A small
/// model that works out the action for “and in 2025?” at once forgets half of what was said before.
pub fn completion(request: &ChatRequest) -> Option<String> {
    let skipped = request.earlier.len().saturating_sub(EARLIER);
    let earlier = &request.earlier[skipped..];
    if earlier.is_empty() {
        return None;
    }
    let earlier: String = earlier.iter().map(|text| format!("- {text}\n")).collect();
    Some(format!(
        "\nThis is not about an action yet. People leave out what they said before. Write their \
         last request in full, in its own language:\n\
         How many bikes were sold in 2020? / and in 2021? = How many bikes were sold in 2021?\n\
         How many bikes were sold in 2021? / what about cars = How many cars were sold in 2021?\n\
         Wie viele Autos gab es in Rom? / und Bern? = Wie viele Autos gab es in Bern?\n\
         How many cars were sold in 2021? / Who is the newest customer? = Who is the newest \
         customer?\n\n\
         Earlier requests:\n{earlier}\nThe last two requests:\n{} / {} = ",
        request.earlier.last().map_or("", String::as_str),
        request.text.trim()
    ))
}

/// A single line of text.
pub const COMPLETION_GRAMMAR: &str = r#"root ::= [^\x00-\x1F{}"\\`]{1,300}"#;

/// The part that is new with each question.
pub fn question(text: &str) -> String {
    format!("\nThe request is:\n{text}")
}

/// The question as it was typed, if it can be answered.
pub fn check(text: &str) -> AppResult<&str> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::invalid("Write a question first."));
    }
    if text.chars().count() > MAX_QUESTION_LENGTH {
        return Err(AppError::invalid(format!(
            "A question can have at most {MAX_QUESTION_LENGTH} characters."
        )));
    }
    Ok(text)
}

pub fn write(action: &Action) -> String {
    serde_json::to_string(action).unwrap_or_default()
}

pub fn read(text: &str) -> AppResult<Action> {
    serde_json::from_str(text.trim())
        .map_err(|_| AppError::Internal("The AI gave no usable answer. Try other words.".into()))
}

/// Examples with columns and values of the table. The model would look for others otherwise.
fn examples(profile: &Profile) -> Vec<(String, Action)> {
    let mut examples = Vec::new();
    let number = profile
        .numbers()
        .find(|column| column.is_signed)
        .or_else(|| profile.numbers().find(|column| column.column.kind == ColumnType::Decimal))
        .or_else(|| profile.numbers().last());
    let money = |money| match number {
        Some(column) if column.is_signed => money,
        _ => Money::Both,
    };
    let listed: Vec<_> = profile
        .columns
        .iter()
        .filter_map(|column| Some((column.name(), column.values.as_ref()?.last()?)))
        .collect();
    let condition = |(column, value): &(&str, &String)| Condition {
        words: value.to_lowercase(),
        column: column.to_string(),
        is: Comparison::Equals,
        value: value.to_string(),
    };
    let time = |when: &str, period: &str| match profile.dates {
        Some(_) => Time { when: Some(when.into()), period: Some(period.into()) },
        None => Time::default(),
    };
    let during = |when: &str| profile.dates.as_ref().map_or(String::new(), |_| format!(" {when}"));
    if let Some(number) = number {
        let of = Some(number.name().to_string());
        if let Some(first) = listed.first() {
            examples.push((
                format!("Total paid for {}{}", first.1.to_lowercase(), during("last year")),
                Action::Calculate {
                    measure: Aggregate::Sum,
                    of: of.clone(),
                    money: money(Money::Paid),
                    time: time("last year", "lastYear"),
                    per: None,
                    order: Order::Highest,
                    filters: vec![condition(first)],
                },
            ));
        }
        examples.push((
            format!("What is the biggest single amount{}?", during("in March 2024")),
            Action::Calculate {
                measure: Aggregate::Max,
                of: of.clone(),
                money: Money::Both,
                time: time("in March 2024", "2024-03"),
                per: None,
                order: Order::Highest,
                filters: Vec::new(),
            },
        ));
    }
    let groupings = profile.groupings();
    if let (Some(number), Some((name, ..))) = (
        number,
        groupings.iter().find(|(name, ..)| profile.column(name).is_some_and(Column::is_text)),
    ) {
        examples.push((
            format!("Which {name} brought in the most{}?", during("in 2023")),
            Action::Calculate {
                measure: Aggregate::Sum,
                of: Some(number.name().into()),
                money: money(Money::Received),
                time: time("in 2023", "2023"),
                per: Some(name.clone()),
                order: Order::Highest,
                filters: Vec::new(),
            },
        ));
    }
    if let Some((name, column, _)) =
        groupings.iter().rev().find(|(name, ..)| !name.starts_with("day of "))
    {
        examples.push((
            format!(
                "Which {} had the fewest rows{}?",
                name.replace(&format!(" of {column}"), ""),
                during("in April 2023")
            ),
            Action::Calculate {
                measure: Aggregate::Count,
                of: None,
                money: Money::Both,
                time: time("in April 2023", "2023-04"),
                per: Some(name.clone()),
                order: Order::Lowest,
                filters: Vec::new(),
            },
        ));
    }
    if profile.dates.is_some() {
        examples.push((
            "Set all graphs to the second quarter of 2024".into(),
            Action::SetDates { time: time("second quarter of 2024", "2024-Q2") },
        ));
        examples.push((
            "Everything from the last 30 days, please".into(),
            Action::SetDates { time: time("last 30 days", "last30Days") },
        ));
        examples.push(("Go back to all dates".into(), Action::SetDates { time: Time::default() }));
    }
    if let Some(last) = listed.last() {
        examples.push((
            format!("Only show {} in the charts", last.1.to_lowercase()),
            Action::SetFilters { filters: vec![condition(last)] },
        ));
    }
    examples
}

/// Everything in the question that can stand for a condition: up to a few words in a row.
fn spans(question: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let words: Vec<_> = question.split_whitespace().take(MAX_SPAN_STARTS).collect();
    for start in 0..words.len() {
        for end in start + 1..=words.len().min(start + MAX_SPAN) {
            let span = words[start..end].join(" ");
            let span = span.trim_matches(|letter: char| !letter.is_alphanumeric());
            let span = span.strip_suffix("'s").or(span.strip_suffix("’s")).unwrap_or(span);
            if !span.is_empty() && seen.insert(span.to_string()) {
                found.push(span.to_string());
            }
        }
    }
    if found.is_empty() {
        found.push(question.to_string());
    }
    found
}

/// Limits what the model writes to actions that make sense for the table and the question.
pub fn grammar(profile: &Profile, question: &str) -> String {
    let choice = |options: Vec<String>| format!("({})", options.join(" | "));
    // JSON text, as it is written by `write`.
    let json = |text: &str| literal(&serde_json::json!(text).to_string());
    let has_dates = profile.dates.is_some();
    let numbers: Vec<_> = profile.numbers().map(|column| json(column.name())).collect();
    let has_numbers = !numbers.is_empty();
    let is_signed = profile.numbers().any(|column| column.is_signed);
    let conditions: Vec<_> =
        profile.columns.iter().filter_map(|column| rule(column, &json)).collect();
    let has_conditions = !conditions.is_empty();

    let mut actions = vec!["calculate", "categorize", "answer"];
    if has_numbers || has_dates {
        actions.push("list");
    }
    if has_dates {
        actions.push("dates");
    }
    if has_conditions {
        actions.push("set");
    }
    let measure = |name: &str| literal(&format!("{name:?},\"of\":"));
    let mut measures = vec![format!("{} \"null\"", measure("count"))];
    if has_numbers {
        let names = ["sum", "average", "median", "min", "max"].map(measure).to_vec();
        measures.push(format!("{} of", choice(names)));
    }
    let mut sorts = Vec::new();
    if has_numbers {
        let names = ["highest", "lowest"].map(measure).to_vec();
        sorts.push(format!("{} of", choice(names)));
    }
    if has_dates {
        let names = ["newest", "oldest"].map(measure).to_vec();
        sorts.push(format!("{} \"null\"", choice(names)));
    }
    let groupings: Vec<_> = std::iter::once("\"null\"".to_string())
        .chain(profile.groupings().iter().map(|(name, ..)| json(name)))
        .collect();
    let periods = choice(RELATIVE_PERIODS.map(literal).to_vec());

    let mut rules = vec![
        format!("root ::= {}", actions.join(" | ")),
        format!(
            "calculate ::= {} {} {} money {} time {} {} {} {} {} filters \"}}\"",
            literal(r#"{"do":"calculate","measure":"#),
            choice(measures),
            literal(r#","money":"#),
            literal(","),
            literal(r#","per":"#),
            choice(groupings),
            literal(r#","order":"#),
            choice(vec![literal(r#""highest""#), literal(r#""lowest""#)]),
            literal(r#","filters":"#),
        ),
        format!("categorize ::= {}", literal(r#"{"do":"categorize"}"#)),
        format!("answer ::= {} string \"}}\"", literal(r#"{"do":"answer","text":"#)),
        format!(
            "money ::= {}",
            if is_signed {
                [r#""paid""#, r#""received""#, r#""both""#].map(literal).join(" | ")
            } else {
                literal(r#""both""#)
            }
        ),
        format!(
            "time ::= {}{}",
            literal(r#""when":null,"period":null"#),
            if has_dates {
                format!(
                    " | {} words {} period \"\\\"\"",
                    literal(r#""when":"#),
                    literal(r#","period":""#)
                )
            } else {
                String::new()
            }
        ),
        format!(
            "filters ::= \"[]\"{}",
            if has_conditions {
                format!(" | \"[\" condition (\",\" condition){{0,{}}} \"]\"", MAX_CONDITIONS - 1)
            } else {
                String::new()
            }
        ),
        format!(
            "words ::= {}",
            spans(question).iter().map(|span| json(span)).collect::<Vec<_>>().join(" | ")
        ),
        r#"string ::= "\"" [^"\\\x00-\x1F]{1,300} "\"""#.into(),
        r#"number ::= "\"" "-"? [0-9]{1,15} ("." [0-9]{1,6})? "\"""#.into(),
    ];
    if has_numbers {
        rules.push(format!("of ::= {}", numbers.join(" | ")));
    }
    if !sorts.is_empty() {
        rules.push(format!(
            "list ::= {} {} {} money {} (\"\\\"\" ([1-9] | \"10\" | \"20\") \"\\\"\") {} time {} filters \"}}\"",
            literal(r#"{"do":"list","sort":"#),
            choice(sorts),
            literal(r#","money":"#),
            literal(r#","count":"#),
            literal(","),
            literal(r#","filters":"#),
        ));
    }
    if has_dates {
        rules.push(format!("dates ::= {} time \"}}\"", literal(r#"{"do":"setDates","#)));
        rules.push(format!(
            "period ::= {periods} | day \"/\" day | year (\"-Q\" [1-4] | \"-\" month)?"
        ));
        rules.push("year ::= (\"19\" | \"20\") [0-9] [0-9]".into());
        rules.push("month ::= \"0\" [1-9] | \"1\" [0-2]".into());
        rules.push("day ::= year \"-\" month \"-\" (\"0\" [1-9] | [12] [0-9] | \"3\" [01])".into());
    }
    if has_conditions {
        rules.push(format!(
            "set ::= {} filters \"}}\"",
            literal(r#"{"do":"setFilters","filters":"#)
        ));
        rules.push(format!(
            "condition ::= {} words {} {} \"}}\"",
            literal(r#"{"words":"#),
            literal(r#","column":"#),
            choice(conditions)
        ));
    }
    rules.join("\n") + "\n"
}

/// How a column can be compared, from its name up to the value.
fn rule(column: &Column, json: &impl Fn(&str) -> String) -> Option<String> {
    let is = |name: &str| literal(&format!(",\"is\":\"{name}\",\"value\":"));
    let value = match (column.column.kind, &column.values) {
        (ColumnType::Text, Some(values)) => {
            let values: Vec<_> = values.iter().map(|value| json(value)).collect();
            format!(
                "(({} | {}) ({}) | {} {})",
                is("equals"),
                is("not"),
                values.join(" | "),
                is("empty"),
                literal("\"\"")
            )
        }
        (ColumnType::Text, None) => format!(
            "(({} | {}) words | {} {})",
            is("contains"),
            is("not"),
            is("empty"),
            literal("\"\"")
        ),
        (ColumnType::Integer | ColumnType::Decimal, _) => {
            format!("({} | {} | {}) number", is("equals"), is("moreThan"), is("lessThan"))
        }
        (ColumnType::Boolean, _) => {
            format!("{} ({} | {})", is("equals"), literal("\"true\""), literal("\"false\""))
        }
        // The period limits them.
        (ColumnType::Date | ColumnType::Timestamp, _) => return None,
    };
    Some(format!("{} {value}", json(column.name())))
}

/// Removes what the question gives no reason for. Fails if nothing is left of a change, because an
/// empty one would show all rows again.
pub fn keep_founded(action: &mut Action, question: &str) -> AppResult<()> {
    let is_change = |action: &Action| match action {
        Action::SetDates { time } => time.period.is_some(),
        Action::SetFilters { filters } => !filters.is_empty(),
        _ => false,
    };
    let was_change = is_change(action);
    let said = question.to_lowercase();
    let (time, filters) = match action {
        Action::Calculate { time, filters, .. } | Action::List { time, filters, .. } => {
            (Some(time), Some(filters))
        }
        Action::SetDates { time } => (Some(time), None),
        Action::SetFilters { filters } => (None, Some(filters)),
        Action::Categorize | Action::Answer { .. } => (None, None),
    };
    let mut used = HashSet::new();
    if let Some(time) = time {
        let is_founded = time.when.as_ref().is_some_and(|words| is_said(&said, words))
            && time.period.as_ref().is_some_and(|period| Period::read(period).is_some());
        if is_founded {
            used.extend(time.when.as_ref().map(|words| words.trim().to_lowercase()));
        } else {
            *time = Time::default();
        }
    }
    if let Some(filters) = filters {
        filters.retain(|condition| {
            // The model may write down a value that it only assumes.
            let is_founded = is_said(&said, &condition.words)
                && (condition.is != Comparison::Contains || is_said(&said, &condition.value));
            is_founded && used.insert(condition.words.trim().to_lowercase())
        });
        let mut seen = HashSet::new();
        filters.retain(|condition| {
            seen.insert((condition.column.clone(), condition.value.to_lowercase()))
        });
    }
    if was_change && !is_change(action) {
        return Err(AppError::invalid(
            "The AI did not understand what the charts should show. Try other words.",
        ));
    }
    Ok(())
}

fn is_said(said: &str, words: &str) -> bool {
    let words = words.trim().to_lowercase();
    !words.is_empty() && said.contains(&words)
}
