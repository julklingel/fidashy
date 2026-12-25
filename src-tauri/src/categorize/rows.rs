//! Categories of rows. Whatever the user chose for a row is never changed by anything else.

use duckdb::{Connection, OptionalExt};

use super::lists::{self, Label};
use super::model::*;
use super::pattern;
use crate::core::AppState;
use crate::core::categories::{self, Setup};
use crate::core::database::{self, TableColumn, literal, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::linked;

/// The user chose the category of this row.
const BY_USER: &str = "You";
/// The category follows from what the user chose for the same kind of row.
const BY_MEMORY: &str = "Memory";

/// More groups than this are no longer a quick check.
const MAX_SIMILAR: usize = 30;
/// Share of the words that two kinds of rows need to have in common. Rare words count more.
const MIN_SIMILARITY: f64 = 0.5;

/// The table being worked on, with its names ready for SQL.
struct Target {
    setup: Setup,
    table: String,
    category: String,
    subcategory: String,
    origin: String,
    identifying: Vec<TableColumn>,
}

impl Target {
    fn find(connection: &Connection, table: &str) -> AppResult<Self> {
        let setup = categories::find(connection, table)?
            .ok_or_else(|| AppError::Invalid(format!("“{table}” has no categories yet.")))?;
        Self::new(connection, setup)
    }

    fn new(connection: &Connection, setup: Setup) -> AppResult<Self> {
        let columns = database::table_columns(connection, &setup.table)?;
        let identifying = setup
            .identifying
            .iter()
            .map(|name| database::find_column(&columns, name).cloned())
            .collect::<AppResult<_>>()?;
        Ok(Self {
            table: format!("main.{}", quote(&setup.table)),
            category: quote(&setup.category),
            subcategory: quote(&setup.subcategory),
            origin: quote(&setup.origin),
            identifying,
            setup,
        })
    }

    /// SQL for the kind of a row.
    fn pattern(&self) -> AppResult<String> {
        if self.identifying.is_empty() {
            return Err(AppError::Invalid(format!(
                "Choose the columns that describe the rows of “{}” first.",
                self.setup.table
            )));
        }
        Ok(pattern::pattern(&self.identifying.iter().collect::<Vec<_>>()))
    }

    /// SQL that sets the category of rows. Without a label they have none afterwards.
    fn assignment(&self, label: Option<&Label>, origin: &str) -> String {
        let text = |value: Option<&String>| value.map_or("NULL".to_string(), |v| literal(v));
        format!(
            "{} = {}, {} = {}, {} = {}",
            self.category,
            text(label.map(|label| &label.category)),
            self.subcategory,
            text(label.and_then(|label| label.subcategory.as_ref())),
            self.origin,
            label.map_or("NULL".to_string(), |_| literal(origin)),
        )
    }

    fn open(&self, connection: &Connection) -> AppResult<u64> {
        let sql = format!("SELECT count(*) FROM {} WHERE {} IS NULL", self.table, self.category);
        Ok(connection.query_row(&sql, [], |row| row.get(0))?)
    }
}

/// The tables with categories behind a table, which are its sources if it is a linked table.
fn targets(connection: &Connection, table: &str) -> AppResult<Vec<Target>> {
    linked::row_sources(connection, table)?
        .into_iter()
        .filter_map(|source| categories::find(connection, &source.table).transpose())
        .map(|setup| Target::new(connection, setup?))
        .collect()
}

pub fn count_open(state: &AppState, table: &str) -> AppResult<u64> {
    let connection = state.db.reader()?;
    targets(&connection, table)?.iter().map(|target| target.open(&connection)).sum()
}

/// Gives rows without a category the one that is known for their kind.
pub fn categorize(state: &AppState, table: &str) -> AppResult<RunOutcome> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let mut outcome = RunOutcome { categorized: 0, open: 0 };
    for target in targets(&transaction, table)? {
        let list_id = literal(&target.setup.list_id);
        outcome.categorized += transaction.execute(
            &format!(
                "UPDATE {} SET {} = __fidashy_category, {} = __fidashy_subcategory, {} = {}
                 FROM (
                     SELECT m.pattern AS __fidashy_pattern,
                         coalesce(parent.name, entry.name) AS __fidashy_category,
                         CASE WHEN parent.name IS NOT NULL THEN entry.name END AS __fidashy_subcategory
                     FROM categories.memory m
                     JOIN categories.entries entry ON entry.id = m.entry_id
                     LEFT JOIN categories.entries parent ON parent.id = entry.parent_id
                     WHERE m.list_id = {list_id}
                 ) __fidashy_memory
                 WHERE {} IS NULL AND {} = __fidashy_pattern",
                target.table,
                target.category,
                target.subcategory,
                target.origin,
                literal(BY_MEMORY),
                target.category,
                target.pattern()?,
            ),
            [],
        )? as u64;
        outcome.open += target.open(&transaction)?;
    }
    transaction.commit()?;
    Ok(outcome)
}

/// Removes every category that the user did not choose for the row itself.
pub fn clear_automatic(state: &AppState, table: &str) -> AppResult<u64> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let mut cleared = 0;
    for target in targets(&transaction, table)? {
        cleared += transaction.execute(
            &format!(
                "UPDATE {} SET {} WHERE {} = {}",
                target.table,
                target.assignment(None, BY_MEMORY),
                target.origin,
                literal(BY_MEMORY)
            ),
            [],
        )? as u64;
    }
    transaction.commit()?;
    Ok(cleared)
}

/// Sets the category of one row, or removes it. Removing also forgets what is known for its kind.
/// Otherwise the row would get the same category again.
pub fn assign(state: &AppState, place: &RowPlace, entry_id: Option<&str>) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let target = Target::find(&transaction, &place.table)?;
    let label =
        entry_id.map(|id| lists::label(&transaction, &target.setup.list_id, id)).transpose()?;
    let changed = transaction.execute(
        &format!(
            "UPDATE {} SET {} WHERE rowid = {}",
            target.table,
            target.assignment(label.as_ref(), BY_USER),
            place.row
        ),
        [],
    )?;
    if changed != 1 {
        return Err(missing_row());
    }
    if label.is_none()
        && let Ok(sql) = target.pattern()
        && let Some(pattern) = pattern_of(&transaction, &target, &sql, place.row)?
    {
        transaction.execute(
            "DELETE FROM categories.memory WHERE list_id = ? AND pattern = ?",
            [&target.setup.list_id, &pattern],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

/// Finds rows of the same and of similar kinds that have another category than the given one.
pub fn find_similar(state: &AppState, place: &RowPlace, entry_id: &str) -> AppResult<SimilarRows> {
    let connection = state.db.reader()?;
    let target = Target::find(&connection, &place.table)?;
    let label = lists::label(&connection, &target.setup.list_id, entry_id)?;
    let pattern = target.pattern()?;
    let Some(own) = pattern_of(&connection, &target, &pattern, place.row)? else {
        return Ok(SimilarRows { pattern: None, groups: Vec::new() });
    };
    let Target { table, category, subcategory, origin, .. } = &target;
    let example = pattern::example(&target.identifying.iter().collect::<Vec<_>>());
    let affected = format!(
        "{origin} IS DISTINCT FROM {} AND ({category} IS DISTINCT FROM {} OR {subcategory} IS \
         DISTINCT FROM {})",
        literal(BY_USER),
        literal(&label.category),
        label.subcategory.as_ref().map_or("NULL".to_string(), |name| literal(name)),
    );
    // The weight of a word is higher the fewer kinds of rows have it. A word that all of them have,
    // such as “transfer”, says nothing.
    let sql = format!(
        "WITH kinds AS MATERIALIZED (
             FROM (
                 SELECT {pattern} AS pattern,
                     count(*) FILTER ({affected}) AS affected,
                     any_value(rowid) FILTER ({affected}) AS example,
                     string_agg(DISTINCT concat_ws(' › ', {category}, {subcategory}), ', ')
                         FILTER ({affected} AND {category} IS NOT NULL) AS current
                 FROM {table} GROUP BY 1
             ) WHERE pattern IS NOT NULL
         ), words AS MATERIALIZED (
             SELECT DISTINCT pattern, unnest(string_split(pattern, ' ')) AS word FROM kinds
         ), weights AS (
             SELECT word, ln((SELECT count(*) FROM kinds) / count(*)) AS weight
             FROM words GROUP BY word
         ), own AS (
             SELECT word FROM words WHERE pattern = ?1
         ), likeness AS (
             SELECT pattern,
                 2 * sum(weight) FILTER (word IN (FROM own))
                     / nullif(sum(weight) + (SELECT sum(weight) FROM own JOIN weights USING (word)), 0)
                     AS likeness
             FROM words JOIN weights USING (word)
             WHERE pattern IN (SELECT pattern FROM words WHERE word IN (FROM own))
             GROUP BY pattern
         )
         SELECT pattern, (SELECT {example} FROM {table} WHERE rowid = kinds.example),
             affected, current
         FROM kinds LEFT JOIN likeness USING (pattern)
         WHERE affected > 0 AND (pattern = ?1 OR likeness >= {MIN_SIMILARITY})
         ORDER BY pattern = ?1 DESC, likeness DESC, affected DESC, pattern
         LIMIT {MAX_SIMILAR}"
    );
    let groups = connection
        .prepare(&sql)?
        .query_map([&own], |row| {
            Ok(SimilarGroup {
                pattern: row.get(0)?,
                example: row.get(1)?,
                rows: row.get(2)?,
                current: row.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(SimilarRows { pattern: Some(own), groups })
}

/// Gives all rows of some kinds a category and remembers it for rows to come. Rows for which the
/// user chose one keep it.
pub fn assign_similar(
    state: &AppState,
    table: &str,
    entry_id: &str,
    patterns: &[String],
) -> AppResult<u64> {
    if patterns.is_empty() {
        return Ok(0);
    }
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let target = Target::find(&transaction, table)?;
    let label = lists::label(&transaction, &target.setup.list_id, entry_id)?;
    store_patterns(&transaction, &target.setup.list_id, entry_id, patterns)?;
    let known = patterns.iter().map(|pattern| literal(pattern)).collect::<Vec<_>>().join(", ");
    let columns: Vec<_> = target.identifying.iter().collect();
    let candidates: Vec<_> = patterns.iter().map(|p| pattern::may_have(&columns, p)).collect();
    let changed = transaction.execute(
        &format!(
            "UPDATE {} SET {} WHERE {} IS DISTINCT FROM {}
                 AND CASE WHEN {} THEN {} IN ({known}) ELSE false END",
            target.table,
            target.assignment(Some(&label), BY_MEMORY),
            target.origin,
            literal(BY_USER),
            candidates.join(" OR "),
            target.pattern()?,
        ),
        [],
    )?;
    transaction.commit()?;
    Ok(changed as u64)
}

/// Remembers a category for rows to come, without changing any that exist.
pub fn remember(state: &AppState, table: &str, entry_id: &str, pattern: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let target = Target::find(&transaction, table)?;
    lists::label(&transaction, &target.setup.list_id, entry_id)?;
    store_patterns(&transaction, &target.setup.list_id, entry_id, &[pattern.to_string()])?;
    transaction.commit()?;
    Ok(())
}

fn store_patterns(
    connection: &Connection,
    list_id: &str,
    entry_id: &str,
    patterns: &[String],
) -> AppResult<()> {
    let mut statement = connection.prepare(
        "INSERT INTO categories.memory VALUES (?, ?, ?)
         ON CONFLICT (list_id, pattern) DO UPDATE SET entry_id = excluded.entry_id",
    )?;
    for pattern in patterns {
        statement.execute([list_id, pattern, entry_id])?;
    }
    Ok(())
}

fn pattern_of(
    connection: &Connection,
    target: &Target,
    pattern: &str,
    row: u64,
) -> AppResult<Option<String>> {
    let sql = format!("SELECT {pattern} FROM {} WHERE rowid = {row}", target.table);
    connection.query_row(&sql, [], |row| row.get(0)).optional()?.ok_or_else(missing_row)
}

fn missing_row() -> AppError {
    AppError::NotFound("This row does not exist any more.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;
    use tempfile::TempDir;

    fn category(id: &str, name: &str, subcategories: Vec<Category>) -> Category {
        Category { id: id.into(), name: name.into(), subcategories }
    }

    fn list(categories: Vec<Category>) -> CategoryList {
        CategoryList { id: "costs".into(), name: "Costs".into(), categories }
    }

    fn costs() -> CategoryList {
        let house = category("house", "House insurance", vec![]);
        let car = category("car", "Car insurance", vec![]);
        list(vec![
            category("rent", "Rent", vec![]),
            category("insurance", "Insurance", vec![house, car]),
        ])
    }

    fn save(state: &AppState, table: &str, list: CategoryList) -> AppResult<()> {
        // The column has the name of an internal one, which must not matter.
        let identifying = vec!["pattern".into()];
        lists::save(state, &Categorization { table: table.into(), list, identifying })
    }

    /// Rows are numbered from 0.
    fn setup(texts: &[&str]) -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let values = texts.iter().map(|t| format!("({})", literal(t))).collect::<Vec<_>>();
        execute(
            &state,
            &format!("CREATE TABLE t AS SELECT * FROM (VALUES {}) v(pattern)", values.join(", ")),
        );
        save(&state, "t", costs()).unwrap();
        (state, dir)
    }

    fn execute(state: &AppState, sql: &str) {
        state.db.writer().execute_batch(sql).unwrap();
    }

    fn at(row: u64) -> RowPlace {
        RowPlace { table: "t".into(), row }
    }

    fn found(state: &AppState) -> Vec<String> {
        testing::rows(
            state,
            "SELECT concat_ws('/', \"Category\", \"Subcategory\", \"Categorized by\") FROM t
             ORDER BY rowid",
        )
        .into_iter()
        .map(|row| row[0].clone().unwrap())
        .collect()
    }

    /// Text, number of rows, and current categories.
    fn similar(state: &AppState, row: u64, entry: &str) -> Vec<(String, u64, Option<String>)> {
        find_similar(state, &at(row), entry)
            .unwrap()
            .groups
            .into_iter()
            .map(|group| (group.pattern, group.rows, group.current))
            .collect()
    }

    const PAYMENTS: [&str; 8] = [
        "Miete Januar 2024",
        "Miete Februar 2024",
        "Allianz Hausrat VS 4711001",
        "Allianz Hausrat VS 4711002",
        "Allianz Hausrat Nachtrag",
        "Stadtwerke Strom",
        "Telekom",
        "2024",
    ];

    #[test]
    fn a_choice_spreads_to_similar_rows_and_to_new_ones() {
        let (state, _dir) = setup(&PAYMENTS);
        assert_eq!(categorize(&state, "t").unwrap(), RunOutcome { categorized: 0, open: 8 });

        assign(&state, &at(2), Some("house")).unwrap();
        // The row itself and the order of the rows stay as they are.
        assert_eq!(found(&state)[2], "Insurance/House insurance/You");
        let groups = similar(&state, 2, "house");
        assert_eq!(
            groups,
            [("allianz hausrat vs".into(), 1, None), ("allianz hausrat nachtrag".into(), 1, None)]
        );
        let own = vec![groups[0].0.clone()];
        assert_eq!(assign_similar(&state, "t", "house", &own).unwrap(), 1);
        assert_eq!(found(&state)[3], "Insurance/House insurance/Memory");
        assert_eq!(found(&state)[4], "");

        execute(&state, "INSERT INTO t(pattern) VALUES ('ALLIANZ Hausrat, VS 4711003')");
        assert_eq!(categorize(&state, "t").unwrap(), RunOutcome { categorized: 1, open: 6 });
        assert_eq!(found(&state)[8], "Insurance/House insurance/Memory");
        assert_eq!(count_open(&state, "t").unwrap(), 6);

        assert_eq!(clear_automatic(&state, "t").unwrap(), 2);
        assert_eq!(count_open(&state, "t").unwrap(), 8);
        assert_eq!(categorize(&state, "t").unwrap().categorized, 2);
    }

    #[test]
    fn choices_of_the_user_are_never_changed() {
        let (state, _dir) = setup(&["Allianz 1001", "Allianz 1002", "Allianz 1003"]);
        assign(&state, &at(0), Some("house")).unwrap();
        assign(&state, &at(1), Some("car")).unwrap();
        assert_eq!(similar(&state, 1, "car"), [("allianz".into(), 1, None)]);
        assign_similar(&state, "t", "car", &["allianz".into()]).unwrap();
        clear_automatic(&state, "t").unwrap();
        categorize(&state, "t").unwrap();
        let car = "Insurance/Car insurance";
        assert_eq!(
            found(&state),
            ["Insurance/House insurance/You", &format!("{car}/You"), &format!("{car}/Memory")]
        );
        // A correction finds what an earlier one has filled in.
        assign(&state, &at(1), Some("rent")).unwrap();
        assert_eq!(
            similar(&state, 1, "rent"),
            [("allianz".into(), 1, Some("Insurance › Car insurance".into()))]
        );
    }

    #[test]
    fn removing_a_category_forgets_it() {
        let (state, _dir) = setup(&["Telekom 1001", "2024"]);
        assign(&state, &at(0), Some("rent")).unwrap();
        remember(&state, "t", "rent", "telekom").unwrap();
        assign(&state, &at(0), None).unwrap();
        assert_eq!(categorize(&state, "t").unwrap(), RunOutcome { categorized: 0, open: 2 });

        // Nothing says what the second row is about, so nothing is like it.
        assign(&state, &at(1), Some("rent")).unwrap();
        let none = SimilarRows { pattern: None, groups: vec![] };
        assert_eq!(find_similar(&state, &at(1), "rent").unwrap(), none);
        assert!(matches!(assign(&state, &at(9), Some("rent")), Err(AppError::NotFound(_))));
        assert!(matches!(assign(&state, &at(0), Some("nope")), Err(AppError::NotFound(_))));
    }

    #[test]
    fn rows_and_filters_follow_the_list() {
        let (state, _dir) = setup(&["a", "b", "c", "d"]);
        for (row, entry) in [(0, "rent"), (1, "house"), (2, "car"), (3, "insurance")] {
            assign(&state, &at(row), Some(entry)).unwrap();
            remember(&state, "t", entry, PAYMENTS[row as usize]).unwrap();
        }
        let link = |column: &str| ColumnLink { table: "t".into(), column: column.into() };
        let columns = [("text", "pattern"), ("kind", "Category")]
            .map(|(name, source)| LinkedColumn {
                name: name.into(),
                kind: None,
                links: vec![link(source)],
            })
            .to_vec();
        let linked = LinkedTable { sources: vec!["t".into()], columns };
        crate::link::create(&state, "linked", &linked).unwrap();
        let filter = |column: &str, values: &str| {
            format!(r#"[{{"column":"{column}","operator":"equals","values":[{values}]}}]"#)
        };
        for (table, column) in [("t", "Category"), ("linked", "kind"), ("t", "pattern")] {
            let filters = literal(&filter(column, r#""Rent","Insurance""#));
            execute(
                &state,
                &format!("INSERT INTO dashboards.table_filters VALUES ('d', '{table}', {filters})"),
            );
        }

        // Two categories swap their names, one subcategory is renamed, and one is deleted.
        let changed = list(vec![
            category("rent", "Insurance", vec![]),
            category("insurance", " Rent ", vec![category("house", "Home", vec![])]),
        ]);
        save(&state, "t", changed.clone()).unwrap();
        assert_eq!(found(&state), ["Insurance/You", "Rent/Home/You", "Rent/You", "Rent/You"]);
        let filters: Vec<_> =
            testing::rows(&state, "SELECT filters FROM dashboards.table_filters ORDER BY rowid")
                .into_iter()
                .map(|row| row[0].clone().unwrap())
                .collect();
        assert_eq!(
            filters,
            [
                filter("Category", r#""Insurance","Rent""#),
                filter("kind", r#""Insurance","Rent""#),
                filter("pattern", r#""Rent","Insurance""#),
            ]
        );
        let memory = "SELECT entry_id FROM categories.memory ORDER BY pattern";
        let remembered = |state: &AppState| -> Vec<_> {
            testing::rows(state, memory).into_iter().map(|row| row[0].clone().unwrap()).collect()
        };
        assert_eq!(remembered(&state), ["insurance", "insurance", "house", "rent"]);

        save(&state, "t", list(vec![changed.categories[0].clone()])).unwrap();
        assert_eq!(found(&state), ["Insurance/You", "", "", ""]);
        assert_eq!(remembered(&state), ["rent"]);
    }

    #[test]
    fn the_setup_follows_the_table() {
        let (state, _dir) = setup(&["a"]);
        assert!(save(&state, "t", list(vec![])).is_err());
        let twice = vec![category("a", "Rent", vec![]), category("b", "rent ", vec![])];
        assert!(save(&state, "t", list(twice)).is_err());
        let other = CategoryList { id: "other".into(), ..costs() };
        assert!(save(&state, "t", other).is_err());

        crate::catalog::rename_table(&state, "t", "u").unwrap();
        let setup = lists::list(&state).unwrap().tables.remove(0);
        assert_eq!((setup.table.as_str(), setup.identifying.len()), ("u", 1));
        crate::structure::drop_column(&state, "u", "pattern").unwrap();
        // Without a column that describes the rows, they can still be categorized one by one.
        let place = RowPlace { table: "u".into(), row: 0 };
        assign(&state, &place, Some("rent")).unwrap();
        assert!(matches!(categorize(&state, "u"), Err(AppError::Invalid(_))));
        assert!(assign(&state, &place, None).is_ok());

        crate::structure::drop_column(&state, "u", "Category").unwrap();
        let all = lists::list(&state).unwrap();
        assert!(all.tables.is_empty());
        // The list can be used for another table.
        assert_eq!(all.lists, [costs()]);
        execute(&state, "CREATE TABLE v AS SELECT 'x' AS pattern, 'mine' AS category");
        save(&state, "v", costs()).unwrap();
        assert_eq!(lists::list(&state).unwrap().tables[0].category, "Category_2");
    }

    #[test]
    fn a_linked_table_uses_the_categories_of_its_sources() {
        let (state, _dir) = setup(&["Telekom"]);
        execute(&state, "CREATE TABLE u AS SELECT 'Telekom' AS pattern FROM range(3)");
        let link = |table: &str| ColumnLink { table: table.into(), column: "pattern".into() };
        let column =
            LinkedColumn { name: "text".into(), kind: None, links: vec![link("t"), link("u")] };
        let linked = LinkedTable { sources: vec!["t".into(), "u".into()], columns: vec![column] };
        crate::link::create(&state, "both", &linked).unwrap();
        assert_eq!(count_open(&state, "both").unwrap(), 1);
        save(&state, "u", costs()).unwrap();
        remember(&state, "u", "rent", "telekom").unwrap();
        assert_eq!(categorize(&state, "both").unwrap(), RunOutcome { categorized: 4, open: 0 });
        assert!(save(&state, "both", costs()).is_err());
    }

    /// Run it with `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "takes a while and measures more than it checks"]
    fn millions_of_rows() {
        let (state, _dir) = testing::state();
        execute(
            &state,
            "CREATE TABLE t AS SELECT 'SEPA Lastschrift Vendor'
                 || translate((hash(range) % 40000)::VARCHAR, '0123456789', 'abcdefghij')
                 || ' RE-' || (hash(range * 7) % 900000 + 100000) || ' 2024/' || (range % 12 + 1)
                 AS pattern
             FROM range(5000000)",
        );
        let time = |name: &str, work: &dyn Fn()| {
            let start = std::time::Instant::now();
            work();
            println!("{name}: {:.1?}", start.elapsed());
        };
        time("set up", &|| save(&state, "t", costs()).unwrap());
        time("assign", &|| assign(&state, &at(4_000_000), Some("rent")).unwrap());
        time("find similar", &|| drop(find_similar(&state, &at(4_000_000), "rent").unwrap()));
        let own = find_similar(&state, &at(4_000_000), "rent").unwrap().groups.remove(0).pattern;
        time("assign similar", &|| {
            assert!(assign_similar(&state, "t", "rent", std::slice::from_ref(&own)).unwrap() > 50);
        });
        execute(
            &state,
            "INSERT INTO categories.memory SELECT DISTINCT 'costs',
                 'sepa lastschrift vendor'
                     || translate(range::VARCHAR, '0123456789', 'abcdefghij') || ' re', 'house'
             FROM range(40000) ON CONFLICT DO NOTHING",
        );
        time("categorize", &|| assert_eq!(categorize(&state, "t").unwrap().open, 0));
        let mut renamed = costs();
        renamed.categories[1].name = "Policies".into();
        time("rename", &|| save(&state, "t", renamed.clone()).unwrap());
        let moved =
            "SELECT count(*)::VARCHAR FROM t WHERE rowid = 4000000 AND \"Category\" = 'Rent'";
        assert_eq!(testing::rows(&state, moved), [[Some("1".into())]]);
    }
}
