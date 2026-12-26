use duckdb::Connection;

use super::model::{CalculatedColumn, FormulaCheck};
use crate::core::AppState;
use crate::core::database::{self, TableColumn, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::{calculated, categories, charts, formula, layout, linked};

const PREVIEW_ROWS: usize = 50;
const MAX_NAME_LENGTH: usize = 120;

pub fn check(state: &AppState, column: &CalculatedColumn) -> AppResult<FormulaCheck> {
    let connection = state.db.reader()?;
    let columns = stored_columns(&connection, &column.table)?;
    let formula::Compiled { sql, kind } =
        formula::compile(&column.formula, &column.table, &columns)?;
    if let Some(name) = &column.column {
        calculated::ensure_no_circle(&connection, &column.table, name, &column.formula)?;
    }

    let mut used: Vec<String> = Vec::new();
    for reference in formula::references(&column.formula)? {
        let name = exact_name(&columns, &reference);
        if !used.contains(&name) {
            used.push(name);
        }
    }
    let values = used
        .iter()
        .map(|name| quote(name))
        .chain([sql])
        .map(|value| format!("CAST({value} AS VARCHAR)"))
        .collect::<Vec<_>>()
        .join(", ");
    let rows = connection
        .prepare(&format!(
            "SELECT {values} FROM main.{} ORDER BY rowid LIMIT {PREVIEW_ROWS}",
            quote(&column.table)
        ))?
        .query_map([], |row| (0..=used.len()).map(|index| row.get(index)).collect())?
        .collect::<Result<_, _>>()?;
    Ok(FormulaCheck { kind, columns: used, rows })
}

pub fn save(state: &AppState, column: &CalculatedColumn) -> AppResult<String> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let table = column.table.as_str();
    let columns = stored_columns(&transaction, table)?;
    let name = free_name(&columns, &column.name, column.column.as_deref())?;
    let formula::Compiled { kind, .. } = formula::compile(&column.formula, table, &columns)?;
    let formula = formula::rename_columns(&column.formula, |name| exact_name(&columns, name))?;

    match &column.column {
        None => transaction.execute_batch(&format!(
            "ALTER TABLE main.{} ADD COLUMN {} {}",
            quote(table),
            quote(name),
            kind.to_sql()
        ))?,
        Some(old) => {
            if !calculated::formulas(&transaction, table)?.contains_key(old) {
                return Err(AppError::Invalid(format!("“{old}” is not a calculated column.")));
            }
            calculated::ensure_no_circle(&transaction, table, old, &formula)?;
            if old != name {
                rename(&transaction, table, old, name)?;
            }
        }
    }
    calculated::save(&transaction, table, name, &formula)?;
    calculated::refresh(&transaction, table, &[name])?;
    linked::sync(&transaction, table)?;
    transaction.commit()?;
    Ok(name.to_string())
}

fn rename(connection: &Connection, table: &str, from: &str, to: &str) -> AppResult<()> {
    connection.execute_batch(&format!(
        "ALTER TABLE main.{} RENAME COLUMN {} TO {}",
        quote(table),
        quote(from),
        quote(to)
    ))?;
    calculated::column_renamed(connection, table, from, to)?;
    categories::column_renamed(connection, table, from, to)?;
    charts::column_renamed(connection, table, from, to)?;
    layout::column_renamed(connection, table, from, to)?;
    linked::column_renamed(connection, table, from, to)
}

fn stored_columns(connection: &Connection, table: &str) -> AppResult<Vec<TableColumn>> {
    let columns = database::table_columns(connection, table)?;
    if !database::is_stored(connection, table)? {
        return Err(AppError::Invalid(format!(
            "“{table}” shows rows of other tables. Add the calculated column there."
        )));
    }
    Ok(columns)
}

/// Checks a name that the user typed. `own` is the present name of the column.
fn free_name<'a>(
    columns: &[TableColumn],
    wanted: &'a str,
    own: Option<&str>,
) -> AppResult<&'a str> {
    let name = wanted.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Enter a name for the column."));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AppError::Invalid(format!(
            "The name can have at most {MAX_NAME_LENGTH} characters."
        )));
    }
    let is_taken = columns
        .iter()
        .filter(|column| Some(column.name.as_str()) != own)
        .any(|column| column.name.to_lowercase() == name.to_lowercase());
    if is_taken {
        return Err(AppError::Invalid(format!("There is already a column named “{name}”.")));
    }
    Ok(name)
}

/// The column as the table writes it. Formulas ignore case.
fn exact_name(columns: &[TableColumn], reference: &str) -> String {
    formula::find_column(columns, reference)
        .map_or_else(|| reference.to_string(), |column| column.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze_file;
    use crate::catalog::{NewTable, create_table, drop_table, list_tables, rename_table};
    use crate::core::categories::Setup;
    use crate::core::columns::ColumnType;
    use crate::core::layout::{ColumnPlace, Place};
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;
    use crate::enrich::{AppendPlan, EnrichPlan, SharedValues, append, enrich};
    use crate::structure::{TypeChange, change_type, drop_column};
    use tempfile::TempDir;

    const SIGNED: &str = r#"IF([direction] = "OUT", [amount] * -1, [amount])"#;

    fn stage(state: &AppState, dir: &TempDir, content: &str) -> String {
        let path = testing::write(dir, "file.csv", content);
        analyze_file(state, &path, None).unwrap().dataset.id
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        let id = stage(&state, &dir, "id,direction,amount\n1,IN,10\n2,OUT,4\n3,out,1\n");
        create_table(&state, &NewTable::all(&id, "bank")).unwrap();
        (state, dir)
    }

    fn column(name: &str, formula: &str) -> CalculatedColumn {
        CalculatedColumn {
            table: "bank".into(),
            column: None,
            name: name.into(),
            formula: formula.into(),
        }
    }

    fn change(old: &str, name: &str, formula: &str) -> CalculatedColumn {
        CalculatedColumn { column: Some(old.into()), ..column(name, formula) }
    }

    fn values(state: &AppState, table: &str, column: &str) -> Vec<String> {
        let sql =
            format!("SELECT CAST({} AS VARCHAR) FROM {} ORDER BY id", quote(column), quote(table));
        testing::rows(state, &sql)
            .into_iter()
            .map(|mut row| row.remove(0).unwrap_or("∅".into()))
            .collect()
    }

    fn append_rows(
        state: &AppState,
        dir: &TempDir,
        content: &str,
        only_new: bool,
    ) -> AppResult<u64> {
        let dataset_id = stage(state, dir, content);
        let plan = AppendPlan { dataset_id, table: "bank".into(), only_new, compare: None };
        Ok(append(state, &plan)?.rows_added)
    }

    fn message<T: std::fmt::Debug>(result: AppResult<T>) -> String {
        result.unwrap_err().to_string()
    }

    fn link(name: &str, links: &[(&str, &str)]) -> LinkedColumn {
        let links = links
            .iter()
            .map(|(table, column)| ColumnLink { table: (*table).into(), column: (*column).into() })
            .collect();
        LinkedColumn { name: name.into(), kind: None, links }
    }

    #[test]
    fn lines_up_two_tables_before_linking_them() {
        let (state, dir) = setup();
        let id = stage(&state, &dir, "id,value\n8,-2.5\n9,7\n");
        create_table(&state, &NewTable::all(&id, "card")).unwrap();
        save(&state, &column("signed", SIGNED)).unwrap();
        let definition = LinkedTable {
            sources: vec!["bank".into(), "card".into()],
            columns: vec![
                link("id", &[("bank", "id"), ("card", "id")]),
                link("value", &[("bank", "signed"), ("card", "value")]),
            ],
        };
        crate::link::create(&state, "all", &definition).unwrap();
        assert_eq!(values(&state, "all", "value"), ["10.0", "-4.0", "-1.0", "-2.5", "7.0"]);

        // The linked table follows new rows, a new name and a new type.
        append_rows(&state, &dir, "id,direction,amount\n4,OUT,2\n", false).unwrap();
        save(&state, &change("signed", "Signed", &format!("{SIGNED} / 2"))).unwrap();
        assert_eq!(values(&state, "all", "value"), ["5.0", "-2.0", "-0.5", "-1.0", "-2.5", "7.0"]);
    }

    #[test]
    fn checks_a_formula_on_the_first_rows() {
        let (state, _dir) = setup();
        let found = check(&state, &column("", "'bank'[AMOUNT] * [amount] / 4")).unwrap();
        assert_eq!((found.kind, found.columns), (ColumnType::Decimal, vec!["amount".into()]));
        assert_eq!(found.rows[1], [Some("4".into()), Some("4.0".into())]);
        assert!(message(check(&state, &column("", "[amount] *"))).contains("too early"));
    }

    #[test]
    fn new_rows_are_calculated_too() {
        let (state, dir) = setup();
        save(&state, &column("signed", SIGNED)).unwrap();
        // The file has a column with the same name, which the table does not take over.
        let content = "id,direction,amount,Signed\n3,out,1,5\n4,OUT,2.5,text\n";
        assert_eq!(append_rows(&state, &dir, content, true).unwrap(), 1);
        assert_eq!(values(&state, "bank", "signed"), ["10.0", "-4.0", "-1.0", "-2.5"]);
        assert_eq!(list_tables(&state).unwrap()[0].columns.len(), 4);

        let plan = EnrichPlan {
            dataset_id: stage(&state, &dir, "id,amount\n1,20\n7,3\n"),
            table: "bank".into(),
            table_key: "id".into(),
            dataset_key: "id".into(),
            new_columns: vec![],
            shared_values: SharedValues::Overwrite,
            add_unmatched: true,
        };
        enrich(&state, &plan).unwrap();
        assert_eq!(values(&state, "bank", "signed"), ["20.0", "-4.0", "-1.0", "-2.5", "3.0"]);
    }

    #[test]
    fn a_change_that_breaks_a_formula_does_not_happen() {
        let (state, dir) = setup();
        save(&state, &column("signed", SIGNED)).unwrap();
        let text = append_rows(&state, &dir, "id,direction,amount\n4,OUT,many\n", false);
        assert!(message(text).contains("“signed” does not fit any more"));
        assert!(message(drop_column(&state, "bank", "amount")).contains("“signed” uses “amount”"));
        let mut to = TypeChange {
            table: "bank".into(),
            column: "amount".into(),
            kind: Some(ColumnType::Text),
            format: Default::default(),
        };
        assert!(change_type(&state, &to).is_err());
        assert_eq!(values(&state, "bank", "signed"), ["10", "-4", "-1"]);

        to.kind = Some(ColumnType::Decimal);
        change_type(&state, &to).unwrap();
        assert_eq!(values(&state, "bank", "signed"), ["10.0", "-4.0", "-1.0"]);
        to.column = "signed".into();
        assert!(message(change_type(&state, &to)).contains("formula"));

        drop_column(&state, "bank", "signed").unwrap();
        drop_column(&state, "bank", "amount").unwrap();
    }

    #[test]
    fn calculated_columns_can_build_on_each_other() {
        let (state, _dir) = setup();
        save(&state, &column("signed", SIGNED)).unwrap();
        save(&state, &column("a double", "[Signed] * 2")).unwrap();
        assert_eq!(values(&state, "bank", "a double"), ["20", "-8", "-2"]);
        // A new type, a new formula and a new name reach the other column.
        save(&state, &change("signed", "SIGNED] value", "[amount] + 0.5")).unwrap();
        assert_eq!(values(&state, "bank", "a double"), ["21.0", "9.0", "3.0"]);
        let formulas = calculated::formulas(&state.db.reader().unwrap(), "bank").unwrap();
        assert_eq!(formulas["a double"], "[SIGNED]] value] * 2");

        let circle = change("SIGNED] value", "x", "[a double] + 1");
        assert!(message(check(&state, &circle)).contains("its own result"));
        assert!(message(save(&state, &circle)).contains("its own result"));
        assert!(message(save(&state, &column("id ", "1"))).contains("already"));
        assert!(message(save(&state, &column(" ", "1"))).contains("name"));
        assert!(message(save(&state, &change("amount", "amount", "1"))).contains("not a calc"));
    }

    #[test]
    fn everything_follows_a_renamed_column_and_table() {
        let (state, dir) = setup();
        save(&state, &column("kind", "[direction] & [id]")).unwrap();
        let setup = Setup {
            table: "bank".into(),
            list_id: "list".into(),
            identifying: vec!["kind".into()],
            context: vec![],
            preview: vec!["id".into(), "kind".into()],
            category: "a".into(),
            subcategory: "b".into(),
            origin: "c".into(),
        };
        let place = |column: &str| ColumnPlace { column: column.into(), hidden: true };
        {
            let connection = state.db.writer();
            categories::save(&connection, &setup).unwrap();
            let columns = [place("kind"), place("id")];
            layout::save(&connection, "bank", Place::Table, &columns).unwrap();
            layout::save(&connection, "bank", Place::Rows, &columns[..1]).unwrap();
        }
        // Only another case.
        save(&state, &change("kind", "Kind", "'bank'[direction] & \"!\"")).unwrap();
        rename_table(&state, "bank", "account").unwrap();
        let table = list_tables(&state).unwrap().remove(0);
        assert_eq!(table.columns[3].formula.as_deref(), Some("[direction] & \"!\""));
        assert_eq!(table.layout, [place("Kind"), place("id")]);
        assert_eq!(table.rows_layout, [place("Kind")]);
        let found = categories::find(&state.db.reader().unwrap(), "account").unwrap().unwrap();
        assert_eq!(found.identifying, ["Kind"]);
        assert_eq!(found.preview, ["id", "Kind"]);

        // Nothing is left for later tables with the same name.
        drop_table(&state, "account").unwrap();
        let id = stage(&state, &dir, "Kind\n1\n");
        create_table(&state, &NewTable::all(&id, "account")).unwrap();
        let table = list_tables(&state).unwrap().remove(0);
        assert_eq!((table.columns[0].formula.as_ref(), table.layout), (None, vec![]));
        assert!(table.rows_layout.is_empty());
    }

    #[test]
    fn the_database_opens_again_after_a_crash() {
        let (state, dir) = setup();
        state.db.writer().execute_batch("CHECKPOINT").unwrap();
        save(&state, &column("signed", SIGNED)).unwrap();
        save(&state, &change("signed", "text", "UPPER([direction]) & ROUND([amount] / 3, 1)"))
            .unwrap();

        // A crash leaves the files as they are now.
        let copy = dir.path().join("copy");
        std::fs::create_dir(&copy).unwrap();
        for name in [crate::DATABASE_FILE.to_string(), format!("{}.wal", crate::DATABASE_FILE)] {
            std::fs::copy(dir.path().join(&name), copy.join(&name)).unwrap();
        }
        let db = database::Database::open(&copy.join(crate::DATABASE_FILE)).unwrap();
        let found: String = db
            .reader()
            .unwrap()
            .query_row("SELECT text FROM bank WHERE id = 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(found, "IN3.3");
    }
}
