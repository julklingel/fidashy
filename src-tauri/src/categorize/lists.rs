//! Lists of categories, and the tables that use them.

use std::collections::{HashMap, HashSet};

use duckdb::{Connection, params};

use super::model::*;
use crate::core::AppState;
use crate::core::categories::{self, Setup};
use crate::core::columns::{ColumnType, UniqueNames};
use crate::core::database::{self, literal, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::{charts, linked};

const MAX_NAME_LENGTH: usize = 80;
const MAX_DESCRIPTION_LENGTH: usize = 300;

/// The names of a category, or of a subcategory together with its category.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Label {
    pub category: String,
    pub subcategory: Option<String>,
}

pub fn list(state: &AppState) -> AppResult<Categories> {
    let connection = state.db.reader()?;
    let ids = connection
        .prepare("SELECT id FROM categories.lists ORDER BY lower(name), id")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let lists = ids.iter().map(|id| load(&connection, id)).collect::<AppResult<Vec<_>>>()?;
    Ok(Categories {
        lists: lists.into_iter().flatten().collect(),
        tables: categories::all(&connection)?,
    })
}

/// Stores a list. Rows follow renamed categories, and rows of deleted ones have no category any
/// more.
pub fn save(state: &AppState, list: &CategoryList) -> AppResult<()> {
    let list = tidy(list)?;
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let same_name = transaction
        .query_row(
            "SELECT count(*) FROM categories.lists WHERE lower(name) = lower(?) AND id <> ?",
            [&list.name, &list.id],
            |row| row.get::<_, u64>(0),
        )
        .map(|count| count > 0)?;
    if same_name {
        return Err(AppError::Invalid(format!(
            "There is already a category table named “{}”.",
            list.name
        )));
    }
    let before = load(&transaction, &list.id)?;
    store(&transaction, &list)?;
    if let Some(before) = before {
        rename(&transaction, &before, &list)?;
        for setup in categories::all(&transaction)?.into_iter().filter(|s| s.list_id == list.id) {
            super::rows::Target::new(&transaction, setup)?.recalculate(&transaction)?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// Uses a list for a table, which gets columns for the result the first time.
pub fn assign_to_table(state: &AppState, categorization: &Categorization) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    if load(&transaction, &categorization.list_id)?.is_none() {
        return Err(AppError::NotFound("This category table does not exist any more.".into()));
    }
    let setup = prepare_table(&transaction, categorization)?;
    if setup.list_id != categorization.list_id {
        return Err(AppError::invalid("This table already uses another category table."));
    }
    categories::save(&transaction, &setup)?;
    transaction.commit()?;
    Ok(())
}

/// Deletes a list and what was learned with it. Rows keep the categories they have, in columns that
/// are ordinary ones from now on.
pub fn delete(state: &AppState, id: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    for setup in categories::all(&transaction)?.iter().filter(|setup| setup.list_id == id) {
        categories::delete(&transaction, &setup.table)?;
    }
    for (name, column) in [("lists", "id"), ("entries", "list_id"), ("memory", "list_id")] {
        transaction.execute(&format!("DELETE FROM categories.{name} WHERE {column} = ?"), [id])?;
    }
    transaction.commit()?;
    Ok(())
}

/// The names behind the id of a category or subcategory.
pub fn label(connection: &Connection, list_id: &str, entry_id: &str) -> AppResult<Label> {
    load(connection, list_id)?
        .and_then(|list| labels(&list).remove(entry_id))
        .ok_or_else(|| AppError::NotFound("This category does not exist any more.".into()))
}

/// Labels of all categories and subcategories by their id.
pub fn labels(list: &CategoryList) -> HashMap<String, Label> {
    let mut labels = HashMap::new();
    for category in &list.categories {
        let label = Label { category: category.name.clone(), subcategory: None };
        for sub in &category.subcategories {
            let label = Label { subcategory: Some(sub.name.clone()), ..label.clone() };
            labels.insert(sub.id.clone(), label);
        }
        labels.insert(category.id.clone(), label);
    }
    labels
}

pub fn load(connection: &Connection, id: &str) -> AppResult<Option<CategoryList>> {
    let names = connection
        .prepare("SELECT name FROM categories.lists WHERE id = ?")?
        .query_map([id], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let Some(name) = names.into_iter().next() else { return Ok(None) };
    let entries = connection
        .prepare(
            "SELECT parent_id, id, name, coalesce(description, '') FROM categories.entries
             WHERE list_id = ? ORDER BY position",
        )?
        .query_map([id], |row| {
            let category = Category {
                id: row.get(1)?,
                name: row.get(2)?,
                description: row.get(3)?,
                subcategories: Vec::new(),
            };
            Ok((row.get(0)?, category))
        })?
        .collect::<Result<Vec<(Option<String>, Category)>, _>>()?;
    let mut categories: Vec<Category> = Vec::new();
    // A category comes before its subcategories, see `store`.
    for (parent, entry) in entries {
        match parent {
            None => categories.push(entry),
            Some(parent) => {
                if let Some(category) = categories.iter_mut().find(|c| c.id == parent) {
                    category.subcategories.push(entry);
                }
            }
        }
    }
    Ok(Some(CategoryList { id: id.to_string(), name, categories }))
}

fn store(connection: &Connection, list: &CategoryList) -> AppResult<()> {
    connection.execute("DELETE FROM categories.lists WHERE id = ?", [&list.id])?;
    connection.execute("DELETE FROM categories.entries WHERE list_id = ?", [&list.id])?;
    connection.execute("INSERT INTO categories.lists VALUES (?, ?)", [&list.id, &list.name])?;
    let mut statement =
        connection.prepare("INSERT INTO categories.entries VALUES (?, ?, ?, ?, ?, ?)")?;
    let mut position = 0;
    for category in &list.categories {
        let none: Option<&str> = None;
        statement.execute(params![
            category.id,
            list.id,
            none,
            position,
            category.name,
            category.description
        ])?;
        position += 1;
        for sub in &category.subcategories {
            statement.execute(params![
                sub.id,
                list.id,
                category.id,
                position,
                sub.name,
                sub.description
            ])?;
            position += 1;
        }
    }
    Ok(())
}

/// Removes spaces around names and checks them.
fn tidy(list: &CategoryList) -> AppResult<CategoryList> {
    let categories = tidy_names(&list.categories)?;
    Ok(CategoryList {
        id: list.id.clone(),
        name: database::valid_name(&list.name)?.to_string(),
        categories,
    })
}

fn tidy_names(categories: &[Category]) -> AppResult<Vec<Category>> {
    let mut names = HashSet::new();
    categories
        .iter()
        .map(|category| {
            let name = category.name.trim();
            if name.is_empty() {
                return Err(AppError::invalid("Every category needs a name."));
            }
            if name.chars().count() > MAX_NAME_LENGTH {
                return Err(AppError::Invalid(format!(
                    "The name of a category can have at most {MAX_NAME_LENGTH} characters."
                )));
            }
            // It is part of every question to the AI model.
            let description = category.description.trim();
            if description.chars().count() > MAX_DESCRIPTION_LENGTH {
                return Err(AppError::Invalid(format!(
                    "The description of “{name}” can have at most {MAX_DESCRIPTION_LENGTH} characters."
                )));
            }
            if !names.insert(name.to_lowercase()) {
                return Err(AppError::Invalid(format!("There are two categories named “{name}”.")));
            }
            Ok(Category {
                id: category.id.clone(),
                name: name.to_string(),
                description: description.to_string(),
                subcategories: tidy_names(&category.subcategories)?,
            })
        })
        .collect()
}

/// Checks the identifying columns, and adds the columns for the result if they are missing.
fn prepare_table(connection: &Connection, wanted: &Categorization) -> AppResult<Setup> {
    let table = &wanted.table;
    if !database::is_stored(connection, table)? {
        return Err(AppError::Invalid(format!(
            "“{table}” shows rows of other tables. Add the categories there."
        )));
    }
    let columns = database::table_columns(connection, table)?;
    let known = categories::find(connection, table)?;
    if wanted.identifying.is_empty() {
        return Err(AppError::invalid("Choose at least one column that describes the rows."));
    }
    for name in &wanted.identifying {
        let column = database::find_column(&columns, name)?;
        let is_result = known.as_ref().is_some_and(|setup| setup.is_result(name));
        if is_result || !matches!(column.kind, ColumnType::Text | ColumnType::Integer) {
            return Err(AppError::Invalid(format!("“{name}” cannot describe the rows.")));
        }
    }
    for name in &wanted.context {
        database::find_column(&columns, name)?;
        if known.as_ref().is_some_and(|setup| setup.is_result(name)) {
            return Err(AppError::Invalid(format!("“{name}” cannot describe the rows.")));
        }
    }
    if let Some(known) = known {
        return Ok(Setup {
            identifying: wanted.identifying.clone(),
            context: wanted.context.clone(),
            ..known
        });
    }

    let mut names = UniqueNames::default();
    for column in &columns {
        names.claim(&column.name);
    }
    let setup = Setup {
        table: table.clone(),
        list_id: wanted.list_id.clone(),
        identifying: wanted.identifying.clone(),
        context: wanted.context.clone(),
        preview: Vec::new(),
        category: names.claim(categories::CATEGORY),
        subcategory: names.claim(categories::SUBCATEGORY),
        origin: names.claim(categories::ORIGIN),
    };
    for name in [&setup.category, &setup.subcategory, &setup.origin] {
        connection.execute_batch(&format!(
            "ALTER TABLE main.{} ADD COLUMN {} VARCHAR",
            quote(table),
            quote(name)
        ))?;
    }
    linked::sync(connection, table)?;
    Ok(setup)
}

/// Brings rows, filters and the memory in line with a list that has changed.
fn rename(connection: &Connection, before: &CategoryList, after: &CategoryList) -> AppResult<()> {
    let new = labels(after);
    // A row loses its category together with the category, but only its subcategory with that one.
    let mut changes: Vec<(Label, Option<&Label>)> = Vec::new();
    for category in &before.categories {
        let own = Label { category: category.name.clone(), subcategory: None };
        let parent = new.get(&category.id);
        for sub in &category.subcategories {
            let old = Label { subcategory: Some(sub.name.clone()), ..own.clone() };
            changes.push((old, parent.and_then(|parent| new.get(&sub.id).or(Some(parent)))));
        }
        changes.push((own, parent));
    }
    changes.retain(|(old, new)| Some(old) != *new);

    for category in &before.categories {
        for sub in category.subcategories.iter().filter(|sub| !new.contains_key(&sub.id)) {
            connection.execute(
                "UPDATE categories.memory SET entry_id = ? WHERE list_id = ? AND entry_id = ?",
                [&category.id, &before.id, &sub.id],
            )?;
        }
    }
    connection.execute(
        "DELETE FROM categories.memory WHERE list_id = ?1
         AND entry_id NOT IN (SELECT id FROM categories.entries WHERE list_id = ?1)",
        [&before.id],
    )?;
    // The AI found nothing in the old list that fits these rows, but may do so in the new one.
    let setups: Vec<_> = categories::all(connection)?
        .into_iter()
        .filter(|setup| setup.list_id == before.id)
        .collect();
    if before.categories != after.categories {
        for setup in &setups {
            super::rows::Target::new(connection, setup.clone())?.forget_unsorted(connection)?;
        }
    }
    if changes.is_empty() {
        return Ok(());
    }

    let text = |value: Option<&String>| {
        value.map_or("CAST(NULL AS VARCHAR)".to_string(), |value| literal(value))
    };
    let values = changes
        .iter()
        .map(|(old, new)| {
            format!(
                "({}, {}, {}, {})",
                literal(&old.category),
                text(old.subcategory.as_ref()),
                text(new.map(|label| &label.category)),
                text(new.and_then(|label| label.subcategory.as_ref())),
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let categories = renamed(before.categories.iter(), &after.categories);
    let subcategories = renamed(
        before.categories.iter().flat_map(|category| &category.subcategories),
        &after.categories.iter().flat_map(|c| c.subcategories.clone()).collect::<Vec<_>>(),
    );
    for setup in &setups {
        let (category, subcategory, origin) =
            (quote(&setup.category), quote(&setup.subcategory), quote(&setup.origin));
        connection.execute_batch(&format!(
            "UPDATE main.{table} SET {category} = __fidashy_new_category, {subcategory} = __fidashy_new_subcategory,
                 {origin} = CASE WHEN __fidashy_new_category IS NOT NULL THEN {origin} END
             FROM (VALUES {values})
                 __fidashy_names(__fidashy_old_category, __fidashy_old_subcategory, __fidashy_new_category, __fidashy_new_subcategory)
             WHERE {table}.{category} = __fidashy_old_category
               AND {table}.{subcategory} IS NOT DISTINCT FROM __fidashy_old_subcategory",
            table = quote(&setup.table),
        ))?;
        for (column, names) in
            [(&setup.category, &categories), (&setup.subcategory, &subcategories)]
        {
            charts::values_renamed(connection, &setup.table, column, names)?;
            for (table, column) in linked::columns_showing(connection, &setup.table, column)? {
                charts::values_renamed(connection, &table, &column, names)?;
            }
        }
    }
    Ok(())
}

/// Old and new names. A name that several entries had, such as “Other”, only counts if none of them
/// keeps it or gets a different one, because a filter means all of them.
fn renamed<'a>(
    before: impl Iterator<Item = &'a Category>,
    after: &[Category],
) -> HashMap<String, String> {
    let mut names: HashMap<String, HashSet<String>> = HashMap::new();
    for old in before {
        if let Some(new) = after.iter().find(|new| new.id == old.id) {
            names.entry(old.name.clone()).or_default().insert(new.name.clone());
        }
    }
    names
        .into_iter()
        .filter(|(_, new)| new.len() == 1)
        .flat_map(|(old, new)| new.into_iter().map(move |new| (old.clone(), new)))
        .filter(|(old, new)| old != new)
        .collect()
}
