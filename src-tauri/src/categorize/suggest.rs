//! Lets the AI model come up with categories for the rows of a table.

use std::collections::HashSet;

use uuid::Uuid;

use super::model::Category;
use super::rows::Target;
use super::run::{Kind, cut, kinds, texts};
use crate::ai::{Task, Writer};
use crate::core::AppState;
use crate::core::error::{AppError, AppResult};

/// Kinds of rows that the model gets to see. More would take long to read.
const SAMPLE: usize = 60;
/// This many of them are the most common ones. The others are from all over the rest, because rare
/// kinds are often the ones that need a category of their own.
const MOST_COMMON: usize = 40;
/// Longer texts of a row are cut.
const MAX_TEXT: usize = 120;

/// The only form in which the model can write. It ends the list itself.
const GRAMMAR: &str = r#"root ::= entry{1,10}
entry ::= "Category: " name "\nDescription: " text "\nSubcategories: " ("none" | name (", " name){1,3}) "\n\n"
name ::= [^,;:|\n\r]{2,40}
text ::= [^\n\r]{10,290}
"#;

/// Suggests categories and hands over each one as soon as it is written. `existing` are the ones
/// that the user already has. Returns false if it was stopped.
pub fn suggest<W: Writer>(
    state: &AppState,
    table: &str,
    existing: &[Category],
    task: &Task,
    start: impl FnOnce() -> AppResult<W>,
    on_category: impl Fn(Category),
) -> AppResult<bool> {
    let request = {
        let connection = state.db.reader()?;
        let target = Target::find(&connection, table)?;
        let kinds = sample(kinds(&connection, &target, "true")?);
        if kinds.is_empty() {
            return Err(AppError::invalid("The chosen columns of this table have no text."));
        }
        let texts = texts(&connection, &target, &kinds)?;
        let columns = target.identifying.iter().chain(&target.context);
        request(&columns.map(|column| column.name.as_str()).collect::<Vec<_>>(), &texts, existing)
    };
    let mut parser = Parser::new(existing);
    let result = start().and_then(|mut writer| {
        writer.write(&request, GRAMMAR, &mut |piece| {
            for category in parser.read(piece) {
                on_category(category);
            }
        })
    });
    // Stopping ends the helper, which looks like a failure from here.
    if task.is_stopped() {
        return Ok(false);
    }
    result.map(|()| true)
}

/// `kinds` has the most common ones first.
fn sample(mut kinds: Vec<Kind>) -> Vec<Kind> {
    if kinds.len() > SAMPLE {
        let rest = kinds.split_off(MOST_COMMON);
        let step = rest.len() / (SAMPLE - MOST_COMMON);
        kinds.extend(rest.into_iter().step_by(step).take(SAMPLE - MOST_COMMON));
    }
    kinds
}

fn request(columns: &[&str], rows: &[String], existing: &[Category]) -> String {
    let rows: String = rows.iter().map(|row| format!("- {}\n", short(row))).collect();
    let mut text = format!(
        "Someone wants to sort the rows of a table into categories, for example to see what they \
         spend money on. The columns are {}. These are typical rows:\n\n{rows}\n",
        columns.join(", ")
    );
    if existing.is_empty() {
        text.push_str("Suggest 5 to 10 broad categories that cover these rows.");
    } else {
        let names: Vec<_> = existing.iter().map(|category| category.name.as_str()).collect();
        text.push_str(&format!(
            "These categories exist already: {}. Suggest only categories for rows that fit into \
             none of them.",
            names.join(", ")
        ));
    }
    text.push_str(
        " Each row must fit into exactly one category. A category says what a row is for, such as \
         rent or insurance. It is never about a single company, and never a rest such as \
         \"Other\" or \"Miscellaneous\". Start with the category that has the most rows.\n\n\
         Use this form for each category:\n\
         Category: one to three words\n\
         Description: what belongs there in at most 20 words, with typical words from the rows\n\
         Subcategories: two to four general terms without names, dates or numbers, separated by \
         commas, or \"none\" if the rows are all \
         alike\n\n\
         Write the names and also the descriptions in the language of the rows. If most rows are \
         German, write only German.",
    );
    text
}

/// One line, with the context after the text.
fn short(row: &str) -> String {
    let mut lines = row.lines();
    let text: String = lines.next().unwrap_or_default().chars().take(MAX_TEXT).collect();
    lines.fold(text, |text, line| format!("{text}, {line}"))
}

/// Turns the text of the model into categories while it is being written.
struct Parser {
    line: String,
    current: Option<Category>,
    /// The names so far, in lower case. The model sometimes repeats itself.
    names: HashSet<String>,
}

impl Parser {
    fn new(existing: &[Category]) -> Self {
        let names = existing.iter().map(|category| category.name.trim().to_lowercase()).collect();
        Self { line: String::new(), current: None, names }
    }

    fn read(&mut self, piece: &str) -> Vec<Category> {
        self.line.push_str(piece);
        let mut found = Vec::new();
        while let Some(end) = self.line.find('\n') {
            let line: String = self.line.drain(..=end).collect();
            if let Some(name) = line.strip_prefix("Category:") {
                self.current = Some(category(name));
            } else if let Some(current) = &mut self.current {
                if let Some(text) = line.strip_prefix("Description:") {
                    current.description = cut(text.trim());
                } else if let Some(list) = line.strip_prefix("Subcategories:") {
                    let mut names = HashSet::from([current.name.to_lowercase()]);
                    current.subcategories = list
                        .split(',')
                        .map(category)
                        .filter(|sub| {
                            let name = sub.name.to_lowercase();
                            !name.is_empty() && name != "none" && names.insert(name)
                        })
                        .collect();
                    // The line ends the category.
                    let is_new = self.names.insert(current.name.to_lowercase());
                    found.extend(self.current.take().filter(|_| is_new));
                }
            }
        }
        found
    }
}

fn category(name: &str) -> Category {
    Category {
        id: Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        description: String::new(),
        subcategories: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::super::lists;
    use super::super::model::{Categorization, CategoryList};
    use super::*;
    use crate::core::testing;

    /// Writes a fixed text in small pieces and keeps what it was asked for.
    struct Fake<'a>(&'a str, &'a RefCell<String>);

    impl Writer for Fake<'_> {
        fn write(
            &mut self,
            request: &str,
            _: &str,
            on_text: &mut dyn FnMut(&str),
        ) -> AppResult<()> {
            *self.1.borrow_mut() = request.into();
            self.0.split_inclusive(' ').for_each(on_text);
            Ok(())
        }
    }

    fn setup(rows: &str) -> (AppState, tempfile::TempDir) {
        let (state, dir) = testing::state();
        state.db.writer().execute_batch(&format!("CREATE TABLE t AS {rows}")).unwrap();
        let list = CategoryList { id: "l".into(), name: "Costs".into(), categories: vec![] };
        lists::save(&state, &list).unwrap();
        let categorization = Categorization {
            table: "t".into(),
            list_id: "l".into(),
            identifying: vec!["Payee".into()],
            context: vec!["Amount".into()],
        };
        lists::assign_to_table(&state, &categorization).unwrap();
        (state, dir)
    }

    #[test]
    fn suggests_what_is_missing() {
        let (state, _dir) = setup(
            "FROM (VALUES ('Allianz 1001', 5), ('Allianz 1002', 7), (E'Metro\nMarkt', 9)) v(\"Payee\", \"Amount\")",
        );
        let text = "Category: Rent\nDescription: Shop and storage\nSubcategories: none\n\n\
                    Category: Goods \nDescription: What is sold: milk\nSubcategories: Dairy, dairy, goods, Bread\n\n\
                    Category: goods\nDescription: Again\nSubcategories: none\n\nCategory: Cut of";
        let existing = [Category { name: " rent".into(), ..Category::default() }];
        let (asked, found) = (RefCell::default(), RefCell::new(Vec::new()));
        let start = || Ok(Fake(text, &asked));
        let add = |category| found.borrow_mut().push(category);
        assert!(suggest(&state, "t", &existing, &Task::default(), start, add).unwrap());
        let found = found.into_inner();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].description.as_str()),
            ("Goods", "What is sold: milk")
        );
        let subs: Vec<_> = found[0].subcategories.iter().map(|sub| sub.name.as_str()).collect();
        assert_eq!(subs, ["Dairy", "Bread"]);
        let asked = asked.into_inner();
        assert!(asked.contains("columns are Payee, Amount."), "{asked}");
        assert!(asked.contains("Amount: 5 to 7\n- Metro Markt, Amount: 9\n"), "{asked}");
        assert!(asked.contains("exist already:  rent."), "{asked}");
    }

    #[test]
    fn shows_common_and_rare_kinds() {
        let kind = |index: usize| Kind {
            pattern: String::new(),
            example: index as u64,
            rows: 1,
            context: String::new(),
        };
        let chosen = |count: usize| -> Vec<u64> {
            sample((0..count).map(kind).collect()).iter().map(|kind| kind.example).collect()
        };
        assert_eq!(chosen(SAMPLE).len(), SAMPLE);
        let many = chosen(10_000);
        assert_eq!(many.len(), SAMPLE);
        assert_eq!(many[MOST_COMMON - 1], MOST_COMMON as u64 - 1);
        assert!(many[SAMPLE - 1] > 9000);
    }

    #[test]
    fn needs_rows_with_text() {
        let (state, _dir) = setup("SELECT NULL::VARCHAR AS \"Payee\", 1 AS \"Amount\"");
        let asked = RefCell::default();
        let result = suggest(&state, "t", &[], &Task::default(), || Ok(Fake("", &asked)), |_| {});
        assert!(matches!(result, Err(AppError::Invalid(_))));
    }
}
