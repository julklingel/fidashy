//! The DAX functions that work on a single row. To add one, add it to `FUNCTIONS`.

use serde::Serialize;

use super::compiler::{Compiler, Value, common_number};
use super::parser::Expr;
use crate::core::columns::ColumnType::{self, Boolean, Date, Decimal, Integer, Text};
use crate::core::error::{AppError, AppResult};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Function {
    pub name: &'static str,
    pub group: Group,
    /// How it is used, with the columns `Text`, `Number` and `Date`.
    pub example: &'static str,
    pub description: &'static str,
    /// The least and the most arguments.
    #[serde(skip)]
    pub arguments: (usize, usize),
    #[serde(skip)]
    pub(super) build: fn(&Compiler, &[Expr]) -> AppResult<Value>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Conditions,
    Numbers,
    Text,
    Dates,
}

const ANY: usize = usize::MAX;
/// What `DATEDIFF` can count.
pub(super) const UNITS: [&str; 7] = ["SECOND", "MINUTE", "HOUR", "DAY", "MONTH", "QUARTER", "YEAR"];

pub const FUNCTIONS: &[Function] = &[
    Function {
        name: "IF",
        group: Group::Conditions,
        example: r#"IF([Text] = "OUT", [Number] * -1, [Number])"#,
        description: "One value if the condition is true, and another one if not.",
        arguments: (2, 3),
        build: |c, a| {
            let condition = c.condition(&a[0], "IF")?;
            let otherwise = a.get(2).map_or(Ok(Value::empty()), |value| c.value(value))?;
            choose(c, "IF", vec![(condition, c.value(&a[1])?)], otherwise)
        },
    },
    Function {
        name: "SWITCH",
        group: Group::Conditions,
        example: r#"SWITCH([Text], "OUT", -1, "IN", 1, 0)"#,
        description: "The value that belongs to the first match. The last one is for all others.",
        arguments: (3, ANY),
        build: |c, a| {
            let value = c.value(&a[0])?;
            let (pairs, rest) = a[1..].as_chunks::<2>();
            let otherwise = rest.first().map_or(Ok(Value::empty()), |last| c.value(last))?;
            let cases = pairs
                .iter()
                .map(|[key, result]| Ok((c.equal(&value, &c.value(key)?)?, c.value(result)?)))
                .collect::<AppResult<_>>()?;
            choose(c, "SWITCH", cases, otherwise)
        },
    },
    Function {
        name: "AND",
        group: Group::Conditions,
        example: "AND([Number] > 0, [Number] < 100)",
        description: "Whether both conditions are true. The same as &&.",
        arguments: (2, 2),
        build: |c, a| c.all_conditions(a.iter(), "AND", " AND "),
    },
    Function {
        name: "OR",
        group: Group::Conditions,
        example: r#"OR([Text] = "OUT", [Text] = "FEE")"#,
        description: "Whether one of two conditions is true. The same as ||.",
        arguments: (2, 2),
        build: |c, a| c.all_conditions(a.iter(), "OR", " OR "),
    },
    Function {
        name: "ISBLANK",
        group: Group::Conditions,
        example: "ISBLANK([Text])",
        description: "Whether there is no value.",
        arguments: (1, 1),
        build: |c, a| Ok(Value::filled(format!("({} IS NULL)", c.value(&a[0])?.sql), Boolean)),
    },
    Function {
        name: "BLANK",
        group: Group::Conditions,
        example: "IF([Number] > 0, [Number], BLANK())",
        description: "An empty value.",
        arguments: (0, 0),
        build: |_, _| Ok(Value::empty()),
    },
    Function {
        name: "COALESCE",
        group: Group::Conditions,
        example: "COALESCE([Number], 0)",
        description: "The first value that is not empty.",
        arguments: (2, ANY),
        build: |c, a| {
            let values = a.iter().map(|value| c.value(value)).collect::<AppResult<Vec<_>>>()?;
            let (sql, kind) = c.alternatives(&values, "COALESCE")?;
            let is_never_empty = values.iter().any(|value| value.is_never_empty);
            Ok(Value { sql: format!("coalesce({})", sql.join(", ")), kind, is_never_empty })
        },
    },
    Function {
        name: "ABS",
        group: Group::Numbers,
        example: "ABS([Number])",
        description: "The number without its sign.",
        arguments: (1, 1),
        build: |c, a| {
            let number = c.number(&a[0], "ABS")?;
            Ok(Value { sql: format!("abs({})", number.sql), ..number })
        },
    },
    Function {
        name: "SIGN",
        group: Group::Numbers,
        example: "SIGN([Number])",
        description: "1 for positive numbers, -1 for negative ones, and 0 for zero.",
        arguments: (1, 1),
        build: |c, a| Ok(convert(format!("sign({})", c.number(&a[0], "SIGN")?.sql), Integer)),
    },
    Function {
        name: "ROUND",
        group: Group::Numbers,
        example: "ROUND([Number], 2)",
        description: "Rounds to a number of decimal places.",
        arguments: (2, 2),
        build: |c, a| {
            let number = c.number(&a[0], "ROUND")?.of(Decimal);
            let places = small(c, &a[1], "ROUND")?;
            // A result such as 2.975 is stored as a tiny bit less, and would be rounded down. Power
            // BI rounds it up. Large numbers have no digits left for this correction.
            let correction = format!(
                "CASE WHEN abs({number}) < 1e12 / pow(10, {places}) THEN 1 + 1e-15 ELSE 1 END"
            );
            Ok(Value::new(format!("round({number} * {correction}, {places})"), Decimal))
        },
    },
    Function {
        name: "INT",
        group: Group::Numbers,
        example: "INT([Number])",
        description: "Rounds down to a whole number.",
        arguments: (1, 1),
        build: |c, a| {
            Ok(convert(format!("floor({})", c.number(&a[0], "INT")?.of(Decimal)), Integer))
        },
    },
    Function {
        name: "DIVIDE",
        group: Group::Numbers,
        example: "DIVIDE([Number], 100, 0)",
        description: "Divides. The third value is the result when dividing by zero.",
        arguments: (2, 3),
        build: |c, a| {
            let (number, by) =
                (c.number(&a[0], "DIVIDE")?.of(Decimal), c.number(&a[1], "DIVIDE")?.of(Decimal));
            let otherwise = match a.get(2) {
                Some(value) => c.number(value, "DIVIDE")?.of(Decimal),
                None => "NULL".into(),
            };
            Ok(Value::new(
                format!(
                    "CASE WHEN coalesce({by}, 0) = 0 THEN {otherwise} ELSE {number} / {by} END"
                ),
                Decimal,
            ))
        },
    },
    Function {
        name: "MOD",
        group: Group::Numbers,
        example: "MOD([Number], 7)",
        description: "What is left after dividing. It has the sign of the second number.",
        arguments: (2, 2),
        build: |c, a| {
            let values = [c.number(&a[0], "MOD")?, c.number(&a[1], "MOD")?];
            let kind = common_number(&values);
            let (number, by) = (values[0].of(kind), format!("nullif({}, 0)", values[1].of(kind)));
            Ok(Value::new(format!("((({number} % {by}) + {by}) % {by})"), kind))
        },
    },
    Function {
        name: "POWER",
        group: Group::Numbers,
        example: "POWER([Number], 2)",
        description: "Raises a number to a power. The same as ^.",
        arguments: (2, 2),
        build: |c, a| {
            let (base, exponent) =
                (c.number(&a[0], "POWER")?.of(Decimal), c.number(&a[1], "POWER")?.of(Decimal));
            Ok(Value::new(format!("pow({base}, {exponent})"), Decimal))
        },
    },
    Function {
        name: "SQRT",
        group: Group::Numbers,
        example: "SQRT(ABS([Number]))",
        description: "The square root.",
        arguments: (1, 1),
        build: |c, a| {
            Ok(Value::new(format!("sqrt({})", c.number(&a[0], "SQRT")?.of(Decimal)), Decimal))
        },
    },
    Function {
        name: "VALUE",
        group: Group::Numbers,
        example: "VALUE([Text])",
        description: "Reads text as a number, such as 1234.56. Other text gives an empty value.",
        arguments: (1, 1),
        build: |c, a| {
            let value = c.value(&a[0])?;
            if value.is_number() {
                return c.number(&a[0], "VALUE");
            }
            Ok(Value::new(format!("TRY_CAST({} AS DOUBLE)", c.text(&a[0])?.sql), Decimal))
        },
    },
    Function {
        name: "CONCATENATE",
        group: Group::Text,
        example: "CONCATENATE([Text], [Number])",
        description: "Joins two texts. & joins any number of them.",
        arguments: (2, 2),
        build: |c, a| {
            let (first, second) = (c.text(&a[0])?.sql, c.text(&a[1])?.sql);
            Ok(Value::filled(format!("concat({first}, {second})"), Text))
        },
    },
    Function {
        name: "CONTAINSSTRING",
        group: Group::Text,
        example: r#"CONTAINSSTRING([Text], "refund")"#,
        description: "Whether a text is part of another one, in upper or lower case.",
        arguments: (2, 2),
        build: |c, a| {
            let (text, part) = (c.text(&a[0])?.sql, c.text(&a[1])?.sql);
            Ok(Value::filled(
                format!("contains(lower(coalesce({text}, '')), lower(coalesce({part}, '')))"),
                Boolean,
            ))
        },
    },
    Function {
        name: "SUBSTITUTE",
        group: Group::Text,
        example: r#"SUBSTITUTE([Text], ",", ".")"#,
        description: "Replaces a part of a text everywhere.",
        arguments: (3, 3),
        build: |c, a| {
            let [text, old, new] = [c.text(&a[0])?.sql, c.text(&a[1])?.sql, c.text(&a[2])?.sql];
            Ok(Value::new(
                format!("replace({text}, coalesce({old}, ''), coalesce({new}, ''))"),
                Text,
            ))
        },
    },
    Function {
        name: "LEFT",
        group: Group::Text,
        example: "LEFT([Text], 3)",
        description: "The first characters.",
        arguments: (1, 2),
        build: |c, a| {
            let text = c.text(&a[0])?.sql;
            Ok(Value::new(format!("left({text}, {})", length(c, a.get(1), "LEFT")?), Text))
        },
    },
    Function {
        name: "RIGHT",
        group: Group::Text,
        example: "RIGHT([Text], 3)",
        description: "The last characters.",
        arguments: (1, 2),
        build: |c, a| {
            let text = c.text(&a[0])?.sql;
            Ok(Value::new(format!("right({text}, {})", length(c, a.get(1), "RIGHT")?), Text))
        },
    },
    Function {
        name: "MID",
        group: Group::Text,
        example: "MID([Text], 2, 3)",
        description: "Characters from the middle: where they start, and how many.",
        arguments: (3, 3),
        build: |c, a| {
            let (text, start) = (c.text(&a[0])?.sql, length(c, a.get(1), "MID")?);
            let length = length(c, a.get(2), "MID")?;
            Ok(Value::new(format!("substring({text}, greatest({start}, 1), {length})"), Text))
        },
    },
    Function {
        name: "LEN",
        group: Group::Text,
        example: "LEN([Text])",
        description: "The number of characters.",
        arguments: (1, 1),
        build: |c, a| {
            Ok(Value::filled(format!("length(coalesce({}, ''))", c.text(&a[0])?.sql), Integer))
        },
    },
    Function {
        name: "UPPER",
        group: Group::Text,
        example: "UPPER([Text])",
        description: "The text in upper case.",
        arguments: (1, 1),
        build: |c, a| Ok(Value::new(format!("upper({})", c.text(&a[0])?.sql), Text)),
    },
    Function {
        name: "LOWER",
        group: Group::Text,
        example: "LOWER([Text])",
        description: "The text in lower case.",
        arguments: (1, 1),
        build: |c, a| Ok(Value::new(format!("lower({})", c.text(&a[0])?.sql), Text)),
    },
    Function {
        name: "TRIM",
        group: Group::Text,
        example: "TRIM([Text])",
        description: "The text without extra spaces.",
        arguments: (1, 1),
        build: |c, a| {
            let text = c.text(&a[0])?.sql;
            Ok(Value::new(format!("regexp_replace(trim({text}), ' +', ' ', 'g')"), Text))
        },
    },
    Function {
        name: "YEAR",
        group: Group::Dates,
        example: "YEAR([Date])",
        description: "The year of a date.",
        arguments: (1, 1),
        build: |c, a| date_part(c, a, "YEAR"),
    },
    Function {
        name: "QUARTER",
        group: Group::Dates,
        example: "QUARTER([Date])",
        description: "The quarter of a date, from 1 to 4.",
        arguments: (1, 1),
        build: |c, a| date_part(c, a, "QUARTER"),
    },
    Function {
        name: "MONTH",
        group: Group::Dates,
        example: "MONTH([Date])",
        description: "The month of a date, from 1 to 12.",
        arguments: (1, 1),
        build: |c, a| date_part(c, a, "MONTH"),
    },
    Function {
        name: "DAY",
        group: Group::Dates,
        example: "DAY([Date])",
        description: "The day of the month.",
        arguments: (1, 1),
        build: |c, a| date_part(c, a, "DAY"),
    },
    Function {
        name: "WEEKDAY",
        group: Group::Dates,
        example: "WEEKDAY([Date], 2)",
        description: "The day of the week. With 2, Monday is 1 and Sunday is 7. With 1, Sunday is 1.",
        arguments: (1, 2),
        build: |c, a| {
            let date = c.date(&a[0], "WEEKDAY")?.sql;
            let sql = match a.get(1) {
                None | Some(Expr::Integer(1)) => format!("(dayofweek({date}) + 1)"),
                Some(Expr::Integer(2)) => format!("isodow({date})"),
                Some(Expr::Integer(3)) => format!("(isodow({date}) - 1)"),
                Some(_) => {
                    return Err(AppError::invalid("The second value of WEEKDAY can be 1, 2 or 3."));
                }
            };
            Ok(Value::new(sql, Integer))
        },
    },
    Function {
        name: "DATE",
        group: Group::Dates,
        example: "DATE(YEAR([Date]), MONTH([Date]), 1)",
        description: "A date from its year, month and day. Month 13 is January of the next year.",
        arguments: (3, 3),
        build: |c, a| {
            let year = small(c, &a[0], "DATE")?;
            let (month, day) = (small(c, &a[1], "DATE")?, small(c, &a[2], "DATE")?);
            Ok(convert(
                format!("(make_date({year}, 1, 1) + to_months({month} - 1) + to_days({day} - 1))"),
                Date,
            ))
        },
    },
    Function {
        name: "DATEDIFF",
        group: Group::Dates,
        example: "DATEDIFF([Date], DATE(2024, 12, 31), DAY)",
        description: "The time between two dates in SECOND, MINUTE, HOUR, DAY, MONTH, QUARTER or YEAR.",
        arguments: (3, 3),
        build: |c, a| {
            let unit = match &a[2] {
                Expr::Name(name) => UNITS.iter().find(|unit| unit.eq_ignore_ascii_case(name)),
                _ => None,
            };
            let unit = unit.ok_or_else(|| {
                AppError::Invalid(format!("DATEDIFF ends with one of {}.", UNITS.join(", ")))
            })?;
            let (from, to) = (c.date(&a[0], "DATEDIFF")?, c.date(&a[1], "DATEDIFF")?);
            let (from, to) = (from.of(ColumnType::Timestamp), to.of(ColumnType::Timestamp));
            Ok(Value::new(format!("date_diff('{unit}', {from}, {to})"), Integer))
        },
    },
];

fn convert(sql: String, kind: ColumnType) -> Value {
    Value::new(format!("CAST({sql} AS {})", kind.to_sql()), kind)
}

/// The value of the first condition that is true.
fn choose(
    compiler: &Compiler,
    user: &str,
    cases: Vec<(String, Value)>,
    otherwise: Value,
) -> AppResult<Value> {
    let (conditions, mut values): (Vec<_>, Vec<_>) = cases.into_iter().unzip();
    values.push(otherwise);
    let (mut results, kind) = compiler.alternatives(&values, user)?;
    let otherwise = results.pop().unwrap_or_default();
    let cases: String = conditions
        .iter()
        .zip(&results)
        .map(|(condition, result)| format!("WHEN {condition} THEN {result} "))
        .collect();
    Ok(Value {
        sql: format!("CASE {cases}ELSE {otherwise} END"),
        kind,
        is_never_empty: values.iter().all(|value| value.is_never_empty),
    })
}

/// A number for one of the arguments where DuckDB wants a small one.
fn small(compiler: &Compiler, expression: &Expr, user: &str) -> AppResult<String> {
    Ok(format!("CAST({} AS INTEGER)", compiler.number(expression, user)?.sql))
}

/// How many characters. DuckDB counts from the other end if it is negative.
fn length(compiler: &Compiler, count: Option<&Expr>, user: &str) -> AppResult<String> {
    Ok(match count {
        None => "1".into(),
        Some(count) => format!("greatest({}, 0)", small(compiler, count, user)?),
    })
}

fn date_part(compiler: &Compiler, arguments: &[Expr], name: &str) -> AppResult<Value> {
    let date = compiler.date(&arguments[0], name)?.sql;
    Ok(Value::new(format!("{}({date})", name.to_lowercase()), Integer))
}
