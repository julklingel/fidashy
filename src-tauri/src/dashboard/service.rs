use duckdb::types::Type;
use duckdb::{Connection, Row, params};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::{
    Chart, ChartContent, ChartPlace, Dashboard, DateColumn, DateSlice, Place, TableFilters,
};
use crate::core::AppState;
use crate::core::charts::ChartSpec;
use crate::core::error::{AppError, AppResult};
use crate::core::filters::{self, Filter};
use crate::core::periods::Period;

const MAX_NAME_LENGTH: usize = 120;

pub fn list(state: &AppState) -> AppResult<Vec<Dashboard>> {
    Ok(state
        .db
        .reader()?
        .prepare("SELECT id, name FROM dashboards.dashboards ORDER BY lower(name)")?
        .query_map([], |row| Ok(Dashboard { id: row.get(0)?, name: row.get(1)? }))?
        .collect::<Result<_, _>>()?)
}

pub fn create(state: &AppState, name: &str) -> AppResult<Dashboard> {
    let connection = state.db.writer();
    let id = Uuid::new_v4().to_string();
    let name = available_name(&connection, &id, name)?.to_string();
    connection
        .execute("INSERT INTO dashboards.dashboards (id, name) VALUES (?, ?)", [&id, &name])?;
    Ok(Dashboard { id, name })
}

pub fn rename(state: &AppState, id: &str, name: &str) -> AppResult<()> {
    let connection = state.db.writer();
    let name = available_name(&connection, id, name)?;
    let changed =
        connection.execute("UPDATE dashboards.dashboards SET name = ? WHERE id = ?", [name, id])?;
    found(changed, "dashboard")
}

pub fn delete(state: &AppState, id: &str) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    transaction.execute("DELETE FROM dashboards.charts WHERE dashboard_id = ?", [id])?;
    transaction.execute("DELETE FROM dashboards.table_filters WHERE dashboard_id = ?", [id])?;
    transaction.execute("DELETE FROM dashboards.date_columns WHERE dashboard_id = ?", [id])?;
    transaction.execute("DELETE FROM dashboards.dashboards WHERE id = ?", [id])?;
    transaction.commit()?;
    Ok(())
}

pub fn list_filters(state: &AppState, dashboard_id: &str) -> AppResult<Vec<TableFilters>> {
    Ok(state
        .db
        .reader()?
        .prepare(
            "SELECT table_name, filters FROM dashboards.table_filters
             WHERE dashboard_id = ? ORDER BY table_name",
        )?
        .query_map([dashboard_id], |row| {
            Ok(TableFilters { table: row.get(0)?, filters: read_filters(row, 1)? })
        })?
        .collect::<Result<_, _>>()?)
}

/// Replaces the filters of a dashboard for one table.
pub fn set_filters(
    state: &AppState,
    dashboard_id: &str,
    table: &str,
    filters: &[Filter],
) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, dashboard_id)?;
    transaction.execute(
        "DELETE FROM dashboards.table_filters WHERE dashboard_id = ? AND table_name = ?",
        [dashboard_id, table],
    )?;
    if !filters.is_empty() {
        transaction.execute(
            "INSERT INTO dashboards.table_filters VALUES (?, ?, ?)",
            [dashboard_id, table, &to_json(&filters)],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub fn date_slice(state: &AppState, dashboard_id: &str) -> AppResult<DateSlice> {
    let connection = state.db.reader()?;
    ensure_exists(&connection, dashboard_id)?;
    let period = connection.query_row(
        "SELECT period FROM dashboards.dashboards WHERE id = ?",
        [dashboard_id],
        |row| row.get(0),
    )?;
    let columns = connection
        .prepare(
            "SELECT table_name, column_name FROM dashboards.date_columns
             WHERE dashboard_id = ? ORDER BY table_name",
        )?
        .query_map([dashboard_id], |row| {
            Ok(DateColumn { table: row.get(0)?, column: row.get(1)? })
        })?
        .collect::<Result<_, _>>()?;
    Ok(DateSlice { period, columns })
}

pub fn set_date_slice(state: &AppState, dashboard_id: &str, slice: &DateSlice) -> AppResult<()> {
    if slice.period.as_deref().is_some_and(|period| Period::read(period).is_none()) {
        return Err(AppError::invalid("Choose a period."));
    }
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    ensure_exists(&transaction, dashboard_id)?;
    transaction.execute(
        "UPDATE dashboards.dashboards SET period = ? WHERE id = ?",
        params![slice.period, dashboard_id],
    )?;
    transaction
        .execute("DELETE FROM dashboards.date_columns WHERE dashboard_id = ?", [dashboard_id])?;
    for DateColumn { table, column } in &slice.columns {
        transaction.execute(
            "INSERT INTO dashboards.date_columns VALUES (?, ?, ?)",
            [dashboard_id, table, column],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub fn list_charts(state: &AppState, dashboard_id: &str) -> AppResult<Vec<Chart>> {
    let connection = state.db.reader()?;
    ensure_exists(&connection, dashboard_id)?;
    Ok(connection
        .prepare(
            "SELECT id, title, kind, table_name, x_column, grain, aggregate, y_column,
                 category_column, filters, x, y, width, height, columns, summaries,
                 category_grain, across, totals, detail_column, detail_grain
             FROM dashboards.charts WHERE dashboard_id = ? ORDER BY y, x",
        )?
        .query_map([dashboard_id], read_chart)?
        .collect::<Result<_, _>>()?)
}

pub fn create_chart(
    state: &AppState,
    dashboard_id: &str,
    content: ChartContent,
    place: Place,
) -> AppResult<Chart> {
    let connection = state.db.writer();
    ensure_exists(&connection, dashboard_id)?;
    let id = Uuid::new_v4().to_string();
    let ChartContent { title, spec } = &content;
    connection.execute(
        "INSERT INTO dashboards.charts
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            id,
            dashboard_id,
            title.trim(),
            to_text(&spec.kind),
            spec.table,
            spec.x,
            spec.grain.as_ref().map(to_text),
            to_text(&spec.aggregate),
            spec.y,
            spec.category,
            place.x,
            place.y,
            place.width,
            place.height,
            to_json(&spec.filters),
            to_json(&spec.columns),
            to_json(&spec.summaries),
            spec.category_grain.as_ref().map(to_text),
            spec.across.as_ref().map(to_text),
            spec.totals,
            spec.detail,
            spec.detail_grain.as_ref().map(to_text),
        ],
    )?;
    Ok(Chart { id, content, place })
}

pub fn update_chart(state: &AppState, id: &str, content: &ChartContent) -> AppResult<()> {
    let ChartContent { title, spec } = content;
    let changed = state.db.writer().execute(
        "UPDATE dashboards.charts SET title = ?, kind = ?, table_name = ?, x_column = ?,
             grain = ?, aggregate = ?, y_column = ?, category_column = ?, filters = ?,
             columns = ?, summaries = ?, category_grain = ?, across = ?, totals = ?,
             detail_column = ?, detail_grain = ?
         WHERE id = ?",
        params![
            title.trim(),
            to_text(&spec.kind),
            spec.table,
            spec.x,
            spec.grain.as_ref().map(to_text),
            to_text(&spec.aggregate),
            spec.y,
            spec.category,
            to_json(&spec.filters),
            to_json(&spec.columns),
            to_json(&spec.summaries),
            spec.category_grain.as_ref().map(to_text),
            spec.across.as_ref().map(to_text),
            spec.totals,
            spec.detail,
            spec.detail_grain.as_ref().map(to_text),
            id,
        ],
    )?;
    found(changed, "chart")
}

pub fn delete_chart(state: &AppState, id: &str) -> AppResult<()> {
    state.db.writer().execute("DELETE FROM dashboards.charts WHERE id = ?", [id])?;
    Ok(())
}

pub fn place_charts(state: &AppState, places: &[ChartPlace]) -> AppResult<()> {
    let mut connection = state.db.writer();
    let transaction = connection.transaction()?;
    {
        let mut statement = transaction.prepare(
            "UPDATE dashboards.charts SET x = ?, y = ?, width = ?, height = ? WHERE id = ?",
        )?;
        for ChartPlace { id, place } in places {
            statement.execute(params![place.x, place.y, place.width, place.height, id])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

fn read_chart(row: &Row<'_>) -> duckdb::Result<Chart> {
    let spec = ChartSpec {
        kind: from_text(row, 2)?,
        table: row.get(3)?,
        x: row.get(4)?,
        grain: from_text(row, 5)?,
        aggregate: from_text(row, 6)?,
        y: row.get(7)?,
        category: row.get(8)?,
        filters: read_filters(row, 9)?,
        columns: from_json(row, 14)?,
        summaries: from_json(row, 15)?,
        category_grain: from_text(row, 16)?,
        across: from_text(row, 17)?,
        totals: row.get(18)?,
        detail: row.get(19)?,
        detail_grain: from_text(row, 20)?,
    };
    Ok(Chart {
        id: row.get(0)?,
        content: ChartContent { title: row.get(1)?, spec },
        place: Place {
            x: row.get(10)?,
            y: row.get(11)?,
            width: row.get(12)?,
            height: row.get(13)?,
        },
    })
}

/// Stores choices under the names that the interface uses as well.
fn to_text(choice: &impl Serialize) -> Option<String> {
    serde_json::to_value(choice).ok()?.as_str().map(str::to_string)
}

fn from_text<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> duckdb::Result<T> {
    let text: Option<String> = row.get(index)?;
    serde_json::from_value(text.map_or(Value::Null, Value::String))
        .map_err(|e| unreadable(index, e))
}

fn to_json(value: &impl Serialize) -> String {
    json!(value).to_string()
}

fn read_filters(row: &Row<'_>, index: usize) -> duckdb::Result<Vec<Filter>> {
    Ok(filters::join_alternatives(from_json(row, index)?))
}

fn from_json<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> duckdb::Result<T> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|error| unreadable(index, error))
}

fn unreadable(index: usize, error: serde_json::Error) -> duckdb::Error {
    duckdb::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
}

fn found(changed: usize, what: &str) -> AppResult<()> {
    if changed == 0 {
        return Err(AppError::NotFound(format!("This {what} does not exist any more.")));
    }
    Ok(())
}

fn ensure_exists(connection: &Connection, id: &str) -> AppResult<()> {
    let count: usize = connection.query_row(
        "SELECT count(*) FROM dashboards.dashboards WHERE id = ?",
        [id],
        |row| row.get(0),
    )?;
    found(count, "dashboard")
}

/// Checks a name that the user typed. A dashboard may keep its own name.
fn available_name<'a>(connection: &Connection, id: &str, name: &'a str) -> AppResult<&'a str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Enter a name for the dashboard."));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AppError::invalid(format!(
            "The name can have at most {MAX_NAME_LENGTH} characters."
        )));
    }
    let taken: bool = connection.query_row(
        "SELECT count(*) > 0 FROM dashboards.dashboards WHERE lower(name) = lower(?) AND id != ?",
        [name, id],
        |row| row.get(0),
    )?;
    if taken {
        return Err(AppError::invalid(format!("There is already a dashboard named “{name}”.")));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::charts::{Aggregate, ChartKind, Grain, ShownColumn};
    use crate::core::filters::Operator;
    use crate::core::testing;

    fn content(title: &str, table: &str) -> ChartContent {
        let spec = ChartSpec {
            kind: ChartKind::Bar,
            table: table.into(),
            x: "it's \"odd\"".into(),
            grain: Some(Grain::Quarter),
            aggregate: Aggregate::Sum,
            y: Some("price".into()),
            category: None,
            category_grain: None,
            across: None,
            totals: false,
            detail: None,
            detail_grain: None,
            filters: Vec::new(),
            columns: Vec::new(),
            summaries: Vec::new(),
        };
        ChartContent { title: title.into(), spec }
    }

    const PLACE: Place = Place { x: 0, y: 0, width: 6, height: 5 };

    #[test]
    fn dashboard_lifecycle() {
        let (state, _dir) = testing::state();
        let sales = create(&state, " Sales ").unwrap();
        create(&state, "costs").unwrap();
        assert!(create(&state, "SALES").is_err());
        assert!(create(&state, " ").is_err());
        assert!(rename(&state, &sales.id, "Costs").is_err());
        rename(&state, &sales.id, "sales").unwrap();
        assert!(matches!(rename(&state, "gone", "x"), Err(AppError::NotFound(_))));
        let names: Vec<_> = list(&state).unwrap().into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["costs", "sales"]);

        create_chart(&state, &sales.id, content("", "orders"), PLACE).unwrap();
        delete(&state, &sales.id).unwrap();
        assert_eq!(list(&state).unwrap().len(), 1);
        assert!(matches!(list_charts(&state, &sales.id), Err(AppError::NotFound(_))));
        let left = testing::rows(&state, "SELECT count(*)::VARCHAR FROM dashboards.charts");
        assert_eq!(left, [[Some("0".into())]]);
    }

    #[test]
    fn filters_belong_to_a_dashboard_and_a_table() {
        let (state, _dir) = testing::state();
        let ids = ["a", "b"].map(|name| create(&state, name).unwrap().id);
        let filters = |value: &str| {
            let values = vec![value.into()];
            vec![Filter { column: "currency".into(), operator: Operator::Equals, values }]
        };
        let set = |id: &str, table, filters: &[Filter]| set_filters(&state, id, table, filters);
        set(&ids[0], "orders", &filters("USD")).unwrap();
        set(&ids[0], "orders", &filters("EUR")).unwrap();
        set(&ids[0], "stores", &filters("EUR")).unwrap();
        set(&ids[1], "orders", &filters("GBP")).unwrap();
        set(&ids[0], "stores", &[]).unwrap();
        assert!(set("gone", "orders", &[]).is_err());
        let expected = [TableFilters { table: "orders".into(), filters: filters("EUR") }];
        assert_eq!(list_filters(&state, &ids[0]).unwrap(), expected);

        delete(&state, &ids[0]).unwrap();
        assert!(list_filters(&state, &ids[0]).unwrap().is_empty());
        assert_eq!(list_filters(&state, &ids[1]).unwrap().len(), 1);
    }

    #[test]
    fn a_dashboard_keeps_its_date_slice() {
        let (state, _dir) = testing::state();
        let id = create(&state, "Sales").unwrap().id;
        assert_eq!(date_slice(&state, &id).unwrap(), DateSlice::default());
        let columns = vec![DateColumn { table: "orders".into(), column: "paid".into() }];
        let mut slice = DateSlice { period: Some("lastYear".into()), columns };
        set_date_slice(&state, &id, &slice).unwrap();
        slice.period = Some("2025-Q1".into());
        set_date_slice(&state, &id, &slice).unwrap();
        assert_eq!(date_slice(&state, &id).unwrap(), slice);
        slice.period = Some("soon".into());
        assert!(set_date_slice(&state, &id, &slice).is_err());
        assert!(set_date_slice(&state, "gone", &DateSlice::default()).is_err());
        delete(&state, &id).unwrap();
        let left = testing::rows(&state, "SELECT table_name FROM dashboards.date_columns");
        assert!(left.is_empty());
    }

    #[test]
    fn charts_keep_what_was_saved() {
        let (state, _dir) = testing::state();
        let id = create(&state, "Sales").unwrap().id;
        let first = create_chart(&state, &id, content("First", "orders"), PLACE).unwrap();
        let below = Place { y: 5, ..PLACE };
        let mut table = content("Second", "stores");
        table.spec.kind = ChartKind::Table;
        table.spec.columns = vec![ShownColumn { name: "a \"b\"".into(), summarized: true }];
        table.spec.summaries = vec![Aggregate::Median, Aggregate::Sum];
        let second = create_chart(&state, &id, table, below).unwrap();
        assert_eq!(list_charts(&state, &id).unwrap(), [first.clone(), second.clone()]);

        let mut changed = content("", "orders");
        changed.spec.kind = ChartKind::Line;
        changed.spec.grain = None;
        changed.spec.category = Some("store".into());
        changed.spec.category_grain = Some(Grain::Week);
        changed.spec.across = Some(Aggregate::Average);
        changed.spec.totals = true;
        changed.spec.detail = Some("city".into());
        changed.spec.detail_grain = Some(Grain::Day);
        changed.spec.filters = vec![Filter {
            column: "it's \"odd\"".into(),
            operator: Operator::NotEquals,
            values: vec!["ä \\ '".into(), String::new()],
        }];
        update_chart(&state, &first.id, &changed).unwrap();
        let place = Place { x: 6, y: 9, width: 4, height: 3 };
        place_charts(&state, &[ChartPlace { id: first.id.clone(), place }]).unwrap();
        let expected = Chart { content: changed, place, ..first.clone() };
        assert_eq!(list_charts(&state, &id).unwrap(), [second.clone(), expected]);

        delete_chart(&state, &second.id).unwrap();
        assert_eq!(list_charts(&state, &id).unwrap().len(), 1);
        assert!(update_chart(&state, &second.id, &content("", "orders")).is_err());
    }
}
