use crate::core::AppState;
use crate::core::database;
use crate::core::error::{AppError, AppResult};
use crate::core::linked::{self, LinkedTable};

pub fn create(state: &AppState, name: &str, definition: &LinkedTable) -> AppResult<String> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    let name = database::available_name(&transaction, name)?;
    linked::save(&transaction, name, definition)?;
    transaction.commit()?;
    Ok(name.to_string())
}

pub fn update(state: &AppState, name: &str, definition: &LinkedTable) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    if linked::find(&transaction, name)?.is_none() {
        return Err(AppError::NotFound(format!("The linked table “{name}” does not exist.")));
    }
    linked::save(&transaction, name, definition)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{drop_table, list_tables, rename_table};
    use crate::core::columns::ColumnType;
    use crate::core::linked::{ColumnLink, LinkedColumn};
    use crate::core::testing;
    use crate::structure::{TypeChange, change_type, drop_column};
    use tempfile::TempDir;

    fn column(name: &str, links: &[(&str, &str)]) -> LinkedColumn {
        let links = links
            .iter()
            .map(|(table, column)| ColumnLink { table: (*table).into(), column: (*column).into() })
            .collect();
        LinkedColumn { name: name.into(), kind: None, links }
    }

    fn definition() -> LinkedTable {
        LinkedTable {
            sources: vec!["north".into(), "south's".into()],
            columns: vec![
                column("item", &[("north", "item"), ("south's", "Product")]),
                column("value", &[("north", "cost"), ("south's", "price")]),
                column("bonus", &[("south's", "bonus")]),
            ],
        }
    }

    fn setup() -> (AppState, TempDir) {
        let (state, dir) = testing::state();
        execute(
            &state,
            "CREATE TABLE north AS SELECT * FROM (VALUES ('milk', 1), ('bread', 3)) t(item, cost);
             CREATE TABLE \"south's\" AS
                 SELECT * FROM (VALUES ('milk', 1.25::DOUBLE, true)) t(\"Product\", price, bonus)",
        );
        create(&state, "all", &definition()).unwrap();
        (state, dir)
    }

    fn execute(state: &AppState, sql: &str) {
        state.db.writer().execute_batch(sql).unwrap();
    }

    fn rows(state: &AppState, table: &str) -> Vec<String> {
        testing::rows(state, &format!("SELECT COLUMNS(*)::VARCHAR FROM \"{table}\""))
            .iter()
            .map(|row| {
                row.iter().map(|c| c.as_deref().unwrap_or("∅")).collect::<Vec<_>>().join("|")
            })
            .collect()
    }

    fn kinds(state: &AppState, table: &str) -> Vec<(String, ColumnType)> {
        let tables = list_tables(state).unwrap();
        let table = tables.into_iter().find(|t| t.name == table).unwrap();
        table.columns.into_iter().map(|c| (c.name, c.kind)).collect()
    }

    fn change(table: &str, column: &str, kind: Option<ColumnType>) -> TypeChange {
        TypeChange { table: table.into(), column: column.into(), kind, format: Default::default() }
    }

    #[test]
    fn shows_the_rows_of_all_sources() {
        let (state, _dir) = setup();
        assert_eq!(rows(&state, "all"), ["milk|1.0|∅", "bread|3.0|∅", "milk|1.25|true"]);
        execute(&state, "INSERT INTO north VALUES ('eggs', 2)");
        assert_eq!(rows(&state, "all")[2], "eggs|2.0|∅");

        let tables = list_tables(&state).unwrap();
        assert_eq!(
            tables.iter().map(|t| &*t.name).collect::<Vec<_>>(),
            ["all", "north", "south's"]
        );
        assert_eq!(tables[0].row_count, 4);
        assert_eq!(tables[0].linked, Some(definition()));
        assert_eq!(tables[1].linked, None);
    }

    #[test]
    fn follows_deleted_columns() {
        let (state, _dir) = setup();
        drop_column(&state, "north", "cost").unwrap();
        assert_eq!(rows(&state, "all"), ["milk|∅|∅", "bread|∅|∅", "milk|1.25|true"]);
        // Nothing else fills this column, so it goes away.
        drop_column(&state, "south's", "bonus").unwrap();
        assert_eq!(rows(&state, "all"), ["milk|∅", "bread|∅", "milk|1.25"]);
        assert!(drop_column(&state, "north", "item").is_err());
    }

    #[test]
    fn follows_changed_types() {
        let (state, _dir) = setup();
        assert_eq!(kinds(&state, "all")[1].1, ColumnType::Decimal);
        change_type(&state, &change("south's", "price", Some(ColumnType::Text))).unwrap();
        assert_eq!(kinds(&state, "all")[1].1, ColumnType::Text);

        // A type that was chosen stays, and odd values become empty instead of breaking the view.
        change_type(&state, &change("all", "value", Some(ColumnType::Integer))).unwrap();
        execute(&state, "INSERT INTO \"south's\" VALUES ('tea', 'free', NULL)");
        assert_eq!(kinds(&state, "all")[1].1, ColumnType::Integer);
        assert_eq!(rows(&state, "all")[3], "tea|∅|∅");
        change_type(&state, &change("all", "value", None)).unwrap();
        assert_eq!(rows(&state, "all")[3], "tea|free|∅");
        // The source was never touched.
        assert_eq!(rows(&state, "south's")[1], "tea|free|∅");
    }

    #[test]
    fn follows_new_names() {
        let (state, _dir) = setup();
        rename_table(&state, "north", "North").unwrap();
        rename_table(&state, "South's", "s").unwrap_err();
        rename_table(&state, "south's", "s").unwrap();
        rename_table(&state, "all", "shops").unwrap();
        assert_eq!(rows(&state, "shops").len(), 3);
        let linked = linked::find(&state.db.reader().unwrap(), "shops").unwrap().unwrap();
        assert_eq!(linked.sources, ["North", "s"]);
        assert!(rename_table(&state, "s", "SHOPS").is_err());
    }

    #[test]
    fn deleting_a_source_never_leaves_an_empty_linked_table() {
        let (state, _dir) = setup();
        drop_table(&state, "south's").unwrap();
        assert_eq!(rows(&state, "all"), ["milk|1", "bread|3"]);
        // The last source is protected, and the failed attempt changes nothing.
        assert!(matches!(drop_table(&state, "north"), Err(AppError::Invalid(_))));
        assert_eq!(rows(&state, "all").len(), 2);
        drop_table(&state, "all").unwrap();
        drop_table(&state, "north").unwrap();
        assert!(list_tables(&state).unwrap().is_empty());
        for table in ["linked_tables", "linked_sources", "linked_columns", "column_links"] {
            let count = format!("SELECT count(*)::VARCHAR FROM meta.{table}");
            assert_eq!(testing::rows(&state, &count), [[Some("0".into())]]);
        }
    }

    #[test]
    fn deleting_a_linked_column_leaves_the_sources_alone() {
        let (state, _dir) = setup();
        drop_column(&state, "all", "bonus").unwrap();
        assert_eq!(rows(&state, "all"), ["milk|1.0", "bread|3.0", "milk|1.25"]);
        assert_eq!(rows(&state, "south's"), ["milk|1.25|true"]);
    }

    #[test]
    fn updates_and_refuses_bad_definitions() {
        let (state, _dir) = setup();
        let with = |columns| LinkedTable { columns, ..definition() };
        let item = || column("item", &[("north", "item"), ("south's", "Product")]);

        update(&state, "all", &with(vec![item()])).unwrap();
        assert_eq!(rows(&state, "all"), ["milk", "bread", "milk"]);
        assert!(update(&state, "north", &definition()).is_err());

        for columns in [
            vec![],
            vec![item(), item()],
            vec![item(), column(" ", &[("north", "cost")])],
            vec![item(), column("x", &[])],
            vec![item(), column("x", &[("north", "nope")])],
            vec![item(), column("x", &[("nowhere", "cost")])],
            vec![item(), column("x", &[("north", "cost"), ("north", "item")])],
            vec![column("x", &[("north", "cost")])],
        ] {
            assert!(create(&state, "other", &with(columns)).is_err());
        }
        assert!(create(&state, "NORTH", &definition()).is_err());
        let nested = LinkedTable {
            sources: vec!["all".into()],
            columns: vec![column("item", &[("all", "item")])],
        };
        assert!(create(&state, "nested", &nested).is_err());
        assert_eq!(list_tables(&state).unwrap().len(), 3);
    }
}
