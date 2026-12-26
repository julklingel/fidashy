use std::collections::HashMap;

use duckdb::Connection;

use super::axis::{Axis, Limits, MAX_PARTS, name_key};
use super::model::{AxisKind, ChartData, Label, Point};
use super::{card, matrix, totals};
use crate::core::AppState;
use crate::core::charts::{Aggregate, ChartKind, ChartSpec};
use crate::core::columns::ColumnType;
use crate::core::database::{self, TableColumn, find_column, quote};
use crate::core::error::{AppError, AppResult};
use crate::core::filters;

pub fn data(state: &AppState, spec: &ChartSpec) -> AppResult<ChartData> {
    let connection = state.db.reader()?;
    // The queries below have to see the same rows, even if an import finishes in between.
    connection.execute_batch("BEGIN TRANSACTION READ ONLY")?;
    let columns = database::table_columns(&connection, &spec.table)?;
    let rows = filtered_rows(spec, &columns)?;
    match spec.kind {
        ChartKind::Card => return card::read(&connection, spec, &rows, &columns),
        ChartKind::Table => return totals::read(&connection, spec, &rows, &columns),
        ChartKind::Matrix => return matrix::read(&connection, spec, &rows, &columns),
        ChartKind::Chat => return Err(AppError::invalid("A chat has no data of its own.")),
        _ => {}
    }
    let measure = Measure::of(spec, &columns)?;
    let axis = {
        let column = find_column(&columns, &spec.x)?;
        Axis::of(&connection, Limits::of(spec.kind), spec.grain, &rows, column)?
    };
    // Slices and rings are categories already.
    let category = match &spec.category {
        Some(name) if !spec.kind.is_round() => Some(find_column(&columns, name)?),
        _ => None,
    };
    let groups = Groups::read(&connection, spec, &rows, &axis, &measure, category)?;
    Ok(arrange(spec, axis, &measure, groups))
}

/// SQL for the rows that the chart uses.
fn filtered_rows(spec: &ChartSpec, columns: &[TableColumn]) -> AppResult<String> {
    let table = format!("main.{}", quote(&spec.table));
    Ok(match filters::condition(columns, &spec.filters)? {
        Some(condition) => format!("(SELECT * FROM {table} WHERE {condition})"),
        None => table,
    })
}

/// How the rows of a group become one number.
struct Measure {
    aggregate: Aggregate,
    /// SQL for the number of a single row.
    value: String,
}

impl Measure {
    fn of(spec: &ChartSpec, columns: &[TableColumn]) -> AppResult<Self> {
        let aggregate = spec.aggregate;
        if aggregate == Aggregate::Count {
            return Ok(Self { aggregate, value: "0".into() });
        }
        if spec.kind == ChartKind::Pie && aggregate != Aggregate::Sum {
            return Err(AppError::invalid(
                "A pie chart shows parts of a whole. Choose a total or the number of rows.",
            ));
        }
        if aggregate == Aggregate::Median {
            return Err(AppError::invalid("Only cards, tables and matrices can show a median."));
        }
        Ok(Self { aggregate, value: number(spec.y.as_deref(), columns)? })
    }

    /// Combines groups that were already aggregated.
    fn combine(&self) -> &'static str {
        match self.aggregate {
            Aggregate::Count => "CAST(sum(row_count) AS DOUBLE)",
            Aggregate::Sum => "sum(total)",
            Aggregate::Average => "sum(total) / nullif(sum(value_count), 0)",
            // `of` rejects it.
            Aggregate::Median => "NULL",
            Aggregate::Min => "min(low)",
            Aggregate::Max => "max(high)",
        }
    }

    /// Decides which categories are the largest. Averages say nothing about size, so their
    /// categories are ranked by the number of rows.
    fn weight(&self) -> &'static str {
        match self.aggregate {
            Aggregate::Sum => "abs(sum(total))",
            _ => "sum(row_count)",
        }
    }

    /// No rows add up to zero, but have no average.
    fn without_rows(&self) -> Option<f64> {
        matches!(self.aggregate, Aggregate::Count | Aggregate::Sum).then_some(0.0)
    }
}

/// SQL for the number that a row has in a column.
pub fn number(column: Option<&str>, columns: &[TableColumn]) -> AppResult<String> {
    let name = column.ok_or_else(|| {
        AppError::invalid("Choose a column with numbers, or show the number of rows.")
    })?;
    if !matches!(find_column(columns, name)?.kind, ColumnType::Integer | ColumnType::Decimal) {
        return Err(AppError::invalid(format!(
            "“{name}” has no numbers. Choose another column or show the number of rows."
        )));
    }
    let number = format!("CAST({} AS DOUBLE)", quote(name));
    // A single “not a number” would otherwise spoil its whole group.
    Ok(format!("CASE WHEN isfinite({number}) THEN {number} END"))
}

/// One number of the chart.
struct Group {
    place: Label,
    series: Label,
    value: Option<f64>,
}

struct Groups {
    /// In the order of the axis: names by size, everything else by value.
    groups: Vec<Group>,
    places: u64,
}

impl Groups {
    /// Reads the table once and aggregates it by x value and category. Everything after that works
    /// with these groups, which are far fewer than the rows.
    fn read(
        connection: &Connection,
        spec: &ChartSpec,
        rows: &str,
        axis: &Axis,
        measure: &Measure,
        category: Option<&TableColumn>,
    ) -> AppResult<Self> {
        let is_pie = spec.kind == ChartKind::Pie;
        let order = match axis.kind {
            // A large loss matters as much as a large gain.
            _ if spec.kind.is_round() => "abs(value) DESC NULLS LAST, place",
            AxisKind::Names => "value DESC NULLS LAST, place",
            _ => "place",
        };
        let max_places = axis.max_places.unwrap_or(u32::MAX as usize);
        let sql = format!(
            "WITH groups AS MATERIALIZED (
                 SELECT place, series, count(*) AS row_count, count(value) AS value_count,
                     sum(value) AS total, min(value) AS low, max(value) AS high
                 FROM (
                     SELECT {key} AS place, {category} AS series, {value} AS value
                     FROM {rows} WHERE {condition}
                 ) GROUP BY place, series
             ),
             place_values AS (
                 SELECT place, {combine} AS value FROM groups GROUP BY place
             ),
             places AS (
                 SELECT place, row_number() OVER (ORDER BY {order}) AS rank,
                     count(*) OVER () AS place_count
                 FROM place_values WHERE {shown_place}
             ),
             series AS (
                 SELECT series, row_number() OVER (ORDER BY {weight} DESC, series) AS rank
                 FROM groups GROUP BY series
             )
             SELECT least(p.rank, {max_places} + 1) AS place_rank,
                 CASE WHEN p.rank <= {max_places} THEN CAST(any_value(p.place) AS VARCHAR) END,
                 least(s.rank, {MAX_PARTS} + 1) AS series_rank,
                 CASE WHEN s.rank <= {MAX_PARTS} THEN any_value(s.series) END,
                 {combine}, any_value(place_count)
             FROM groups g
             JOIN places p ON g.place IS NOT DISTINCT FROM p.place
             JOIN series s ON g.series IS NOT DISTINCT FROM s.series
             WHERE {has_other} OR p.rank <= {max_places}
             GROUP BY place_rank, series_rank, p.rank <= {max_places}, s.rank <= {MAX_PARTS}
             ORDER BY place_rank, series_rank",
            key = axis.key,
            category = category.map_or("CAST(NULL AS VARCHAR)".into(), name_key),
            value = measure.value,
            condition = axis.condition,
            combine = measure.combine(),
            weight = measure.weight(),
            shown_place = match spec.kind {
                ChartKind::Pie => "value <> 0",
                ChartKind::Radial => "value IS NOT NULL",
                _ => "true",
            },
            // The rest of a bar chart is usually far larger than its bars and would dwarf them.
            has_other = is_pie,
        );
        let mut result = Self { groups: Vec::new(), places: 0 };
        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query([])?;
        let label = |rank: usize, max: usize, value: Option<String>| {
            if rank > max { Label::Other } else { Label::Value { value } }
        };
        while let Some(row) = rows.next()? {
            let place: Option<String> = row.get(1)?;
            result.groups.push(Group {
                place: label(row.get(0)?, max_places, place.map(|key| axis.label(key))),
                series: label(row.get(2)?, MAX_PARTS, row.get(3)?),
                value: row.get(4)?,
            });
            result.places = row.get(5)?;
        }
        Ok(result)
    }
}

/// Brings the groups into rows and columns and fills the gaps between them.
fn arrange(spec: &ChartSpec, axis: Axis, measure: &Measure, groups: Groups) -> ChartData {
    let is_round = spec.kind.is_round();
    let mut series: Vec<Label> = Vec::new();
    let mut points: Vec<Point> = Vec::new();
    for group in &groups.groups {
        if !series.contains(&group.series) {
            series.push(group.series.clone());
        }
    }
    // Colors follow this order, so it should not change whenever the numbers do.
    series.sort_by_key(sort_key);

    let empty = |x: Label, end: Option<String>| Point {
        x,
        end,
        values: vec![measure.without_rows(); series.len()],
        details: Vec::new(),
    };
    let mut index: HashMap<&str, usize> = HashMap::new();
    if let (Some(places), false) = (&axis.places, is_round || groups.groups.is_empty()) {
        for place in places {
            index.insert(&place.start, points.len());
            let x = Label::Value { value: Some(place.start.clone()) };
            points.push(empty(x, Some(place.end.clone())));
        }
    }
    for group in groups.groups {
        let position = match &group.place {
            Label::Value { value: Some(value) } => index.get(value.as_str()).copied(),
            _ => None,
        };
        let position = position.unwrap_or_else(|| {
            // Groups are sorted by place, so one without a value or beyond the limit is the last.
            if points.last().is_none_or(|point| point.x != group.place) {
                points.push(empty(group.place.clone(), axis.end_of(&group.place)));
            }
            points.len() - 1
        });
        if let Some(column) = series.iter().position(|label| *label == group.series) {
            points[position].values[column] = group.value.or(measure.without_rows());
        }
    }
    // A line suggests an order from left to right, which sizes do not have.
    if matches!(spec.kind, ChartKind::Line | ChartKind::Area) && axis.kind == AxisKind::Names {
        points.sort_by_key(|point| sort_key(&point.x));
    }
    let shown = axis.max_places.map_or(groups.places, |max| groups.places.min(max as u64));
    ChartData {
        axis: axis.kind,
        series_axis: AxisKind::Names,
        detail_axis: AxisKind::Names,
        hidden_details: 0,
        series_ends: vec![None; series.len()],
        totals: None,
        series,
        points,
        hidden_values: groups.places - shown,
        skipped_rows: axis.skipped_rows,
    }
}

/// By name, then empty, then the rest.
pub fn sort_key(label: &Label) -> (u8, Option<String>) {
    match label {
        Label::Value { value: Some(value) } => (0, Some(value.to_lowercase())),
        Label::Value { value: None } => (1, None),
        Label::Other => (2, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::charts::{Grain, ShownColumn};
    use crate::core::filters::{Filter, Operator};
    use crate::core::linked::{self, ColumnLink, LinkedColumn, LinkedTable};
    use crate::core::testing;

    fn spec(kind: ChartKind, x: &str, aggregate: Aggregate, y: Option<&str>) -> ChartSpec {
        ChartSpec {
            kind,
            table: "t".into(),
            x: x.into(),
            grain: None,
            aggregate,
            y: y.map(Into::into),
            category: None,
            category_grain: None,
            across: None,
            totals: false,
            detail: None,
            detail_grain: None,
            filters: Vec::new(),
            columns: Vec::new(),
            summaries: Vec::new(),
        }
    }

    fn state(sql: &str) -> (AppState, tempfile::TempDir) {
        let (state, dir) = testing::state();
        state.db.writer().execute_batch(sql).unwrap();
        (state, dir)
    }

    fn text(label: &Label) -> &str {
        match label {
            Label::Value { value } => value.as_deref().unwrap_or("(empty)"),
            Label::Other => "(other)",
        }
    }

    /// Writes each point like `x: 1, 2`.
    fn lines(data: &ChartData) -> Vec<String> {
        let number = |value: &Option<f64>| value.map_or("-".into(), |value| value.to_string());
        data.points
            .iter()
            .map(|point| {
                let values: Vec<_> = point.values.iter().map(number).collect();
                format!("{}: {}", text(&point.x), values.join(", "))
            })
            .collect()
    }

    /// The column names are the ones that the query uses itself.
    const SHOP: &str = "CREATE TABLE t (place VARCHAR, series VARCHAR, value DOUBLE);
        INSERT INTO t VALUES ('Rome', 'fruit', 3), ('Rome', 'bread', 4), ('Rome', 'fruit', 1),
            ('Oslo', 'fruit', 20), ('Bonn', NULL, NULL), (NULL, 'bread', 2), ('', 'bread', 3),
            ('Oslo', 'bread', 'nan')";

    #[test]
    fn aggregates_names_by_size() {
        let (state, _dir) = state(SHOP);
        let lines = |aggregate| {
            let y = (aggregate != Aggregate::Count).then_some("value");
            lines(&data(&state, &spec(ChartKind::Bar, "place", aggregate, y)).unwrap())
        };
        assert_eq!(lines(Aggregate::Sum), ["Oslo: 20", "Rome: 8", "(empty): 5", "Bonn: 0"]);
        assert_eq!(lines(Aggregate::Count), ["Rome: 3", "Oslo: 2", "(empty): 2", "Bonn: 1"]);
        assert_eq!(lines(Aggregate::Max), ["Oslo: 20", "Rome: 4", "(empty): 3", "Bonn: -"]);
        assert_eq!(lines(Aggregate::Min)[1], "(empty): 2");
        assert_eq!(lines(Aggregate::Average)[1], "Rome: 2.6666666666666665");
    }

    #[test]
    fn splits_by_category() {
        let (state, _dir) = state(SHOP);
        let mut spec = spec(ChartKind::Bar, "place", Aggregate::Sum, Some("value"));
        spec.category = Some("series".into());
        let result = data(&state, &spec).unwrap();
        assert_eq!(
            result.series.iter().map(text).collect::<Vec<_>>(),
            ["bread", "fruit", "(empty)"]
        );
        assert_eq!(
            lines(&result),
            ["Oslo: 0, 20, 0", "Rome: 4, 4, 0", "(empty): 5, 0, 0", "Bonn: 0, 0, 0"]
        );
        spec.kind = ChartKind::Line;
        assert_eq!(text(&data(&state, &spec).unwrap().points[0].x), "Bonn");
    }

    #[test]
    fn limits_names_and_categories() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT 'n' || (range % 5000) AS name, range % 5000 AS n
             FROM range(100000)",
        );
        let mut bars = spec(ChartKind::Bar, "name", Aggregate::Sum, Some("n"));
        let result = data(&state, &bars).unwrap();
        assert_eq!((result.points.len(), result.hidden_values), (30, 4970));
        assert_eq!(lines(&result)[0], "n4999: 99980");

        bars.category = Some("name".into());
        let result = data(&state, &bars).unwrap();
        assert_eq!(result.series.len(), 8);
        assert_eq!(result.series[7], Label::Other);
        let total: f64 = result.points.iter().flat_map(|p| p.values.iter().flatten()).sum();
        assert_eq!(total, (4970..5000).map(|n| 20.0 * n as f64).sum::<f64>());

        // A pie shows all rows, because its slices are parts of a whole.
        let result = data(&state, &spec(ChartKind::Pie, "name", Aggregate::Count, None)).unwrap();
        assert_eq!((result.points.len(), &result.points[7].x), (8, &Label::Other));
        assert_eq!(result.points.iter().map(|p| p.values[0].unwrap()).sum::<f64>(), 100_000.0);
    }

    #[test]
    fn groups_dates_and_fills_gaps() {
        let (state, _dir) = state(
            "CREATE TABLE t (day DATE, n INTEGER);
             INSERT INTO t VALUES ('2024-01-31', 1), ('2024-04-01', 2), ('2024-04-30', 4),
                 (NULL, 8), ('infinity', 16)",
        );
        let mut bars = spec(ChartKind::Bar, "day", Aggregate::Sum, Some("n"));
        let result = data(&state, &bars).unwrap();
        assert_eq!(result.axis, AxisKind::Time { grain: Grain::Week });
        assert_eq!(result.skipped_rows, 2);

        bars.grain = Some(Grain::Month);
        assert_eq!(
            lines(&data(&state, &bars).unwrap()),
            [
                "2024-01-01T00:00:00: 1",
                "2024-02-01T00:00:00: 0",
                "2024-03-01T00:00:00: 0",
                "2024-04-01T00:00:00: 6"
            ]
        );
        bars.aggregate = Aggregate::Average;
        assert_eq!(lines(&data(&state, &bars).unwrap())[1], "2024-02-01T00:00:00: -");
        bars.kind = ChartKind::Pie;
        bars.aggregate = Aggregate::Sum;
        assert_eq!(data(&state, &bars).unwrap().points.len(), 2);
    }

    #[test]
    fn a_wrong_date_does_not_cause_endless_points() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT TIMESTAMP '2024-01-01' + INTERVAL (range) HOUR AS at
             FROM range(1000);
             INSERT INTO t VALUES ('0001-01-01')",
        );
        let mut bars = spec(ChartKind::Bar, "at", Aggregate::Count, None);
        bars.grain = Some(Grain::Minute);
        let result = data(&state, &bars).unwrap();
        assert!(matches!(result.axis, AxisKind::Time { grain: Grain::Century }), "{result:?}");
        assert!(result.points.len() <= 200);
        assert_eq!(result.points.iter().map(|p| p.values[0].unwrap()).sum::<f64>(), 1_001.0);
    }

    #[test]
    fn groups_many_numbers_into_ranges() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT range / 1000 - 5 AS x, range % 3 AS few FROM range(10000)",
        );
        let result = data(&state, &spec(ChartKind::Bar, "x", Aggregate::Count, None)).unwrap();
        assert_eq!(result.axis, AxisKind::Ranges { step: 0.5 });
        assert_eq!(result.points.len(), 20);
        assert_eq!(lines(&result)[9..12], ["-0.5: 500", "0: 500", "0.5: 500"]);

        let result = data(&state, &spec(ChartKind::Bar, "few", Aggregate::Count, None)).unwrap();
        assert_eq!(result.axis, AxisKind::Numbers);
        assert_eq!(lines(&result), ["0: 3334", "1: 3333", "2: 3333"]);
    }

    #[test]
    fn slices_and_rings_can_be_below_zero() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT * FROM (VALUES ('a', 5), ('b', -9), ('c', 0), ('d', NULL)) v(x, y)",
        );
        let mut pie = spec(ChartKind::Pie, "x", Aggregate::Sum, Some("y"));
        let result = data(&state, &pie).unwrap();
        assert_eq!(lines(&result), ["b: -9", "a: 5"]);
        pie.aggregate = Aggregate::Average;
        assert!(matches!(data(&state, &pie), Err(AppError::Invalid(_))));

        // A ring of zero length is still a value, and rings do not have to add up to anything.
        pie.kind = ChartKind::Radial;
        let result = data(&state, &pie).unwrap();
        assert_eq!(lines(&result), ["b: -9", "a: 5", "c: 0"]);
    }

    #[test]
    fn rings_show_only_the_largest_values() {
        let (state, _dir) = state("CREATE TABLE t AS SELECT range % 20 AS n FROM range(100)");
        let result =
            data(&state, &spec(ChartKind::Radial, "n", Aggregate::Sum, Some("n"))).unwrap();
        assert_eq!((result.points.len(), result.hidden_values), (7, 13));
        assert_eq!((&*lines(&result)[0], &*lines(&result)[6]), ("19: 95", "13: 65"));
    }

    #[test]
    fn a_card_is_a_single_number() {
        let (state, _dir) = state(SHOP);
        let value = |aggregate, filters: &[Filter]| {
            let y = (aggregate != Aggregate::Count).then_some("value");
            let mut card = spec(ChartKind::Card, "", aggregate, y);
            card.filters = filters.to_vec();
            data(&state, &card).unwrap().points[0].values[0]
        };
        assert_eq!(value(Aggregate::Count, &[]), Some(8.0));
        assert_eq!(value(Aggregate::Sum, &[]), Some(33.0));
        assert_eq!(value(Aggregate::Average, &[]), Some(5.5));
        assert_eq!(value(Aggregate::Median, &[]), Some(3.0));
        let nowhere = [filter("place", Operator::Equals, "Bern")];
        assert_eq!(value(Aggregate::Count, &nowhere), Some(0.0));
        assert_eq!(value(Aggregate::Sum, &nowhere), Some(0.0));
        assert_eq!(value(Aggregate::Median, &nowhere), None);
        let bars = spec(ChartKind::Bar, "place", Aggregate::Median, Some("value"));
        assert!(matches!(data(&state, &bars), Err(AppError::Invalid(_))));
    }

    #[test]
    fn a_card_can_combine_periods_and_groups() {
        let (state, _dir) = state(
            "CREATE TABLE t (day DATE, shop VARCHAR, n DOUBLE);
             INSERT INTO t VALUES ('2024-12-31', 'Rome', 1000), ('2025-01-01', 'Rome', 1),
                 ('2025-01-31', 'Oslo', 3), ('2025-04-01', 'Rome', 8), (NULL, 'Oslo', 50),
                 ('2025-04-02', '', 100), ('2026-01-01', 'Oslo', 7000)",
        );
        let mut card = spec(ChartKind::Card, "day", Aggregate::Sum, Some("n"));
        card.grain = Some(Grain::Month);
        card.across = Some(Aggregate::Average);
        card.filters = vec![filter("day", Operator::During, "2025")];
        let read = |spec: &ChartSpec| {
            let result = data(&state, spec).unwrap();
            (result.points[0].values[0], result.skipped_rows)
        };
        // January 4, nothing in February and March, April 108.
        assert_eq!(read(&card), (Some(28.0), 0));
        card.across = Some(Aggregate::Median);
        assert_eq!(read(&card).0, Some(2.0));
        card.across = Some(Aggregate::Min);
        assert_eq!(read(&card).0, Some(0.0));
        // A month without rows has no average.
        card.aggregate = Aggregate::Average;
        assert_eq!(read(&card).0, Some(2.0));
        card.filters.clear();
        assert_eq!(read(&card), (Some(2.0), 1));
        card.filters = vec![filter("day", Operator::During, "1999-Q1|1998")];
        assert_eq!(read(&card), (None, 0));

        card = spec(ChartKind::Card, "shop", Aggregate::Count, None);
        card.across = Some(Aggregate::Average);
        assert_eq!(read(&card), (Some(3.0), 1));

        card = spec(ChartKind::Card, "day", Aggregate::Count, None);
        card.across = Some(Aggregate::Max);
        card.filters = vec![filter("shop", Operator::During, "2025")];
        assert!(matches!(data(&state, &card), Err(AppError::Invalid(_))));
    }

    #[test]
    fn a_matrix_has_rows_columns_and_totals() {
        let (state, _dir) = state(
            "CREATE TABLE t (day DATE, shop VARCHAR, n DOUBLE);
             INSERT INTO t VALUES ('2025-01-05', 'Rome', 1), ('2025-01-06', 'Rome', 3),
                 ('2025-03-01', 'Rome', -8), ('2025-03-02', 'Oslo', 100), ('2025-03-02', NULL, 5),
                 (NULL, 'Oslo', 50)",
        );
        let mut table = spec(ChartKind::Matrix, "shop", Aggregate::Sum, Some("n"));
        table.category = Some("day".into());
        table.category_grain = Some(Grain::Month);
        table.totals = true;
        let result = data(&state, &table).unwrap();
        assert_eq!(result.series_axis, AxisKind::Time { grain: Grain::Month });
        assert_eq!(result.series.iter().map(text).collect::<Vec<_>>()[2], "2025-03-01T00:00:00");
        assert_eq!(result.series_ends[2].as_deref(), Some("2025-04-01T00:00:00"));
        assert_eq!(lines(&result), ["Oslo: -, -, 100", "Rome: 4, -, -8", "(empty): -, -, 5"]);
        assert_eq!(result.skipped_rows, 1);
        let totals = result.totals.unwrap();
        assert_eq!(totals.points, [Some(100.0), Some(-4.0), Some(5.0)]);
        assert_eq!(totals.series, [Some(4.0), None, Some(97.0)]);
        assert_eq!(totals.all, Some(101.0));

        // Totals come from the rows, not from the other cells.
        table.aggregate = Aggregate::Median;
        assert_eq!(data(&state, &table).unwrap().totals.unwrap().all, Some(3.0));
        table.category = None;
        table.totals = false;
        let result = data(&state, &table).unwrap();
        assert_eq!((lines(&result)[0].as_str(), result.totals), ("Oslo: 75", None));
        table.filters = vec![filter("shop", Operator::Equals, "Bern")];
        table.totals = true;
        assert!(data(&state, &table).unwrap().points.is_empty());
    }

    #[test]
    fn a_matrix_can_split_its_rows() {
        let (state, _dir) = state(
            "CREATE TABLE t (day DATE, kind VARCHAR, part VARCHAR, n DOUBLE);
             INSERT INTO t VALUES ('2024-12-30', 'Food', 'Fish', 1), ('2025-01-06', 'Food', 'Bread', 3),
                 ('2025-03-01', 'Food', 'Fish', 8), ('2025-03-02', 'Rent', NULL, 100),
                 ('2025-03-03', 'Rent', 'Fish', 7), (NULL, 'Food', 'Bread', 50)",
        );
        let inner = |result: &ChartData| -> Vec<String> {
            let of = |point: &Point| {
                let parts = point.details.iter().map(|d| format!("{} {:?}", text(&d.x), d.values));
                format!("{}: {}", text(&point.x), parts.collect::<Vec<_>>().join(", "))
            };
            result.points.iter().map(of).collect()
        };
        let mut table = spec(ChartKind::Matrix, "kind", Aggregate::Sum, Some("n"));
        table.detail = Some("part".into());
        table.totals = true;
        let result = data(&state, &table).unwrap();
        assert_eq!(lines(&result), ["Food: 62", "Rent: 107"]);
        assert_eq!(
            inner(&result),
            [
                "Food: Bread [Some(53.0)], Fish [Some(9.0)]",
                "Rent: Fish [Some(7.0)], (empty) [Some(100.0)]"
            ]
        );
        let totals = result.totals.unwrap();
        assert_eq!(totals.details, [[Some(53.0), Some(9.0)], [Some(7.0), Some(100.0)]]);
        assert_eq!((totals.points, totals.all), (vec![Some(62.0), Some(107.0)], Some(169.0)));

        // Years with their months. A row without a date still counts for its group elsewhere.
        table.x = "day".into();
        table.grain = Some(Grain::Year);
        table.detail = Some("day".into());
        table.detail_grain = Some(Grain::Month);
        table.category = Some("kind".into());
        let result = data(&state, &table).unwrap();
        assert_eq!(
            inner(&result),
            [
                "2024-01-01T00:00:00: 2024-12-01T00:00:00 [Some(1.0), None]",
                "2025-01-01T00:00:00: 2025-01-01T00:00:00 [Some(3.0), None], \
                 2025-03-01T00:00:00 [Some(8.0), Some(107.0)]"
            ]
        );
        assert_eq!(result.points[1].details[1].end.as_deref(), Some("2025-04-01T00:00:00"));
        assert_eq!(result.detail_axis, AxisKind::Time { grain: Grain::Month });

        table.x = "kind".into();
        table.category = None;
        let result = data(&state, &table).unwrap();
        assert_eq!(lines(&result), ["Food: 62", "Rent: 107"]);
        assert_eq!(result.points[0].details[3].x, Label::Value { value: None });
    }

    #[test]
    fn a_matrix_keeps_the_largest_rows_below_each_row() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT 'g' || (range % 10) AS name, 'd' || range AS part, range AS n
             FROM range(20000)",
        );
        let mut table = spec(ChartKind::Matrix, "name", Aggregate::Sum, Some("n"));
        table.detail = Some("part".into());
        let result = data(&state, &table).unwrap();
        assert!(result.points.iter().all(|point| point.details.len() == 500));
        assert_eq!(result.hidden_details, 15_000);
        assert!(result.points[9].details.iter().any(|detail| text(&detail.x) == "d19999"));
    }

    #[test]
    fn a_matrix_keeps_the_largest_names() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT 'r' || (range % 3000) AS name, 'c' || (range % 75) AS part,
                 1 AS n FROM range(6000);
             INSERT INTO t VALUES ('r2999', 'c74', 9)",
        );
        let mut table = spec(ChartKind::Matrix, "name", Aggregate::Sum, Some("n"));
        table.category = Some("part".into());
        table.totals = true;
        let result = data(&state, &table).unwrap();
        assert_eq!((result.points.len(), result.hidden_values), (1000, 2000));
        assert_eq!((result.series.len(), &result.series[50]), (51, &Label::Other));
        assert!(result.points.iter().any(|point| text(&point.x) == "r2999"));
        let totals = result.totals.unwrap();
        assert_eq!(totals.series.iter().flatten().sum::<f64>(), 6009.0);
        assert_eq!(totals.all, Some(6009.0));
    }

    #[test]
    fn a_table_ends_with_summaries() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT range AS id, range * 2 AS n, 'x' AS name FROM range(1, 5)",
        );
        let mut table = spec(ChartKind::Table, "", Aggregate::Count, None);
        let column = |name: &str, summarized| ShownColumn { name: name.into(), summarized };
        table.columns = vec![column("name", false), column("n", true), column("id", false)];
        assert!(data(&state, &table).unwrap().points.is_empty());
        table.summaries = vec![Aggregate::Sum, Aggregate::Median, Aggregate::Max];
        let result = data(&state, &table).unwrap();
        assert_eq!(result.series.iter().map(text).collect::<Vec<_>>(), ["n"]);
        assert_eq!(lines(&result), ["sum: 20", "median: 5", "max: 8"]);

        table.columns = vec![column("name", true)];
        assert!(matches!(data(&state, &table), Err(AppError::Invalid(_))));
        table.columns = vec![column("gone", false)];
        assert!(matches!(data(&state, &table), Err(AppError::NotFound(_))));
    }

    #[test]
    fn explains_what_is_missing() {
        let (state, _dir) = state("CREATE TABLE t (a VARCHAR, n INTEGER)");
        let error = |spec: &ChartSpec| data(&state, spec).unwrap_err();
        let sum = |x, y| spec(ChartKind::Bar, x, Aggregate::Sum, y);
        assert!(matches!(error(&sum("gone", Some("n"))), AppError::NotFound(_)));
        assert!(matches!(error(&sum("a", Some("gone"))), AppError::NotFound(_)));
        assert!(matches!(error(&sum("a", Some("a"))), AppError::Invalid(_)));
        assert!(matches!(error(&sum("a", None)), AppError::Invalid(_)));
        let other = ChartSpec { table: "gone".into(), ..sum("a", Some("n")) };
        assert!(matches!(error(&other), AppError::NotFound(_)));
        for x in ["a", "n"] {
            assert!(data(&state, &sum(x, Some("n"))).unwrap().points.is_empty());
        }
    }

    fn filter(column: &str, operator: Operator, value: &str) -> Filter {
        let values = value.split('|').map(Into::into).collect();
        Filter { column: column.into(), operator, values }
    }

    #[test]
    fn uses_only_rows_that_fit_the_filters() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT DATE '2024-01-01' + range::INTEGER AS day, range AS n,
                 'Shop ' || (range % 3) AS shop FROM range(366)",
        );
        let mut bars = spec(ChartKind::Bar, "shop", Aggregate::Count, None);
        bars.filters = vec![
            filter("shop", Operator::Equals, "Shop 0|Shop 2"),
            filter("day", Operator::LessThan, "2024-01-06"),
        ];
        assert_eq!(lines(&data(&state, &bars).unwrap()), ["Shop 0: 2", "Shop 2: 1"]);

        // The axis covers only what is left as well.
        for (x, first, last) in
            [("day", "2024-03-01T00:00:00: 1", "2024-03-04T00:00:00: 1"), ("n", "60: 1", "63: 1")]
        {
            let mut line = spec(ChartKind::Line, x, Aggregate::Count, None);
            line.filters = vec![
                filter("n", Operator::GreaterThan, "59"),
                filter("n", Operator::LessThan, "64"),
            ];
            let lines = lines(&data(&state, &line).unwrap());
            assert_eq!((lines.len(), &*lines[0], &*lines[3]), (4, first, last));
        }

        bars.filters = vec![filter("n", Operator::GreaterThan, "999")];
        assert!(data(&state, &bars).unwrap().points.is_empty());
        bars.filters = vec![filter("gone", Operator::IsEmpty, "")];
        assert!(matches!(data(&state, &bars), Err(AppError::NotFound(_))));
    }

    #[test]
    fn filters_find_exactly_the_rows_of_a_point() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT range / 100 - 2 AS n,
                 TIMESTAMP '2023-12-30 22:30:00' + INTERVAL (range * 37) MINUTE AS at
             FROM range(1000);
             INSERT INTO t VALUES ('infinity', NULL), (NULL, 'infinity')",
        );
        for (x, grain) in [("n", None), ("at", None), ("at", Some(Grain::Week))] {
            let mut bars = spec(ChartKind::Bar, x, Aggregate::Count, None);
            bars.grain = grain;
            for point in data(&state, &bars).unwrap().points {
                let mut rows = spec(ChartKind::Pie, "n", Aggregate::Count, None);
                rows.filters = vec![
                    filter(x, Operator::AtLeast, text(&point.x)),
                    filter(x, Operator::LessThan, &point.end.unwrap()),
                ];
                let found = data(&state, &rows).unwrap().points;
                let found: f64 = found.iter().map(|point| point.values[0].unwrap()).sum();
                assert_eq!(Some(found), point.values[0], "{x} {:?}", point.x);
            }
        }
    }

    #[test]
    fn reads_linked_tables_and_shows_changes() {
        let (state, _dir) = state(
            "CREATE TABLE north (shop VARCHAR, cost INTEGER, day DATE);
             CREATE TABLE south (store VARCHAR, price DOUBLE, day VARCHAR);
             INSERT INTO north VALUES ('Oslo', 1, '2024-01-01');
             INSERT INTO south VALUES ('Rome', 2.5, '2024-02-01'), ('Oslo', 4, 'unknown')",
        );
        let column = |name: &str, kind, north: &str, south: &str| LinkedColumn {
            name: name.into(),
            kind,
            links: [("north", north), ("south", south)]
                .map(|(table, column)| ColumnLink { table: table.into(), column: column.into() })
                .into(),
        };
        let definition = LinkedTable {
            sources: vec!["north".into(), "south".into()],
            columns: vec![
                column("shop", None, "shop", "store"),
                column("value", None, "cost", "price"),
                column("day", Some(ColumnType::Date), "day", "day"),
            ],
        };
        linked::save(&state.db.writer(), "t", &definition).unwrap();

        let mut bars = spec(ChartKind::Bar, "shop", Aggregate::Sum, Some("value"));
        assert_eq!(lines(&data(&state, &bars).unwrap()), ["Oslo: 5", "Rome: 2.5"]);
        state.db.writer().execute_batch("INSERT INTO south VALUES ('Rome', 9, NULL)").unwrap();
        assert_eq!(lines(&data(&state, &bars).unwrap()), ["Rome: 11.5", "Oslo: 5"]);
        bars.filters = vec![filter("day", Operator::GreaterThan, "2024-01-15")];
        assert_eq!(lines(&data(&state, &bars).unwrap()), ["Rome: 2.5"]);

        let mut line = spec(ChartKind::Line, "day", Aggregate::Sum, Some("value"));
        line.grain = Some(Grain::Month);
        let result = data(&state, &line).unwrap();
        assert_eq!((result.points.len(), result.skipped_rows), (2, 2));
    }

    /// `cargo test --release -- --ignored --nocapture large`
    #[test]
    #[ignore = "measures speed"]
    fn large_table() {
        let (state, _dir) = state(
            "CREATE TABLE t AS SELECT range AS id, 'Shop ' || (hash(range) % 200) AS shop,
                 'Item ' || (hash(range + 1) % 1000000) AS item,
                 TIMESTAMP '2015-01-01' + INTERVAL (hash(range + 2) % 300000000) SECOND AS at,
                 (hash(range + 3) % 100000) / 100 AS price FROM range(10000000)",
        );
        let price = Some("price");
        for (kind, x, category) in [
            (ChartKind::Bar, "shop", None),
            (ChartKind::Bar, "shop", Some("item")),
            (ChartKind::Bar, "item", None),
            (ChartKind::Line, "at", None),
            (ChartKind::Line, "at", Some("shop")),
            (ChartKind::Line, "price", None),
            (ChartKind::Pie, "item", None),
        ] {
            let mut spec = spec(kind, x, Aggregate::Sum, price);
            spec.category = category.map(Into::into);
            let start = std::time::Instant::now();
            let points = data(&state, &spec).unwrap().points.len();
            println!("{kind:?} {x} {category:?}: {points} points in {:?}", start.elapsed());
        }
    }
}
