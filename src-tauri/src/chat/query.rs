//! Turns an action into one query. Only the columns that it names are read, and only a few numbers
//! or rows leave DuckDB.

use std::time::Instant;

use duckdb::Connection;

use super::action::{Comparison, Condition, Order, Time};
use super::model::{Group, Money, Outcome, Rows, Sort, Source, Values};
use super::profile::Profile;
use crate::core::charts::{Aggregate, Grain};
use crate::core::database::{TableColumn, literal, quote};
use crate::core::error::AppResult;
use crate::core::filters::{self, Filter, Operator};

/// More groups do not fit next to the conversation. Their number is told.
const MAX_GROUPS: usize = 12;
/// Periods are shown in order, so a few more are still easy to read.
const MAX_PERIODS: usize = 36;
const MAX_COLUMNS: usize = 6;
const SUGGESTIONS: usize = 3;
/// How similar a name has to be to be suggested, from 0 to 1.
const SIMILAR: f64 = 0.8;

pub struct Calculation<'a> {
    pub measure: Aggregate,
    pub of: Option<&'a str>,
    pub money: Money,
    pub per: Option<&'a str>,
    pub order: Order,
}

/// Runs queries about one table.
pub struct Queries<'a> {
    pub connection: &'a Connection,
    pub profile: &'a Profile,
}

impl Queries<'_> {
    pub fn calculate(
        &self,
        calculation: &Calculation,
        mut filters: Vec<Filter>,
    ) -> AppResult<Outcome> {
        let &Calculation { measure, per, order, .. } = calculation;
        let of = calculation.of.filter(|_| measure != Aggregate::Count);
        let money = self.limit_money(of, calculation.money, &mut filters);
        // Without groups, the highest value is a row that can be shown.
        if let (Aggregate::Max | Aggregate::Min, Some(of), None) = (measure, of, per) {
            let sort = if measure == Aggregate::Max { Sort::Highest } else { Sort::Lowest };
            return self.list(sort, Some(of), money, 5, filters);
        }
        let grouping =
            per.and_then(|per| self.profile.groupings().into_iter().find(|(name, ..)| name == per));
        // With payments in both directions, the highest one is the one furthest from zero.
        let is_mixed = money == Money::Both
            && of.and_then(|of| self.profile.column(of)).is_some_and(|column| column.is_signed);
        let value = match of {
            Some(of) if is_mixed && matches!(measure, Aggregate::Max | Aggregate::Min) => {
                let name = quote(of);
                format!("CAST({}_by({name}, abs({name})) AS DOUBLE)", function(measure))
            }
            Some(of) => {
                let name = quote(of);
                // Spending is told as a positive number.
                let amount = if money == Money::Paid { format!("-{name}") } else { name };
                format!("CAST({}({amount}) AS DOUBLE)", function(measure))
            }
            None => "CAST(count(*) AS DOUBLE)".into(),
        };
        let from = self.from(&filters)?;
        let sql = match &grouping {
            None => format!("SELECT NULL, {value}, 1\n{from}"),
            Some((_, column, grain)) => {
                let (label, sorted) = match grain {
                    Some(grain) => (
                        format!(
                            "strftime(date_trunc('{}', {}), '%Y-%m-%dT%H:%M:%S')",
                            unit(*grain),
                            quote(column)
                        ),
                        "1 DESC".to_string(),
                    ),
                    None => (
                        format!("CAST({} AS VARCHAR)", quote(column)),
                        format!(
                            "{} {} NULLS LAST, 1",
                            if is_mixed { format!("abs({value})") } else { "2".into() },
                            if order == Order::Highest { "DESC" } else { "ASC" }
                        ),
                    ),
                };
                let limit = if grain.is_some() { MAX_PERIODS } else { MAX_GROUPS };
                format!(
                    "SELECT {label}, {value}, count(*) OVER ()\n{from}\nGROUP BY 1\nORDER BY {sorted}\nLIMIT {limit}"
                )
            }
        };
        let start = Instant::now();
        let mut total = 0;
        let mut groups = self
            .connection
            .prepare(&sql)?
            .query_map([], |row| {
                total = row.get::<_, u64>(2)?;
                Ok(Group { label: row.get(0)?, value: row.get(1)? })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let source = source(filters, sql, start);
        let grain = grouping.as_ref().and_then(|(.., grain)| *grain);
        if grain.is_some() {
            groups.reverse();
        }
        Ok(Outcome::Values(Values {
            aggregate: measure,
            column: of.map(String::from),
            money,
            per: grouping.map(|(_, column, _)| column.to_string()),
            grain,
            lowest_first: order == Order::Lowest,
            hidden: total.saturating_sub(groups.len() as u64),
            groups,
            source,
        }))
    }

    pub fn list(
        &self,
        sort: Sort,
        of: Option<&str>,
        money: Money,
        count: usize,
        mut filters: Vec<Filter>,
    ) -> AppResult<Outcome> {
        let by_time = matches!(sort, Sort::Newest | Sort::Oldest);
        let money = self.limit_money(of, money, &mut filters);
        let column = if by_time { self.profile.dates.as_deref() } else { of };
        let Some(column) = column.or_else(|| self.profile.dates.as_deref()) else {
            return Ok(Outcome::Text { text: "The table has nothing to sort its rows by.".into() });
        };
        let name = quote(column);
        let key = match self.profile.column(column) {
            Some(column) if column.is_signed && money != Money::Received && !by_time => {
                // The highest payment is the one furthest below zero.
                format!("abs({name})")
            }
            _ => name,
        };
        let direction = if matches!(sort, Sort::Highest | Sort::Newest) { "DESC" } else { "ASC" };
        // What the question is about comes first.
        let mut names: Vec<&str> = vec![column];
        names.extend(self.profile.dates.as_deref());
        names.extend(filters.iter().map(|filter| filter.column.as_str()));
        names.extend(
            self.profile.columns.iter().filter(|column| column.is_text()).map(|c| c.name()),
        );
        let mut shown: Vec<String> = Vec::new();
        for name in names {
            if shown.len() < MAX_COLUMNS && !shown.iter().any(|other| other == name) {
                shown.push(name.into());
            }
        }
        let selection: Vec<_> =
            shown.iter().map(|name| format!("CAST({} AS VARCHAR)", quote(name))).collect();
        let sql = format!(
            "SELECT {}\n{}\nORDER BY {key} {direction} NULLS LAST\nLIMIT {count}",
            selection.join(", "),
            self.from(&filters)?
        );
        let start = Instant::now();
        let rows = self
            .connection
            .prepare(&sql)?
            .query_map([], |row| (0..shown.len()).map(|index| row.get(index)).collect())?
            .collect::<Result<_, _>>()?;
        let source = source(filters, sql, start);
        Ok(Outcome::Rows(Rows { column: column.into(), sort, columns: shown, rows, source }))
    }

    /// The conditions as filters, or what to tell the user if a value does not exist.
    pub fn filters(
        &self,
        time: Option<&Time>,
        conditions: &[Condition],
    ) -> AppResult<Result<Vec<Filter>, Outcome>> {
        let mut result = Vec::new();
        let period = time.and_then(|time| time.period.clone());
        if let (Some(period), Some(dates)) = (period, &self.profile.dates) {
            result.push(filter(dates, Operator::During, vec![period]));
        }
        for Condition { column, is, value, .. } in conditions {
            let Some(known) = self.profile.column(column) else { continue };
            let is_searched = known.is_text() && known.values.is_none();
            let mut values = vec![value.clone()];
            let operator = match is {
                Comparison::Equals => Operator::Equals,
                Comparison::Contains => Operator::Contains,
                Comparison::Not => Operator::NotEquals,
                Comparison::MoreThan => Operator::GreaterThan,
                Comparison::LessThan => Operator::LessThan,
                Comparison::Empty => Operator::IsEmpty,
            };
            if operator == Operator::IsEmpty {
                values.clear();
            } else if is_searched {
                let value = value.trim();
                values = vec![value.to_string()];
                let found = self.containing(column, value)?;
                if found.is_empty() {
                    let suggestions = self.similar(column, value)?;
                    let (column, value) = (column.clone(), value.to_string());
                    return Ok(Err(Outcome::Unknown { column, value, suggestions }));
                }
                // There is no filter for “does not contain”.
                if *is == Comparison::Not {
                    values = found;
                }
            }
            result.push(filter(column, operator, values));
        }
        // “Berlin and Munich” means rows of either.
        Ok(Ok(filters::join_alternatives(result)))
    }

    fn containing(&self, column: &str, value: &str) -> AppResult<Vec<String>> {
        let name = quote(column);
        let condition = format!("contains(lower({name}), lower({}))", literal(value));
        self.texts(&format!(
            "SELECT DISTINCT {name} FROM main.{} WHERE {condition} LIMIT 100",
            quote(&self.profile.table)
        ))
    }

    /// Names that the user may have meant, such as “Bofrost GmbH” for “bofrsot”.
    fn similar(&self, column: &str, value: &str) -> AppResult<Vec<String>> {
        let name = quote(column);
        let value = literal(&value.to_lowercase());
        // The first word is often all that people remember of a name.
        let score = format!(
            "greatest(jaro_winkler_similarity(lower({name}), {value}),
                 jaro_winkler_similarity(split_part(lower({name}), ' ', 1), {value}))"
        );
        self.texts(&format!(
            "SELECT {name} FROM main.{} WHERE {name} IS NOT NULL
             GROUP BY 1 HAVING {score} >= {SIMILAR} ORDER BY {score} DESC, 1 LIMIT {SUGGESTIONS}",
            quote(&self.profile.table)
        ))
    }

    fn texts(&self, sql: &str) -> AppResult<Vec<String>> {
        Ok(self
            .connection
            .prepare(sql)?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// Leaves only the amounts that count. Returns `Both` if the column has no payments.
    fn limit_money(&self, of: Option<&str>, money: Money, filters: &mut Vec<Filter>) -> Money {
        let mut signed = self.profile.numbers().filter(|column| column.is_signed);
        let column = match of {
            Some(of) => signed.find(|column| column.name() == of),
            // “How many payments” is about the only column that has some.
            None => signed.next().filter(|_| signed.next().is_none()),
        };
        let (Some(column), Some(operator)) = (
            column,
            match money {
                Money::Paid => Some(Operator::LessThan),
                Money::Received => Some(Operator::GreaterThan),
                Money::Both => None,
            },
        ) else {
            return Money::Both;
        };
        let limit = filter(column.name(), operator, vec!["0".into()]);
        if !filters.contains(&limit) {
            filters.push(limit);
        }
        money
    }

    fn from(&self, filters: &[Filter]) -> AppResult<String> {
        let columns: Vec<TableColumn> =
            self.profile.columns.iter().map(|column| column.column.clone()).collect();
        let condition = filters::condition(&columns, filters)?;
        Ok(format!(
            "FROM main.{}{}",
            quote(&self.profile.table),
            condition.map_or(String::new(), |condition| format!("\nWHERE {condition}"))
        ))
    }
}

fn filter(column: &str, operator: Operator, values: Vec<String>) -> Filter {
    Filter { column: column.into(), operator, values }
}

fn source(filters: Vec<Filter>, sql: String, start: Instant) -> Source {
    Source { filters, sql, milliseconds: start.elapsed().as_secs_f64() * 1000.0 }
}

fn function(aggregate: Aggregate) -> &'static str {
    match aggregate {
        Aggregate::Count => "count",
        Aggregate::Sum => "sum",
        Aggregate::Average => "avg",
        Aggregate::Median => "median",
        Aggregate::Min => "min",
        Aggregate::Max => "max",
    }
}

fn unit(grain: Grain) -> &'static str {
    match grain {
        Grain::Quarter => "quarter",
        Grain::Month => "month",
        Grain::Week => "week",
        Grain::Day => "day",
        _ => "year",
    }
}
