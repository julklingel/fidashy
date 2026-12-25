//! Lets the AI model find the columns of different tables that belong together although their names
//! differ, such as cost and price.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::ai::{Judge, Question, Task};
use crate::core::AppState;
use crate::core::columns::ColumnType;
use crate::core::database;
use crate::core::error::AppResult;
use crate::core::linked::LinkedTable;
use crate::core::samples;

/// What the model is asked to do.
const TASK: &str = "Several tables are put together into one, with the rows of all of them. Find \
                    the column that has the same meaning as the given one, so that the values of \
                    both can stand in one column. The names can differ or be in another language, \
                    such as cost, price and Preis. Two columns do not belong together only because \
                    their values look alike.\n\nColumns:";
/// Less likely pairs are left to the user.
const LIKELY: f32 = 0.6;

/// Two columns of the linked table that belong together, as positions in its definition.
#[derive(Debug, PartialEq, Serialize)]
pub struct Match {
    /// This one goes away.
    pub from: usize,
    /// This one gets its source columns.
    pub into: usize,
}

/// A column of the linked table with what the model gets to know about it.
struct Group {
    index: usize,
    /// Positions of the tables that fill it.
    tables: HashSet<usize>,
    /// Missing if nothing fills it yet.
    kind: Option<ColumnType>,
    text: String,
}

impl Group {
    /// The first table that fills it. A column that nothing fills comes before all others.
    fn first(&self) -> Option<usize> {
        self.tables.iter().min().copied()
    }

    fn fits(&self, other: &Self) -> bool {
        let has_common_type = self.kind.zip(other.kind).is_none_or(|(a, b)| {
            // Everything can be shown as text, but such a column is of little use.
            a == b || a.common(b) != ColumnType::Text
        });
        has_common_type && self.tables.is_disjoint(&other.tables)
    }

    fn take(&mut self, other: Self) {
        self.tables.extend(other.tables);
        self.kind = match (self.kind, other.kind) {
            (Some(a), Some(b)) => Some(a.common(b)),
            (a, b) => a.or(b),
        };
        self.text = format!("{}; also {}", self.text, other.text);
    }
}

/// Finds pairs among the columns that a linked table has so far. Names that are the same need no
/// model, so the interface has paired them before. Returns nothing if it was stopped.
pub fn suggest<J: Judge>(
    state: &AppState,
    definition: &LinkedTable,
    task: &Task,
    start: impl FnOnce() -> AppResult<J>,
) -> AppResult<Option<Vec<Match>>> {
    let groups = groups(state, definition)?;
    let result = find(groups, definition.sources.len(), start);
    // Stopping ends the helper, which looks like a failure from here.
    if task.is_stopped() {
        return Ok(None);
    }
    result.map(Some)
}

/// Goes through the tables, and compares the columns of each one with those of the tables before.
fn find<J: Judge>(
    mut groups: Vec<Group>,
    tables: usize,
    start: impl FnOnce() -> AppResult<J>,
) -> AppResult<Vec<Match>> {
    let mut matches = Vec::new();
    let (mut start, mut judge) = (Some(start), None);
    for table in 0..tables {
        let (mut asked, mut rest): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|group| group.first() == Some(table));
        let is_option =
            |group: &&Group| group.first() < Some(table) && asked.iter().any(|a| a.fits(group));
        let options: Vec<_> = rest.iter().filter(is_option).collect();
        let is_open = |group: &&Group| options.iter().any(|option| option.fits(group));
        let open: Vec<_> = asked.iter().filter(is_open).collect();
        let mut pairs = Vec::new();
        if !open.is_empty() {
            // Loading the model takes long, so it only happens if there is something to ask.
            if let Some(start) = start.take() {
                judge = Some(start()?);
            }
            let Some(judge) = &mut judge else { break };
            let texts: Vec<_> = options.iter().map(|option| option.text.clone()).collect();
            judge.choose_from(TASK, &texts)?;
            let questions: Vec<_> = open
                .iter()
                .map(|group| Question { text: group.text.clone(), examples: Vec::new() })
                .collect();
            for (group, answer) in open.iter().zip(judge.ask(&questions)?) {
                let likely = options.iter().zip(answer).filter(|(option, _)| option.fits(group));
                pairs.extend(
                    likely
                        .filter(|(_, chance)| *chance >= LIKELY)
                        .map(|(option, chance)| (chance, group.index, option.index)),
                );
            }
        }
        // Two columns of a table can want the same one. The more likely one gets it.
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, from, into) in pairs {
            let Some(place) = asked.iter().position(|group| group.index == from) else { continue };
            let Some(target) = rest.iter_mut().find(|group| group.index == into) else { continue };
            if target.fits(&asked[place]) {
                target.take(asked.remove(place));
                matches.push(Match { from, into });
            }
        }
        rest.extend(asked);
        groups = rest;
    }
    Ok(matches)
}

fn groups(state: &AppState, definition: &LinkedTable) -> AppResult<Vec<Group>> {
    let connection = state.db.reader()?;
    let mut known = HashMap::new();
    for (position, table) in definition.sources.iter().enumerate() {
        let columns = database::table_columns(&connection, table)?;
        let descriptions = samples::describe(&connection, table, &columns)?;
        for (column, description) in columns.into_iter().zip(descriptions) {
            known.insert((table.as_str(), column.name), (position, column.kind, description));
        }
    }
    let mut groups = Vec::with_capacity(definition.columns.len());
    for (index, column) in definition.columns.iter().enumerate() {
        let mut group = Group {
            index,
            tables: HashSet::new(),
            kind: None,
            text: format!("“{}”", one_line(&column.name)),
        };
        for link in &column.links {
            // The table may have changed since the editor was opened.
            let Some((position, kind, description)) =
                known.get(&(link.table.as_str(), link.column.clone()))
            else {
                continue;
            };
            group.tables.insert(*position);
            group.kind = Some(group.kind.map_or(*kind, |other| other.common(*kind)));
            group.text.push_str(&format!(
                ", “{}” in the table “{}” ({description})",
                one_line(&link.column),
                one_line(&link.table)
            ));
        }
        if column.links.is_empty() || group.kind.is_some() {
            groups.push(group);
        }
    }
    Ok(groups)
}

fn one_line(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::error::AppError;
    use crate::core::linked::{ColumnLink, LinkedColumn};
    use crate::core::testing;
    use tempfile::TempDir;

    /// Knows a few pairs of column names, with how likely they are.
    struct Fake(Vec<String>);

    const PAIRS: [(&str, &str, f32); 5] = [
        ("price", "cost", 0.9),
        ("old price", "cost", 0.7),
        ("Preis", "cost", 0.8),
        ("note", "cost", 0.95),
        ("bonus", "cost", 0.3),
    ];

    impl Judge for Fake {
        fn choose_from(&mut self, task: &str, options: &[String]) -> AppResult<()> {
            assert!(task.contains("same meaning") && !options.is_empty());
            self.0 = options.to_vec();
            Ok(())
        }

        fn ask(&mut self, questions: &[Question]) -> AppResult<Vec<Vec<f32>>> {
            let chance = |question: &Question, option: &String| {
                let is_pair = |(a, b, _): &&(&str, &str, f32)| {
                    question.text.starts_with(&format!("“{a}”"))
                        && option.starts_with(&format!("“{b}”"))
                };
                PAIRS.iter().find(is_pair).map_or(0.0, |pair| pair.2)
            };
            Ok(questions
                .iter()
                .map(|question| {
                    let mut answer: Vec<_> =
                        self.0.iter().map(|option| chance(question, option)).collect();
                    answer.push(1.0 - answer.iter().sum::<f32>());
                    answer
                })
                .collect())
        }
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE north AS SELECT 'milk' AS item, 1 AS cost;
                 CREATE TABLE south AS SELECT 'milk' AS item, 1.5::DOUBLE AS price,
                     2 AS \"old price\", 'x' AS note, 3 AS bonus;
                 CREATE TABLE west AS SELECT 7 AS \"Preis\", true AS paid;",
            )
            .unwrap();
        (state, dir)
    }

    fn definition(sources: &[&str], columns: &[&[(&str, &str)]]) -> LinkedTable {
        let column = |links: &&[(&str, &str)]| LinkedColumn {
            name: links.first().map_or("cost", |link| link.1).into(),
            kind: None,
            links: links
                .iter()
                .map(|(table, column)| ColumnLink {
                    table: (*table).into(),
                    column: (*column).into(),
                })
                .collect(),
        };
        LinkedTable {
            sources: sources.iter().map(|&source| source.into()).collect(),
            columns: columns.iter().map(column).collect(),
        }
    }

    fn matches(state: &AppState, definition: &LinkedTable) -> Vec<(usize, usize)> {
        suggest(state, definition, &Task::default(), || Ok(Fake(vec![])))
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|Match { from, into }| (from, into))
            .collect()
    }

    #[test]
    fn pairs_columns_with_different_names() {
        let (state, _dir) = setup();
        let definition = definition(
            &["north", "south", "west"],
            &[
                &[("north", "item"), ("south", "item")],
                &[("north", "cost")],
                &[("south", "old price")],
                &[("south", "price")],
                &[("south", "note")],
                &[("south", "bonus")],
                &[("west", "Preis")],
                &[("west", "paid")],
            ],
        );
        // `price` is more likely than `old price`. `note` is text, and `bonus` is not likely enough.
        assert_eq!(matches(&state, &definition), [(3, 1), (6, 1)]);
    }

    #[test]
    fn fills_a_column_that_has_only_a_name() {
        let (state, _dir) = setup();
        let definition =
            definition(&["south", "west"], &[&[("west", "Preis")], &[("south", "price")], &[]]);
        assert_eq!(matches(&state, &definition), [(1, 2), (0, 2)]);
    }

    #[test]
    fn starts_the_model_only_if_there_is_something_to_ask() {
        let (state, _dir) = setup();
        let start = || -> AppResult<Fake> { Err(AppError::Internal("started".into())) };
        let run = |columns: &[&[(&str, &str)]], task: &Task| {
            suggest(&state, &definition(&["north", "south"], columns), task, start)
        };
        let task = Task::default();
        let paired: &[&[(&str, &str)]] =
            &[&[("north", "item"), ("south", "item")], &[("south", "gone")]];
        assert_eq!(run(paired, &task).unwrap(), Some(vec![]));
        let open: &[&[(&str, &str)]] = &[&[("north", "cost")], &[("south", "price")]];
        assert!(run(open, &task).is_err());
        task.stop();
        assert_eq!(run(open, &task).unwrap(), None);
    }
}
