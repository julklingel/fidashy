//! Lets the AI model find the columns of different tables that belong together although their names
//! differ, such as cost and price.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::ai::{Task, Writer};
use crate::core::AppState;
use crate::core::calculated;
use crate::core::columns::ColumnType;
use crate::core::database;
use crate::core::error::AppResult;
use crate::core::grammar::literal;
use crate::core::linked::LinkedTable;
use crate::core::samples;

/// What the model writes for a column that fits none.
const NONE: &str = "(none)";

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
    name: String,
    description: String,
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
        self.description = format!("{}; {}: {}", self.description, other.name, other.description);
    }
}

/// Finds pairs among the columns that a linked table has so far. Names that are the same need no
/// model, so the interface has paired them before. Returns nothing if it was stopped.
pub fn suggest<W: Writer>(
    state: &AppState,
    definition: &LinkedTable,
    task: &Task,
    start: impl FnOnce() -> AppResult<W>,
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
fn find<W: Writer>(
    mut groups: Vec<Group>,
    tables: usize,
    start: impl FnOnce() -> AppResult<W>,
) -> AppResult<Vec<Match>> {
    let mut matches = Vec::new();
    let (mut start, mut writer) = (Some(start), None);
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
                writer = Some(start()?);
            }
            let Some(writer) = &mut writer else { break };
            let mut answer = String::new();
            writer.write(&request(&open, &options), &grammar(&open, &options), &mut |piece| {
                answer.push_str(piece);
            })?;
            pairs = read(&answer, &open, &options);
        }
        for (from, into) in pairs {
            let Some(place) = asked.iter().position(|group| group.index == from) else { continue };
            let Some(target) = rest.iter_mut().find(|group| group.index == into) else { continue };
            // Two columns of a table can want the same one. The first one has it by now.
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

fn request(open: &[&Group], options: &[&Group]) -> String {
    let list = |groups: &[&Group]| -> String {
        groups.iter().map(|group| format!("- {}: {}\n", group.name, group.description)).collect()
    };
    format!(
        "Tables from different sources are put together into one, so that the rows of all of them \
         stand below each other. Columns with the same meaning become one column, even if their \
         names differ or are in another language.\n\n\
         These columns are there so far:\n{}\n\
         These are the columns of the next table:\n{}\n\
         For each column of the next table, write which of the columns that are there has the same \
         meaning, or {NONE}. A person who reads the result has to find the same kind of value in \
         the whole column. A column that is only related does not count, such as a discount and a \
         price, or a balance and an amount. Write {NONE} if in doubt. Each column that is there can be used once. A calculated column was made to match other tables, so \
         prefer it to the columns in its formula. Write one \
         line for each column of the next table, in the form:\n\
         column of the next table = column that is there",
        list(options),
        list(open),
    )
}

/// One line for each open column. It can only be paired with columns of a type that fits.
fn grammar(open: &[&Group], options: &[&Group]) -> String {
    let lines = open.iter().map(|group| {
        let names = options
            .iter()
            .filter(|option| option.fits(group))
            .map(|option| literal(&option.name))
            .chain([literal(NONE)])
            .collect::<Vec<_>>()
            .join(" | ");
        format!("{} ({names}) \"\\n\"", literal(&format!("{} = ", group.name)))
    });
    format!("root ::= {}\n", lines.collect::<Vec<_>>().join(" "))
}

/// The positions of the columns that belong together.
fn read(answer: &str, open: &[&Group], options: &[&Group]) -> Vec<(usize, usize)> {
    open.iter()
        .zip(answer.lines())
        .filter_map(|(group, line)| {
            let name = line.strip_prefix(&format!("{} = ", group.name))?;
            let option = options.iter().find(|option| option.name == name && option.fits(group))?;
            Some((group.index, option.index))
        })
        .collect()
}

fn groups(state: &AppState, definition: &LinkedTable) -> AppResult<Vec<Group>> {
    let connection = state.db.reader()?;
    let mut known = HashMap::new();
    for (position, table) in definition.sources.iter().enumerate() {
        let columns = database::table_columns(&connection, table)?;
        let descriptions = samples::describe(&connection, table, &columns)?;
        let formulas = calculated::formulas(&connection, table)?;
        for (column, mut description) in columns.into_iter().zip(descriptions) {
            if let Some(formula) = formulas.get(&column.name) {
                description.push_str(&format!(", calculated as {}", one_line(formula)));
            }
            known.insert((table.as_str(), column.name), (position, column.kind, description));
        }
    }
    let mut groups = Vec::with_capacity(definition.columns.len());
    for (index, column) in definition.columns.iter().enumerate() {
        let mut group = Group {
            index,
            tables: HashSet::new(),
            kind: None,
            name: one_line(&column.name),
            description: String::new(),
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
            if !group.description.is_empty() {
                group.description.push_str("; ");
            }
            // The user may have given the linked column another name.
            if link.column != column.name {
                group.description.push_str(&format!("{}: ", one_line(&link.column)));
            }
            group.description.push_str(description);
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
    use std::cell::RefCell;

    use super::*;
    use crate::core::error::AppError;
    use crate::core::linked::{ColumnLink, LinkedColumn};
    use crate::core::testing;
    use tempfile::TempDir;

    /// Pairs columns by a fixed list, and keeps what it was asked.
    struct Fake<'a>(&'a RefCell<Vec<String>>);

    const PAIRS: [(&str, &str); 4] =
        [("price", "cost"), ("old price", "cost"), ("Preis", "cost"), ("note", "cost")];

    impl Writer for Fake<'_> {
        fn write(
            &mut self,
            request: &str,
            grammar: &str,
            on_text: &mut dyn FnMut(&str),
        ) -> AppResult<()> {
            self.0.borrow_mut().push(format!("{request}\n{grammar}"));
            for line in grammar.trim_start_matches("root ::= ").split("\"\\n\"") {
                let Some((name, _)) = line.trim().trim_start_matches('"').split_once(" = ") else {
                    continue;
                };
                let other = PAIRS.iter().find(|pair| pair.0 == name).map_or(NONE, |pair| pair.1);
                on_text(&format!("{name} = "));
                on_text(&format!("{other}\n"));
            }
            Ok(())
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
        let asked = RefCell::default();
        suggest(state, definition, &Task::default(), || Ok(Fake(&asked)))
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
                &[("south", "price")],
                &[("south", "old price")],
                &[("south", "note")],
                &[("south", "bonus")],
                &[("west", "Preis")],
                &[("west", "paid")],
            ],
        );
        // `cost` is taken when it is the turn of `old price`, and `note` is text.
        let asked = RefCell::default();
        let found = suggest(&state, &definition, &Task::default(), || Ok(Fake(&asked)));
        let pairs = [(2, 1), (6, 1)].map(|(from, into)| Match { from, into });
        assert_eq!(found.unwrap().unwrap(), pairs);
        let asked = asked.into_inner();
        assert_eq!(asked.len(), 2);
        assert!(asked[0].contains("\n- cost: whole number, from 1 to 1\n"), "{}", asked[0]);
        assert!(asked[0].contains("\"bonus = \" (\"cost\" | \"(none)\") \"\\n\""), "{}", asked[0]);
        assert!(!asked[0].contains("note"), "{}", asked[0]);
        assert!(asked[1].contains("; price: decimal number, from 1.5"), "{}", asked[1]);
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

    /// Set `FIDASHY_MODEL` to the path of the model.
    #[test]
    #[ignore = "needs the model"]
    fn the_model_pairs_columns() {
        let (state, _dir) = testing::state();
        let sql = "CREATE TABLE bank AS SELECT DATE '2024-01-03' AS \"Date\", 'Miete' AS \"Payee\",
                 'OUT' AS \"Direction\", 84.5::DOUBLE AS \"Amount\", 'DE01' AS \"Account\";
             CREATE TABLE card AS SELECT DATE '2024-01-08' AS \"Day\", 'Bakery' AS \"Shop\",
                 -4.8::DOUBLE AS \"Value\", 12 AS \"Points\";
             CREATE TABLE konto AS SELECT DATE '2024-03-01' AS \"Buchungstag\",
                 'Stadtwerke' AS \"Empfänger\", -90.1::DOUBLE AS \"Betrag\", 'EUR' AS \"Währung\",
                 1200.5::DOUBLE AS \"Saldo\", 'Strom März' AS \"Verwendungszweck\";
             CREATE TABLE north AS SELECT 'milk' AS product, 3 AS quantity, 1.2::DOUBLE AS cost,
                 true AS organic;
             CREATE TABLE south AS SELECT 'bread' AS item, 7 AS pieces, 2.5::DOUBLE AS price,
                 0.2::DOUBLE AS discount, false AS in_stock;";
        {
            let connection = state.db.writer();
            connection.execute_batch(sql).unwrap();
            let sql =
                "CREATE TABLE signed AS SELECT *, -84.5::DOUBLE AS \"Signed amount\" FROM bank";
            connection.execute_batch(sql).unwrap();
            let formula = r#"IF([Direction] = "OUT", [Amount] * -1, [Amount])"#;
            calculated::save(&connection, "signed", "Signed amount", formula).unwrap();
        }
        type Case<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);
        let cases: &[Case] = &[
            (&["bank", "card"], &[("Day", "Date"), ("Shop", "Payee"), ("Value", "Amount")]),
            (
                &["signed", "card"],
                &[("Day", "Date"), ("Shop", "Payee"), ("Value", "Signed amount")],
            ),
            (
                &["bank", "card", "konto"],
                &[
                    ("Betrag", "Amount"),
                    ("Buchungstag", "Date"),
                    ("Day", "Date"),
                    ("Empfänger", "Payee"),
                    ("Shop", "Payee"),
                    ("Value", "Amount"),
                ],
            ),
            (
                &["north", "south"],
                &[("item", "product"), ("pieces", "quantity"), ("price", "cost")],
            ),
        ];
        let extra = crate::ai::with_model(|model| {
            let mut extra = 0;
            for (sources, expected) in cases {
                let connection = state.db.reader().unwrap();
                let mut links = Vec::new();
                for table in *sources {
                    let columns = database::table_columns(&connection, table).unwrap();
                    links.extend(columns.into_iter().map(|column| [(*table, column.name)]));
                }
                let links: Vec<Vec<(&str, &str)>> =
                    links.iter().map(|[(table, name)]| vec![(*table, name.as_str())]).collect();
                let links: Vec<_> = links.iter().map(Vec::as_slice).collect();
                let definition = definition(sources, &links);
                let started = std::time::Instant::now();
                let found = suggest(&state, &definition, &Task::default(), || Ok(&mut *model));
                let name = |index: usize| definition.columns[index].name.as_str();
                let mut found: Vec<_> = found
                    .unwrap()
                    .unwrap()
                    .iter()
                    .map(|found| (name(found.from), name(found.into)))
                    .collect();
                found.sort_unstable();
                println!("{sources:?} {found:?} {:?}", started.elapsed());
                assert!(expected.iter().all(|pair| found.contains(pair)), "{found:?}");
                extra += found.len() - expected.len();
            }
            extra
        });
        // The user checks the pairs, so a wrong one is not the end.
        assert!(extra <= 1, "{extra} wrong pairs");
    }
}
