use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use duckdb::{Connection, params_from_iter};
use uuid::Uuid;

use super::model::*;
use crate::core::AppState;
use crate::core::columns::ColumnType;
use crate::core::database::{self, SCRATCH, TableColumn, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::linked::{self, RowSource};

const MAX_PAGE: u64 = 1_000;

/// The views that are currently open.
#[derive(Clone, Default)]
pub struct Views(Arc<Mutex<HashMap<String, OpenView>>>);

#[derive(Clone)]
struct OpenView {
    segments: Vec<Segment>,
    /// Scratch table that lists row ids in display order. Without one, the position is the row id.
    order: Option<String>,
}

/// Rows that are stored together. A linked table has a segment per source table, and its row ids
/// count on from one segment to the next.
#[derive(Clone)]
struct Segment {
    source: RowSource,
    first_id: u64,
    /// One more than the highest id.
    end_id: u64,
    row_count: u64,
}

impl Segment {
    fn table(&self) -> String {
        format!("main.{}", quote(&self.source.table))
    }

    fn is_dense(&self) -> bool {
        self.end_id - self.first_id == self.row_count
    }
}

impl Views {
    fn with<T>(&self, action: impl FnOnce(&mut HashMap<String, OpenView>) -> T) -> T {
        action(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub fn open(state: &AppState, views: &Views, query: &Query) -> AppResult<View> {
    let connection = state.db.reader()?;
    let columns = database::table_columns(&connection, &query.table)?;
    let segments = segments(&connection, &query.table)?;
    let id = Uuid::new_v4().to_string();
    // Fidashy never deletes single rows, so ids usually count up without gaps. But the database
    // file may have been edited by another program.
    let is_dense = segments.iter().all(Segment::is_dense);
    let (order, row_count) = if query.sort.is_none() && query.filters.is_empty() && is_dense {
        (None, segments.iter().map(|segment| segment.row_count).sum())
    } else {
        let order = format!("{SCRATCH}.{}", quote(&id));
        let row_count = materialize(&connection, query, &columns, &segments, &order)?;
        (Some(order), row_count)
    };
    views.with(|open| open.insert(id.clone(), OpenView { segments, order }));
    Ok(View { id, row_count })
}

fn segments(connection: &Connection, table: &str) -> AppResult<Vec<Segment>> {
    let mut first_id = 0;
    linked::row_sources(connection, table)?
        .into_iter()
        .map(|source| {
            let sql = format!(
                "SELECT count(*), coalesce(max(rowid) + 1, 0) FROM main.{}",
                quote(&source.table)
            );
            let (row_count, ids): (u64, u64) =
                connection.query_row(&sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let segment = Segment { source, first_id, end_id: first_id + ids, row_count };
            first_id = segment.end_id;
            Ok(segment)
        })
        .collect()
}

pub fn fetch(
    state: &AppState,
    views: &Views,
    id: &str,
    offset: u64,
    limit: u64,
) -> AppResult<Vec<Vec<Option<String>>>> {
    let view = views
        .with(|open| open.get(id).cloned())
        .ok_or_else(|| AppError::NotFound("This view is closed.".into()))?;
    let end = offset + limit.min(MAX_PAGE);
    let width = view.segments.first().map_or(0, |segment| segment.source.values.len());
    let parts: Vec<_> = view
        .segments
        .iter()
        // Without an order, most segments have nothing to do with the page.
        .filter(|segment| {
            view.order.is_some() || (segment.first_id < end && segment.end_id > offset)
        })
        .map(|segment| page(segment, view.order.as_deref(), offset, end))
        .collect();
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT * FROM ({}) ORDER BY position", parts.join(" UNION ALL "));
    let connection = state.db.reader()?;
    let mut statement = connection.prepare(&sql)?;
    let rows = statement
        .query_map([], |row| (1..=width).map(|index| row.get(index)).collect())?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Selects what a segment adds to a page: the position, then all values as text.
fn page(segment: &Segment, order: Option<&str>, offset: u64, end: u64) -> String {
    let Segment { source, first_id, end_id, .. } = segment;
    let table = segment.table();
    let values = source
        .values
        .iter()
        .map(|value| format!("CAST({value} AS VARCHAR)"))
        .collect::<Vec<_>>()
        .join(", ");
    match order {
        None => format!(
            "SELECT rowid + {first_id} AS position, {values} FROM {table}
             WHERE rowid >= {} AND rowid < {}",
            offset.saturating_sub(*first_id),
            end - first_id,
        ),
        // The values refer to columns of the table by name, so the names used here must not get in
        // their way.
        Some(order) => format!(
            "SELECT __fidashy_position AS position, {values} FROM {table} JOIN (
                 SELECT rowid AS __fidashy_position, row - {first_id} AS __fidashy_row FROM {order}
                 WHERE rowid >= {offset} AND rowid < {end}
                   AND row >= {first_id} AND row < {end_id}
             ) ON {table}.rowid = __fidashy_row"
        ),
    }
}

pub fn close(state: &AppState, views: &Views, id: &str) -> AppResult<()> {
    if let Some(OpenView { order: Some(order), .. }) = views.with(|open| open.remove(id)) {
        state.db.reader()?.execute_batch(&format!("DROP TABLE IF EXISTS {order}"))?;
    }
    Ok(())
}

/// Stores the ids of matching rows in display order and returns how many there are.
fn materialize(
    connection: &Connection,
    query: &Query,
    columns: &[TableColumn],
    segments: &[Segment],
    order: &str,
) -> AppResult<u64> {
    const ID: &str = "__fidashy_id";
    let mut conditions = Vec::new();
    let mut values = Vec::new();
    for filter in &query.filters {
        let (condition, value) =
            condition(database::find_column(columns, &filter.column)?, filter)?;
        conditions.push(condition);
        values.extend(value);
    }
    let filter = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };
    let sort = match &query.sort {
        None => String::new(),
        Some(sort) => format!(
            "{} {} NULLS LAST,",
            quote(&database::find_column(columns, &sort.column)?.name),
            if sort.descending { "DESC" } else { "ASC" }
        ),
    };
    let rows = segments
        .iter()
        .map(|segment| {
            let values = segment
                .source
                .values
                .iter()
                .zip(columns)
                .map(|(value, column)| format!("{value} AS {}", quote(&column.name)))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "SELECT rowid + {} AS {ID}, {values} FROM {}",
                segment.first_id,
                segment.table()
            )
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    let sql = format!(
        "CREATE TABLE {order} AS
         SELECT {ID} AS row FROM ({rows}) {filter} ORDER BY {sort} {ID}"
    );
    connection.execute(&sql, params_from_iter(values))?;
    Ok(connection.query_row(&format!("SELECT count(*) FROM {order}"), [], |row| row.get(0))?)
}

fn condition(column: &TableColumn, filter: &Filter) -> AppResult<(String, Option<String>)> {
    let name = quote(&column.name);
    let value = filter.value.trim().to_string();
    let comparison = |sign: &str| -> AppResult<(String, Option<String>)> {
        let value = comparable_value(column, &value)?;
        // Comparing as the widest matching type lets `> 1.5` work on whole numbers.
        let sql_type = match column.kind {
            ColumnType::Integer | ColumnType::Decimal => "DOUBLE",
            kind => kind.to_sql(),
        };
        // Whole numbers are compared exactly, since large ones lose digits as decimals.
        let sql_type = if column.kind == ColumnType::Integer && value.parse::<i64>().is_ok() {
            "BIGINT"
        } else {
            sql_type
        };
        Ok((format!("{name} {sign} CAST(? AS {sql_type})"), Some(value)))
    };
    match filter.operator {
        Operator::Contains => Ok((
            format!("contains(lower(CAST({name} AS VARCHAR)), lower(?))"),
            Some(filter.value.clone()),
        )),
        Operator::Equals => comparison("="),
        // Rows without a value are different from any value.
        Operator::NotEquals => comparison("IS DISTINCT FROM"),
        Operator::GreaterThan => comparison(">"),
        Operator::LessThan => comparison("<"),
        Operator::IsEmpty => Ok((format!("{name} IS NULL"), None)),
        Operator::IsNotEmpty => Ok((format!("{name} IS NOT NULL"), None)),
    }
}

fn comparable_value(column: &TableColumn, value: &str) -> AppResult<String> {
    let expected = match column.kind {
        ColumnType::Integer | ColumnType::Decimal if value.parse::<f64>().is_err() => "a number",
        ColumnType::Boolean if value.parse::<bool>().is_err() => "true or false",
        ColumnType::Date | ColumnType::Timestamp if !starts_like_a_date(value) => {
            "a date such as 2024-12-31"
        }
        _ => return Ok(value.to_string()),
    };
    Err(AppError::invalid(format!("“{}” needs {expected}.", column.name)))
}

fn starts_like_a_date(value: &str) -> bool {
    let parts: Vec<_> = value.get(..10).unwrap_or_default().split('-').collect();
    matches!(parts[..], [y, m, d]
        if y.len() == 4 && y.parse::<u16>().is_ok()
            && matches!(m.parse::<u8>(), Ok(1..=12)) && matches!(d.parse::<u8>(), Ok(1..=31)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::linked::{ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;
    use tempfile::TempDir;

    fn setup() -> (AppState, Views, TempDir) {
        let (state, dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE t AS SELECT range AS n, (range * 7919) % 10007 AS shuffled,
                 CASE WHEN range % 10 = 0 THEN NULL ELSE 'Item ' || range END AS label,
                 DATE '2024-01-01' + (range % 366)::INTEGER AS day
                 FROM range(300000)",
            )
            .unwrap();
        (state, Views::default(), dir)
    }

    fn query(sort: Option<(&str, bool)>, filters: &[(&str, Operator, &str)]) -> Query {
        Query {
            table: "t".into(),
            sort: sort.map(|(column, descending)| Sort { column: column.into(), descending }),
            filters: filters
                .iter()
                .map(|(column, operator, value)| Filter {
                    column: (*column).into(),
                    operator: *operator,
                    value: (*value).into(),
                })
                .collect(),
        }
    }

    fn first_column(rows: &[Vec<Option<String>>]) -> Vec<&str> {
        rows.iter().map(|row| row[0].as_deref().unwrap()).collect()
    }

    #[test]
    fn pages_through_the_plain_table() {
        let (state, views, _dir) = setup();
        let view = open(&state, &views, &query(None, &[])).unwrap();
        assert_eq!(view.row_count, 300_000);
        let rows = fetch(&state, &views, &view.id, 299_998, 100).unwrap();
        assert_eq!(first_column(&rows), ["299998", "299999"]);
        close(&state, &views, &view.id).unwrap();
        assert!(fetch(&state, &views, &view.id, 0, 1).is_err());
    }

    #[test]
    fn sorts_with_empty_values_last_and_stays_stable() {
        let (state, views, _dir) = setup();
        let view = open(&state, &views, &query(Some(("label", true)), &[])).unwrap();
        let rows = fetch(&state, &views, &view.id, 0, 2).unwrap();
        assert_eq!(first_column(&rows), ["99999", "99998"]);
        let rows = fetch(&state, &views, &view.id, 299_998, 5).unwrap();
        assert_eq!(first_column(&rows), ["299980", "299990"]);
        close(&state, &views, &view.id).unwrap();
        let left = testing::rows(
            &state,
            "SELECT count(*)::VARCHAR FROM duckdb_tables() WHERE database_name = 'scratch'",
        );
        assert_eq!(left, [[Some("0".into())]]);
    }

    #[test]
    fn filters() {
        let (state, views, _dir) = setup();
        let count = |filters: &[(&str, Operator, &str)]| {
            open(&state, &views, &query(None, filters)).map(|view| view.row_count)
        };
        assert_eq!(count(&[("label", Operator::Contains, "ITEM 29999")]).unwrap(), 10);
        assert_eq!(count(&[("label", Operator::IsEmpty, "")]).unwrap(), 30_000);
        assert_eq!(count(&[("label", Operator::NotEquals, "Item 1")]).unwrap(), 299_999);
        assert_eq!(count(&[("n", Operator::LessThan, "9.5")]).unwrap(), 10);
        assert_eq!(count(&[("day", Operator::LessThan, "2024-01-02")]).unwrap(), 820);
        assert_eq!(
            count(&[("n", Operator::GreaterThan, "10"), ("n", Operator::LessThan, "13")]).unwrap(),
            2
        );
        assert!(matches!(count(&[("n", Operator::Equals, "x' OR 1")]), Err(AppError::Invalid(_))));
        assert!(matches!(count(&[("day", Operator::Equals, "soon")]), Err(AppError::Invalid(_))));
    }

    #[test]
    fn tables_with_deleted_rows_page_correctly() {
        let (state, views, _dir) = setup();
        state.db.writer().execute_batch("DELETE FROM t WHERE n < 5").unwrap();
        let view = open(&state, &views, &query(None, &[])).unwrap();
        let rows = fetch(&state, &views, &view.id, 0, 2).unwrap();
        assert_eq!(first_column(&rows), ["5", "6"]);
    }

    #[test]
    fn pages_through_a_linked_table() {
        let (state, views, _dir) = setup();
        state
            .db
            .writer()
            .execute_batch("CREATE TABLE u AS SELECT 300000 + range AS id FROM range(1000)")
            .unwrap();
        let link =
            |table: &str, column: &str| ColumnLink { table: table.into(), column: column.into() };
        let column = |name: &str, links| LinkedColumn { name: name.into(), kind: None, links };
        let definition = LinkedTable {
            sources: vec!["t".into(), "u".into()],
            columns: vec![
                column("number", vec![link("t", "n"), link("u", "id")]),
                column("label", vec![link("t", "label")]),
            ],
        };
        crate::link::create(&state, "both", &definition).unwrap();
        let page = |sort, filters: &[_], offset| {
            let query = Query { table: "both".into(), ..query(sort, filters) };
            let view = open(&state, &views, &query).unwrap();
            let rows = fetch(&state, &views, &view.id, offset, 3).unwrap();
            let numbers = first_column(&rows).iter().map(|n| n.parse().unwrap()).collect();
            (view.row_count, numbers)
        };
        // Across the border between the two sources
        assert_eq!(page(None, &[], 299_999), (301_000, vec![299_999, 300_000, 300_001]));
        assert_eq!(
            page(Some(("number", true)), &[], 998),
            (301_000, vec![300_001, 300_000, 299_999])
        );
        let empty = ("label", Operator::IsEmpty, "");
        assert_eq!(page(None, &[empty], 29_999), (31_000, vec![299_990, 300_000, 300_001]));

        state.db.writer().execute_batch("DELETE FROM t WHERE n >= 5 AND n < 299999").unwrap();
        assert_eq!(page(None, &[], 4), (1_006, vec![4, 299_999, 300_000]));
    }
}
