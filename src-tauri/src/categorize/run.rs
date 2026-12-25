//! Lets the AI model sort the kinds of rows that nothing is known about yet.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use duckdb::Connection;

use super::lists::{self, Label};
use super::model::{AiProgress, CategoryList};
use super::rows::{BY_AI, SKIPPED, Target, UNSURE, targets};
use crate::ai::{Example, Judge, Question, Task};
use crate::core::AppState;
use crate::core::columns::ColumnType;
use crate::core::database::{TableColumn, literal, quote};
use crate::core::error::{AppError, AppResult};

/// What the model is asked to do.
const TASK: &str = "Sort a row of a table into one category. Most tables list payments, in English \
                    or German. A negative amount is money that was paid, a positive amount is money \
                    that was received.\n\nCategories:";
/// Kinds of rows that are asked about together.
const BATCH: usize = 8;
/// Answers are saved after this time.
const SAVE_AFTER: Duration = Duration::from_secs(2);
/// Saving takes longer in a large table. It then happens less often, so that a run spends at most a
/// tenth of its time on it.
const SAVE_SHARE: u32 = 10;
/// Below this, the user should have a look.
const CERTAIN: f32 = 0.9;
/// Known kinds that are shown with a question.
const EXAMPLES: usize = 4;
/// The share of the words that such a kind has in common at least. Rare words count more.
const MIN_LIKENESS: f64 = 0.1;
/// Words of more kinds than this say little and would make the search slow.
const MAX_KINDS_OF_WORD: usize = 2000;
/// Longer values are cut.
const MAX_LENGTH: usize = 300;

/// A kind of row, with what the model gets to know about it.
pub struct Kind {
    pub pattern: String,
    /// One of the rows.
    pub example: u64,
    pub rows: u64,
    /// What the context columns say, one line for each.
    pub context: String,
}

/// What the model said about a kind of row.
struct Answer<'a> {
    kind: &'a Kind,
    /// The category or subcategory, and whether the model is certain.
    entry: Option<(String, bool)>,
}

/// Asks about every kind of row that has no category and was not asked about before. Answers are
/// saved along the way, so little is lost if the app is closed.
pub fn run<J: Judge>(
    state: &AppState,
    table: &str,
    task: &Task,
    start: impl FnOnce() -> AppResult<J>,
    on_progress: impl Fn(AiProgress),
) -> AppResult<AiProgress> {
    let work = {
        let connection = state.db.reader()?;
        targets(&connection, table)?
            .into_iter()
            .map(|target| {
                let kinds = kinds(&connection, &target, &target.is_unasked())?;
                Ok((target.setup.table.clone(), kinds))
            })
            .collect::<AppResult<Vec<_>>>()?
    };
    let total = work.iter().flat_map(|(_, kinds)| kinds).map(|kind| kind.rows).sum();
    let mut progress = AiProgress { total, ..AiProgress::default() };
    if total == 0 {
        return Ok(progress);
    }
    on_progress(progress.clone());
    let result = start().and_then(|mut judge| {
        for (table, kinds) in &work {
            sort(state, table, kinds, task, &mut judge, &mut progress, &on_progress)?;
        }
        Ok(())
    });
    // Stopping ends the helper, which looks like a failure from here.
    if task.is_stopped() {
        progress.stopped = true;
        return Ok(progress);
    }
    result.map(|()| progress)
}

fn sort(
    state: &AppState,
    table: &str,
    kinds: &[Kind],
    task: &Task,
    judge: &mut impl Judge,
    progress: &mut AiProgress,
    on_progress: &impl Fn(AiProgress),
) -> AppResult<()> {
    let mut options = Options::default();
    let mut unsaved = Vec::new();
    let mut wait = SAVE_AFTER;
    let mut saved = Instant::now();
    for batch in kinds.chunks(BATCH) {
        if task.is_stopped() {
            break;
        }
        match ask(state, table, batch, judge, &mut options) {
            Ok(answers) => {
                for answer in &answers {
                    progress.done += answer.kind.rows;
                    match answer.entry {
                        Some((_, true)) => progress.categorized += answer.kind.rows,
                        Some((_, false)) => progress.unsure += answer.kind.rows,
                        None => {}
                    }
                }
                unsaved.extend(answers);
            }
            Err(error) => {
                save(state, table, &unsaved)?;
                return Err(error);
            }
        }
        if saved.elapsed() >= wait {
            let start = Instant::now();
            save(state, table, &unsaved)?;
            unsaved.clear();
            wait = SAVE_AFTER.max(start.elapsed() * SAVE_SHARE);
            saved = Instant::now();
        }
        on_progress(progress.clone());
    }
    save(state, table, &unsaved)
}

fn ask<'a>(
    state: &AppState,
    table: &str,
    batch: &'a [Kind],
    judge: &mut impl Judge,
    options: &mut Options,
) -> AppResult<Vec<Answer<'a>>> {
    // The user goes on working during a run, so everything is read again for each batch.
    let questions = {
        let connection = state.db.reader()?;
        let target = Target::find(&connection, table)?;
        let current = Options::load(&connection, &target.setup.list_id)?;
        if current.ids.is_empty() {
            return Err(AppError::invalid("Add some categories first."));
        }
        if current != *options {
            judge.choose_from(TASK, &current.texts)?;
            *options = current;
        }
        questions(&connection, &target, batch, options)?
    };
    let answers = judge.ask(&questions)?;
    Ok(batch
        .iter()
        .zip(&answers)
        .map(|(kind, answer)| Answer {
            kind,
            entry: options
                .pick(answer)
                .map(|choice| (options.ids[choice.option].clone(), choice.is_certain)),
        })
        .collect())
}

/// The kinds of rows that fit a condition. The ones with the most rows come first, so most of the
/// table is done early.
pub fn kinds(connection: &Connection, target: &Target, condition: &str) -> AppResult<Vec<Kind>> {
    let pattern = target.pattern()?;
    let context: String =
        target.context.iter().map(|column| format!(", {}", summary(column))).collect();
    let sql = format!(
        "FROM (
             SELECT {pattern} AS __fidashy_pattern, count(*) AS __fidashy_rows,
                 any_value(rowid) {context}
             FROM {} WHERE {condition} GROUP BY 1
         ) WHERE __fidashy_pattern IS NOT NULL ORDER BY __fidashy_rows DESC, __fidashy_pattern",
        target.table,
    );
    let kinds = connection
        .prepare(&sql)?
        .query_map([], |row| {
            let mut context = String::new();
            for (index, column) in target.context.iter().enumerate() {
                if let Some(value) = row.get::<_, Option<String>>(index + 3)? {
                    context.push_str(&format!("\n{}: {}", column.name, cut(&value)));
                }
            }
            Ok(Kind { pattern: row.get(0)?, rows: row.get(1)?, example: row.get(2)?, context })
        })?
        .collect::<Result<_, _>>()?;
    Ok(kinds)
}

/// SQL for what a column says about a whole kind of rows: a range, or the most common text.
fn summary(column: &TableColumn) -> String {
    let name = quote(&column.name);
    match column.kind {
        ColumnType::Text | ColumnType::Boolean => format!("CAST(mode({name}) AS VARCHAR)"),
        _ => format!(
            "CASE WHEN min({name}) = max({name}) THEN CAST(min({name}) AS VARCHAR)
                 ELSE min({name}) || ' to ' || max({name}) END"
        ),
    }
}

/// What the model reads about each kind: the text of one of its rows, and the context.
pub fn texts(connection: &Connection, target: &Target, kinds: &[Kind]) -> AppResult<Vec<String>> {
    let values = target
        .identifying
        .iter()
        .map(|column| format!("CAST({} AS VARCHAR)", quote(&column.name)))
        .collect::<Vec<_>>()
        .join(", ");
    let rows = kinds.iter().map(|kind| kind.example.to_string()).collect::<Vec<_>>().join(", ");
    let texts: HashMap<u64, String> = connection
        .prepare(&format!(
            "SELECT rowid, concat_ws(', ', {values}) FROM {} WHERE rowid IN ({rows})",
            target.table
        ))?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(kinds
        .iter()
        .map(|kind| {
            // The row may have been deleted in the meantime. The words are still right.
            let text = texts.get(&kind.example).unwrap_or(&kind.pattern);
            // A line break would look like the start of the context.
            format!("{}{}", cut(&text.replace(['\n', '\r'], " ")), kind.context)
        })
        .collect())
}

fn questions(
    connection: &Connection,
    target: &Target,
    batch: &[Kind],
    options: &Options,
) -> AppResult<Vec<Question>> {
    let known = Known::load(connection, &target.setup.list_id, options)?;
    Ok(texts(connection, target, batch)?
        .into_iter()
        .zip(batch)
        .map(|(text, kind)| Question {
            text: format!("Row: {text}"),
            examples: known.like(&kind.pattern),
        })
        .collect())
}

pub fn cut(text: &str) -> String {
    text.chars().take(MAX_LENGTH).collect()
}

/// Everything that a row can be sorted into. A category with subcategories is an option as well,
/// for rows that fit into none of those.
#[derive(Debug, Default, PartialEq)]
struct Options {
    ids: Vec<String>,
    labels: Vec<Label>,
    /// What the model reads, with the description.
    texts: Vec<String>,
}

#[derive(Debug, PartialEq)]
struct Choice {
    option: usize,
    is_certain: bool,
}

impl Options {
    fn load(connection: &Connection, list_id: &str) -> AppResult<Self> {
        Ok(lists::load(connection, list_id)?.map(|list| Self::of(&list)).unwrap_or_default())
    }

    fn of(list: &CategoryList) -> Self {
        let mut options = Self::default();
        for category in &list.categories {
            let label = Label { category: category.name.clone(), subcategory: None };
            options.push(&category.id, label, &category.description);
            for sub in &category.subcategories {
                let label =
                    Label { category: category.name.clone(), subcategory: Some(sub.name.clone()) };
                options.push(&sub.id, label, &sub.description);
            }
        }
        options
    }

    fn push(&mut self, id: &str, label: Label, description: &str) {
        self.ids.push(id.to_string());
        let mut text = label.category.clone();
        if let Some(sub) = &label.subcategory {
            text.push_str(&format!(": {sub}"));
        }
        if !description.is_empty() {
            text.push_str(&format!(" ({description})"));
        }
        self.texts.push(text);
        self.labels.push(label);
    }

    /// The best subcategory of the best category. Several subcategories may share what speaks for
    /// their category. None if the answer is “none of them”.
    fn pick(&self, answer: &[f32]) -> Option<Choice> {
        let none = answer.get(self.labels.len()).copied().unwrap_or_default();
        let mut categories: Vec<(&str, f32)> = Vec::new();
        for (label, chance) in self.labels.iter().zip(answer) {
            match categories.last_mut() {
                Some((name, sum)) if *name == label.category => *sum += chance,
                _ => categories.push((&label.category, *chance)),
            }
        }
        let (category, chance) = categories.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        if none >= chance {
            return None;
        }
        let option = (0..self.labels.len())
            .filter(|&index| self.labels[index].category == category)
            .max_by(|&a, &b| answer[a].total_cmp(&answer[b]))?;
        Some(Choice { option, is_certain: answer[option] >= CERTAIN })
    }
}

/// The kinds of rows whose category the user decided, ready to look for similar ones.
struct Known {
    kinds: Vec<(String, usize)>,
    /// The kinds that have a word.
    words: HashMap<String, Vec<usize>>,
}

impl Known {
    fn load(connection: &Connection, list_id: &str, options: &Options) -> AppResult<Self> {
        let kinds = connection
            .prepare("SELECT pattern, entry_id FROM categories.memory WHERE list_id = ?")?
            .query_map([list_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, _>>()?;
        let options: HashMap<_, _> =
            options.ids.iter().enumerate().map(|(index, id)| (id, index)).collect();
        Ok(Self::new(
            kinds
                .into_iter()
                .filter_map(|(pattern, id)| Some((pattern, *options.get(&id)?)))
                .collect(),
        ))
    }

    fn new(kinds: Vec<(String, usize)>) -> Self {
        let mut words: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, (pattern, _)) in kinds.iter().enumerate() {
            for word in distinct(pattern) {
                words.entry(word.to_string()).or_default().push(index);
            }
        }
        Self { kinds, words }
    }

    fn weight(&self, word: &str) -> f64 {
        let kinds = self.words.get(word).map_or(0, Vec::len);
        ((self.kinds.len() + 1) as f64 / (kinds + 1) as f64).ln() + 0.1
    }

    /// The most similar kinds first.
    fn like(&self, pattern: &str) -> Vec<Example> {
        let sum = |pattern: &str| distinct(pattern).iter().map(|w| self.weight(w)).sum::<f64>();
        let mut shared: HashMap<usize, f64> = HashMap::new();
        for word in distinct(pattern) {
            let kinds = self.words.get(word).map_or(&[][..], Vec::as_slice);
            if kinds.len() <= MAX_KINDS_OF_WORD {
                for &kind in kinds {
                    *shared.entry(kind).or_default() += self.weight(word);
                }
            }
        }
        let own = sum(pattern);
        let mut found: Vec<_> = shared
            .into_iter()
            .map(|(kind, shared)| (shared / (own + sum(&self.kinds[kind].0) - shared), kind))
            .filter(|(likeness, _)| *likeness >= MIN_LIKENESS)
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        found
            .into_iter()
            .take(EXAMPLES)
            .map(|(_, kind)| {
                let (pattern, option) = &self.kinds[kind];
                Example { text: cut(pattern), option: *option }
            })
            .collect()
    }
}

fn distinct(pattern: &str) -> HashSet<&str> {
    pattern.split(' ').collect()
}

/// Fills in the rows that still have no category. What the user did in the meantime wins.
fn save(state: &AppState, table: &str, answers: &[Answer]) -> AppResult<()> {
    if answers.is_empty() {
        return Ok(());
    }
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let target = Target::find(&transaction, table)?;
    let options = Options::load(&transaction, &target.setup.list_id)?;
    let labels: HashMap<_, _> = options.ids.iter().zip(&options.labels).collect();
    let text = |value: Option<&String>| {
        value.map_or("CAST(NULL AS VARCHAR)".to_string(), |value| literal(value))
    };
    let mut values = Vec::new();
    let mut patterns = Vec::new();
    for Answer { kind, entry } in answers {
        let label = match entry {
            // The category may be gone, or have another name by now.
            Some((id, _)) => match labels.get(id) {
                Some(label) => Some(label),
                None => continue,
            },
            None => None,
        };
        let is_certain = matches!(entry, Some((_, true)));
        values.push(format!(
            "({}, {}, {}, {})",
            literal(&kind.pattern),
            text(label.map(|label| &label.category)),
            text(label.and_then(|label| label.subcategory.as_ref())),
            literal(if is_certain { BY_AI } else { UNSURE }),
        ));
        patterns.push(kind.pattern.clone());
    }
    if patterns.is_empty() {
        return Ok(());
    }
    transaction.execute(
        &format!(
            "UPDATE {} SET {} = __fidashy_category, {} = __fidashy_subcategory, {} = __fidashy_origin
             FROM (VALUES {}) __fidashy_results(__fidashy_pattern, __fidashy_category,
                 __fidashy_subcategory, __fidashy_origin)
             WHERE {} AND {} AND {} = __fidashy_pattern",
            target.table,
            target.category,
            target.subcategory,
            target.origin,
            values.join(", "),
            target.is_unasked(),
            target.is_any_of(&patterns)?,
            target.pattern()?,
        ),
        [],
    )?;
    target.recalculate(&transaction)?;
    transaction.commit()?;
    Ok(())
}

impl Target {
    /// SQL for whether a row has no category, and neither the user nor the AI looked at it.
    fn is_unasked(&self) -> String {
        let decided = [SKIPPED, UNSURE].map(literal).join(", ");
        format!("{} IS NULL AND coalesce({}, '') NOT IN ({decided})", self.category, self.origin)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use tempfile::TempDir;

    use super::super::model::{Categorization, Category, RowPlace, RunOutcome};
    use super::super::rows;
    use super::*;
    use crate::core::error::AppError;
    use crate::core::testing;

    /// Answers with the option whose text comes right after “!” in the question, with a certainty
    /// that depends on whether it says “sure”.
    #[derive(Default)]
    struct Fake<'a> {
        options: Vec<String>,
        asked: Option<&'a RefCell<Vec<Question>>>,
        /// Runs before each answer.
        meanwhile: Option<&'a dyn Fn() -> AppResult<()>>,
    }

    impl Judge for Fake<'_> {
        fn choose_from(&mut self, _: &str, options: &[String]) -> AppResult<()> {
            self.options = options.to_vec();
            Ok(())
        }

        fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>> {
            if let Some(meanwhile) = self.meanwhile {
                meanwhile()?;
            }
            if let Some(asked) = self.asked {
                asked.borrow_mut().extend_from_slice(questions);
            }
            Ok(questions
                .iter()
                .map(|question| {
                    let chance = if question.text.contains("sure") { 0.95 } else { 0.6 };
                    let mut answer: Vec<_> = self
                        .options
                        .iter()
                        .map(|option| {
                            if question.text.contains(&format!("!{option}")) { chance } else { 0.0 }
                        })
                        .collect();
                    answer.push(1.0 - answer.iter().sum::<f32>());
                    answer
                })
                .collect())
        }
    }

    fn list() -> CategoryList {
        let category = |name: &str, subcategories| Category {
            id: name.to_lowercase(),
            name: name.into(),
            description: String::new(),
            subcategories,
        };
        CategoryList {
            id: "costs".into(),
            name: "Costs".into(),
            categories: vec![
                category("Rent", vec![]),
                category("Insurance", vec![category("House", vec![])]),
            ],
        }
    }

    fn setup(texts: &[&str]) -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let values = texts
            .iter()
            .enumerate()
            .map(|(index, text)| format!("({}, {index}.5)", literal(text)))
            .collect::<Vec<_>>()
            .join(", ");
        execute(&state, &format!("CREATE TABLE t AS FROM (VALUES {values}) v(pattern, amount)"));
        save_list(&state, list()).unwrap();
        (state, dir)
    }

    fn save_list(state: &AppState, list: CategoryList) -> AppResult<()> {
        let (identifying, context) = (vec!["pattern".into()], vec!["amount".into()]);
        lists::save(state, &list)?;
        let list_id = list.id;
        lists::assign_to_table(
            state,
            &Categorization { table: "t".into(), list_id, identifying, context },
        )
    }

    fn execute(state: &AppState, sql: &str) {
        state.db.writer().execute_batch(sql).unwrap();
    }

    fn found(state: &AppState) -> Vec<String> {
        let sql = "SELECT concat_ws('/', \"Fidashy category\", \"Fidashy subcategory\",
                       \"Categorized by\") FROM t ORDER BY rowid";
        testing::rows(state, sql).into_iter().map(|mut row| row.remove(0).unwrap()).collect()
    }

    fn run_with(state: &AppState, judge: Fake) -> AiProgress {
        run(state, "t", &Task::default(), || Ok(judge), |_| {}).unwrap()
    }

    #[test]
    fn asks_once_per_kind_and_marks_what_is_unclear() {
        let (state, _dir) = setup(&[
            "sure !Rent 1001",
            "sure !Rent 1002",
            "maybe !Insurance: House",
            "whatever",
            "20240101",
            "Miete Köln",
        ]);
        rows::assign(&state, &RowPlace { table: "t".into(), row: 5 }, Some("rent")).unwrap();
        rows::remember(&state, "t", "rent", "miete köln").unwrap();
        rows::remember(&state, "t", "house", "sure whatever").unwrap();
        let asked = RefCell::default();
        let progress = run_with(&state, Fake { asked: Some(&asked), ..Fake::default() });
        let expected = AiProgress { done: 4, total: 4, categorized: 2, unsure: 1, stopped: false };
        assert_eq!(progress, expected);
        let rent = "Rent/AI".to_string();
        let expected =
            [&rent, &rent, "Insurance/House/Check", "Check", "", "Rent/You"].map(String::from);
        assert_eq!(found(&state), expected);

        let asked = asked.into_inner();
        assert_eq!(asked.len(), 3);
        assert!(asked[0].text.starts_with("Row: sure !Rent 100"), "{asked:?}");
        assert!(asked[0].text.ends_with("\namount: 0.5 to 1.5"), "{asked:?}");
        assert_eq!(asked[0].examples, [Example { text: "sure whatever".into(), option: 2 }]);
        assert_eq!(asked[1].examples, []);

        // Nothing is asked twice, not even what fits nowhere, until the list changes.
        assert_eq!(run_with(&state, Fake::default()).total, 0);
        let mut longer = list();
        longer.categories[0].subcategories =
            vec![Category { id: "w".into(), name: "Whatever".into(), ..Category::default() }];
        save_list(&state, longer).unwrap();
        assert_eq!(run_with(&state, Fake::default()).total, 1);
        assert_eq!(rows::clear_automatic(&state, "t").unwrap(), 4);
        assert_eq!(rows::count_open(&state, "t").unwrap(), 5);
    }

    #[test]
    fn confirming_a_guess_settles_all_rows_of_the_kind() {
        let (state, _dir) = setup(&["maybe !Rent 1001", "maybe !Rent 1002"]);
        run_with(&state, Fake::default());
        assert_eq!(found(&state), ["Rent/Check", "Rent/Check"]);
        let place = RowPlace { table: "t".into(), row: 0 };
        rows::assign(&state, &place, Some("rent")).unwrap();
        let similar = rows::find_similar(&state, &place, "rent").unwrap();
        assert!(similar.groups.is_empty());
        rows::remember(&state, "t", "rent", &similar.pattern.unwrap()).unwrap();
        assert_eq!(found(&state), ["Rent/You", "Rent/Memory"]);
        execute(&state, "INSERT INTO t(pattern) VALUES ('maybe !Rent 1003')");
        let outcome = rows::categorize(&state, "t").unwrap();
        assert_eq!(outcome, RunOutcome { categorized: 1, open: 0 });
    }

    #[test]
    fn what_the_user_does_during_a_run_wins() {
        let (state, _dir) = setup(&["sure !Rent 1001", "sure !Rent 1002", "sure !Insurance"]);
        let meanwhile = || {
            rows::assign(&state, &RowPlace { table: "t".into(), row: 0 }, Some("house")).unwrap();
            let mut fewer = list();
            fewer.categories[0].name = "Lease".into();
            fewer.categories.truncate(2);
            save_list(&state, fewer)
        };
        run_with(&state, Fake { meanwhile: Some(&meanwhile), ..Fake::default() });
        assert_eq!(found(&state), ["Insurance/House/You", "Lease/AI", "Insurance/AI"]);
    }

    #[test]
    fn a_stopped_run_keeps_what_is_done_and_goes_on_later() {
        let texts: Vec<_> =
            (0..BATCH + 2).map(|i| format!("sure !Rent {}", "x".repeat(i + 1))).collect();
        let (state, _dir) = setup(&texts.iter().map(String::as_str).collect::<Vec<_>>());
        let task = Task::default();
        let stop = |progress: AiProgress| {
            if progress.done > 0 {
                task.stop();
            }
        };
        let progress = run(&state, "t", &task, || Ok(Fake::default()), stop).unwrap();
        assert!(progress.stopped);
        assert_eq!(progress.done, BATCH as u64);
        assert_eq!(rows::count_open(&state, "t").unwrap(), 2);
        assert_eq!(run_with(&state, Fake::default()).done, 2);

        // The same goes for a failure.
        rows::clear_automatic(&state, "t").unwrap();
        let calls = std::cell::Cell::new(0);
        let break_later = || {
            calls.set(calls.get() + 1);
            if calls.get() == 2 { Err(AppError::invalid("crash")) } else { Ok(()) }
        };
        let judge = Fake { meanwhile: Some(&break_later), ..Fake::default() };
        assert!(run(&state, "t", &Task::default(), || Ok(judge), |_| {}).is_err());
        assert_eq!(rows::count_open(&state, "t").unwrap(), 2);
        run_with(&state, Fake::default());

        // Without anything to do, the model does not even start.
        let start = || -> AppResult<Fake> { Err(AppError::invalid("no model")) };
        assert_eq!(run(&state, "t", &Task::default(), start, |_| {}).unwrap().total, 0);
        execute(&state, "INSERT INTO t(pattern) VALUES ('new')");
        assert!(run(&state, "t", &Task::default(), start, |_| {}).is_err());
    }

    #[test]
    fn subcategories_speak_for_their_category() {
        let mut described = list();
        described.categories[1].description = "Against damage".into();
        let options = Options::of(&described);
        assert_eq!(options.texts, ["Rent", "Insurance (Against damage)", "Insurance: House"]);
        let choice = |option, is_certain| Some(Choice { option, is_certain });
        assert_eq!(options.pick(&[0.4, 0.25, 0.3, 0.05]), choice(2, false));
        assert_eq!(options.pick(&[0.0, 0.92, 0.03, 0.05]), choice(1, true));
        assert_eq!(options.pick(&[0.2, 0.1, 0.1, 0.6]), None);
    }

    #[test]
    fn finds_similar_kinds_by_rare_words() {
        let kinds =
            ["re gmbh telekom", "re gmbh miete", "re gmbh strom", "allianz kfz", "allianz haus"];
        let known = Known::new(kinds.iter().enumerate().map(|(i, k)| (k.to_string(), i)).collect());
        let options = |pattern: &str| -> Vec<usize> {
            known.like(pattern).into_iter().map(|example| example.option).collect()
        };
        assert_eq!(options("telekom re gmbh vertrag")[0], 0);
        assert_eq!(options("allianz leben"), [3, 4]);
        assert!(options("bäcker").is_empty());
    }
}
