//! Turns a parsed formula into SQL and works out its type.

use super::functions::FUNCTIONS;
use super::parser::{Expr, Operator};
use super::{Compiled, find_column, too_long};
use crate::core::columns::ColumnType;
use crate::core::convert::{Format, convert};
use crate::core::database::{TableColumn, literal};
use crate::core::error::{AppError, AppResult};

/// Some functions repeat their arguments, so nesting them makes the SQL grow quickly.
const MAX_SQL_LENGTH: usize = 200_000;

pub fn compile(expression: &Expr, columns: &[TableColumn]) -> AppResult<Compiled> {
    let value = Compiler { columns }.value(expression)?;
    let kind = value.kind.unwrap_or(ColumnType::Text);
    let sql = value.of(kind);
    // Infinite numbers are of no use, and neither is `NaN`.
    let sql = match kind {
        ColumnType::Decimal => format!("CASE WHEN isfinite({sql}) THEN {sql} END"),
        _ => sql,
    };
    Ok(Compiled { sql: format!("TRY({sql})"), kind })
}

/// The SQL for a part of a formula.
#[derive(Debug, Clone)]
pub struct Value {
    pub sql: String,
    /// Missing if the value is always empty and fits every type.
    pub kind: Option<ColumnType>,
    pub is_never_empty: bool,
}

impl Value {
    pub fn new(sql: String, kind: ColumnType) -> Self {
        Self { sql, kind: Some(kind), is_never_empty: false }
    }

    pub fn filled(sql: String, kind: ColumnType) -> Self {
        Self { sql, kind: Some(kind), is_never_empty: true }
    }

    pub fn empty() -> Self {
        Self { sql: "NULL".into(), kind: None, is_never_empty: false }
    }

    /// The value as another type, which has to be able to hold it.
    pub fn of(&self, kind: ColumnType) -> String {
        if self.kind == Some(kind) {
            return self.sql.clone();
        }
        format!("CAST({} AS {})", self.sql, kind.to_sql())
    }

    /// Like `of`, but with what an empty value stands for in calculations and comparisons.
    fn filled_of(&self, kind: ColumnType) -> String {
        let sql = self.of(kind);
        if self.is_never_empty {
            return sql;
        }
        let empty = match kind {
            ColumnType::Text => "''",
            ColumnType::Integer | ColumnType::Decimal => "0",
            ColumnType::Boolean => "false",
            ColumnType::Date => "DATE '1899-12-30'",
            ColumnType::Timestamp => "TIMESTAMP '1899-12-30'",
        };
        format!("coalesce({sql}, {empty})")
    }

    pub fn is_number(&self) -> bool {
        matches!(self.kind, None | Some(ColumnType::Integer | ColumnType::Decimal))
    }
}

pub struct Compiler<'a> {
    columns: &'a [TableColumn],
}

impl Compiler<'_> {
    pub fn value(&self, expression: &Expr) -> AppResult<Value> {
        let value = match expression {
            Expr::Integer(number) => Value::filled(number.to_string(), ColumnType::Integer),
            // With an exponent, DuckDB reads it as a floating point number.
            Expr::Decimal(number) => Value::filled(format!("{number:e}"), ColumnType::Decimal),
            Expr::Text(text) => Value::filled(literal(text), ColumnType::Text),
            Expr::Boolean(value) => Value::filled(value.to_string(), ColumnType::Boolean),
            Expr::Column(name) => self.column(name)?,
            Expr::Name(name) => {
                return Err(AppError::Invalid(format!(
                    "“{name}” is not known. Write columns in brackets, such as [{name}], and text in quotation marks."
                )));
            }
            Expr::Negative(inner) => {
                let number = self.number(inner, "“-”")?;
                Value { sql: format!("(-{})", number.sql), ..number }
            }
            Expr::Not(inner) => Value::filled(
                format!("(NOT {})", self.condition(inner, "NOT")?),
                ColumnType::Boolean,
            ),
            Expr::Chain(first, rest) => self.chain(first, rest)?,
            Expr::OneOf(value, options) => self.one_of(value, options)?,
            Expr::Call(name, arguments) => self.call(name, arguments)?,
        };
        if value.sql.len() > MAX_SQL_LENGTH {
            return Err(too_long());
        }
        Ok(value)
    }

    fn column(&self, name: &str) -> AppResult<Value> {
        let column = find_column(self.columns, name)
            .ok_or_else(|| AppError::Invalid(format!("The table has no column “{name}”.")))?;
        // Types of other programs, such as DECIMAL, become one of those that formulas know.
        Ok(Value::new(convert(column, column.kind, Format::Standard), column.kind))
    }

    fn call(&self, name: &str, arguments: &[Expr]) -> AppResult<Value> {
        let function =
            FUNCTIONS.iter().find(|function| function.name == name).ok_or_else(|| {
                AppError::Invalid(format!(
                    "The function {name} does not exist here. See the list for all that do."
                ))
            })?;
        let (least, most) = function.arguments;
        if arguments.len() < least || arguments.len() > most {
            return Err(AppError::Invalid(format!(
                "{name} has the wrong number of values. Write it like {}.",
                function.example
            )));
        }
        (function.build)(self, arguments)
    }

    fn chain(&self, first: &Expr, rest: &[(Operator, Expr)]) -> AppResult<Value> {
        // All operators in a chain have the same rank.
        match rest[0].0 {
            Operator::Or | Operator::And => {
                let (name, sql) = match rest[0].0 {
                    Operator::Or => ("“||”", " OR "),
                    _ => ("“&&”", " AND "),
                };
                let parts = std::iter::once(first).chain(rest.iter().map(|(_, value)| value));
                self.all_conditions(parts, name, sql)
            }
            Operator::Join => {
                let parts = std::iter::once(first)
                    .chain(rest.iter().map(|(_, value)| value))
                    .map(|part| self.text(part).map(|text| text.sql))
                    .collect::<AppResult<Vec<_>>>()?;
                // Skips empty values.
                Ok(Value::filled(format!("concat({})", parts.join(", ")), ColumnType::Text))
            }
            Operator::Add | Operator::Subtract => self.sum(first, rest),
            Operator::Multiply | Operator::Divide | Operator::Power => {
                let mut result = self.number(first, symbol(rest[0].0))?;
                for (operator, value) in rest {
                    result = calculate(&result, *operator, &self.number(value, symbol(*operator))?);
                }
                Ok(result)
            }
            _ => {
                let mut result = self.value(first)?;
                for (operator, value) in rest {
                    result = self.compare(&result, *operator, &self.value(value)?)?;
                }
                Ok(result)
            }
        }
    }

    pub fn all_conditions<'e>(
        &self,
        parts: impl Iterator<Item = &'e Expr>,
        name: &str,
        operator: &str,
    ) -> AppResult<Value> {
        let parts = parts.map(|part| self.condition(part, name)).collect::<AppResult<Vec<_>>>()?;
        Ok(Value::filled(format!("({})", parts.join(operator)), ColumnType::Boolean))
    }

    /// An empty number counts as zero, unless all of them are empty.
    fn sum(&self, first: &Expr, rest: &[(Operator, Expr)]) -> AppResult<Value> {
        let start = self.value(first)?;
        if start.kind == Some(ColumnType::Date) {
            return self.shifted_date(start, rest);
        }
        let mut parts = Vec::new();
        self.collect_parts(first, rest, false, &mut parts)?;
        let kind = common_number(&parts);
        let filled: Vec<_> = parts.iter().map(|part| part.filled_of(kind)).collect();
        let sum = format!("({})", filled.join(" + "));
        if parts.iter().any(|part| part.is_never_empty) {
            return Ok(Value::filled(sum, kind));
        }
        let parts: Vec<_> = parts.iter().map(|part| part.of(kind)).collect();
        let sql = format!("CASE WHEN coalesce({}) IS NOT NULL THEN {sum} END", parts.join(", "));
        Ok(Value::new(sql, kind))
    }

    /// Takes sums in parentheses apart, because each sum repeats its parts in SQL.
    fn collect_parts(
        &self,
        first: &Expr,
        rest: &[(Operator, Expr)],
        is_negative: bool,
        parts: &mut Vec<Value>,
    ) -> AppResult<()> {
        let user = symbol(rest[0].0);
        for (operator, part) in
            [(Operator::Add, first)].into_iter().chain(rest.iter().map(|(o, p)| (*o, p)))
        {
            let is_negative = is_negative != (operator == Operator::Subtract);
            match part {
                Expr::Chain(first, rest)
                    if matches!(rest[0].0, Operator::Add | Operator::Subtract) =>
                {
                    self.collect_parts(first, rest, is_negative, parts)?;
                }
                _ => {
                    let number = self.number(part, user)?;
                    parts.push(match is_negative {
                        true => Value { sql: format!("(-{})", number.sql), ..number },
                        false => number,
                    });
                }
            }
        }
        Ok(())
    }

    /// `[date] + 14`
    fn shifted_date(&self, date: Value, rest: &[(Operator, Expr)]) -> AppResult<Value> {
        let mut sql = date.sql.clone();
        for (operator, days) in rest {
            let days = self.value(days)?;
            if !matches!(days.kind, None | Some(ColumnType::Integer)) {
                return Err(AppError::invalid(
                    "Only whole days can be added to a date. DATEDIFF counts the days between two dates.",
                ));
            }
            let sign = if *operator == Operator::Subtract { "-" } else { "+" };
            sql = format!("{sql} {sign} CAST({} AS INTEGER)", days.filled_of(ColumnType::Integer));
        }
        Ok(Value { sql: format!("({sql})"), ..date })
    }

    fn compare(&self, left: &Value, operator: Operator, right: &Value) -> AppResult<Value> {
        let kind = common([left, right].into_iter()).ok_or_else(|| {
            let (left, right) = (name_of(left.kind), name_of(right.kind));
            let hint = match (left, right) {
                ("text", "a number") | ("a number", "text") => {
                    " Use VALUE to read text as a number."
                }
                ("text", "a date") | ("a date", "text") => " Write dates like DATE(2024, 12, 31).",
                _ => "",
            };
            AppError::Invalid(format!("{} cannot be compared with {right}.{hint}", capital(left)))
        })?;
        let prepared = |value: &Value| {
            let sql =
                if operator == Operator::Same { value.of(kind) } else { value.filled_of(kind) };
            if kind == ColumnType::Text { format!("lower({sql})") } else { sql }
        };
        let sql = match operator {
            Operator::Equal => "=",
            Operator::Same => "IS NOT DISTINCT FROM",
            Operator::NotEqual => "<>",
            Operator::Less => "<",
            Operator::AtMost => "<=",
            Operator::Greater => ">",
            Operator::AtLeast => ">=",
            _ => unreachable!("only comparisons get here"),
        };
        Ok(Value::filled(
            format!("({} {sql} {})", prepared(left), prepared(right)),
            ColumnType::Boolean,
        ))
    }

    fn one_of(&self, value: &Expr, options: &[Expr]) -> AppResult<Value> {
        if options.is_empty() {
            return Err(AppError::invalid(
                "IN needs at least one value, such as {\"OUT\", \"FEE\"}.",
            ));
        }
        let value = self.value(value)?;
        let matches = options
            .iter()
            .map(|option| Ok(self.compare(&value, Operator::Equal, &self.value(option)?)?.sql))
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Value::filled(format!("({})", matches.join(" OR ")), ColumnType::Boolean))
    }

    pub fn equal(&self, left: &Value, right: &Value) -> AppResult<String> {
        Ok(self.compare(left, Operator::Equal, right)?.sql)
    }

    /// A condition that is never empty. `user` is the function or operator that needs it.
    pub fn condition(&self, expression: &Expr, user: &str) -> AppResult<String> {
        let value = self.value(expression)?;
        match value.kind {
            None | Some(ColumnType::Boolean) => Ok(value.filled_of(ColumnType::Boolean)),
            Some(_) => Err(wrong_type(
                expression,
                &value,
                user,
                "a condition",
                " Write one like [Amount] > 0.",
            )),
        }
    }

    /// A whole or decimal number.
    pub fn number(&self, expression: &Expr, user: &str) -> AppResult<Value> {
        let value = self.value(expression)?;
        if value.kind.is_none() {
            return Ok(Value::new(value.of(ColumnType::Integer), ColumnType::Integer));
        }
        if value.is_number() {
            return Ok(value);
        }
        let hint = match value.kind {
            Some(ColumnType::Text) => " Change the type of the column, or use VALUE.",
            Some(ColumnType::Date | ColumnType::Timestamp) => {
                " DATEDIFF counts the days between two dates."
            }
            _ => "",
        };
        Err(wrong_type(expression, &value, user, "a number", hint))
    }

    /// Everything can be written as text.
    pub fn text(&self, expression: &Expr) -> AppResult<Value> {
        let value = self.value(expression)?;
        let sql = value.of(ColumnType::Text);
        let sql = match value.kind {
            Some(ColumnType::Decimal) => format!("regexp_replace({sql}, '\\.0$', '')"),
            Some(ColumnType::Boolean) => format!("upper({sql})"),
            _ => sql,
        };
        Ok(Value { sql, kind: Some(ColumnType::Text), ..value })
    }

    /// A date with or without a time.
    pub fn date(&self, expression: &Expr, user: &str) -> AppResult<Value> {
        let value = self.value(expression)?;
        match value.kind {
            None => Ok(Value::new(value.of(ColumnType::Date), ColumnType::Date)),
            Some(ColumnType::Date | ColumnType::Timestamp) => Ok(value),
            Some(_) => Err(wrong_type(
                expression,
                &value,
                user,
                "a date",
                " Change the type of the column, or use DATE.",
            )),
        }
    }

    /// Several results of which a row gets one, under a common type.
    pub fn alternatives(
        &self,
        values: &[Value],
        user: &str,
    ) -> AppResult<(Vec<String>, Option<ColumnType>)> {
        if values.iter().all(|value| value.kind.is_none()) {
            return Ok((values.iter().map(|value| value.sql.clone()).collect(), None));
        }
        let kind = common(values.iter()).ok_or_else(|| {
            let mut names: Vec<_> = Vec::new();
            for value in values.iter().filter(|value| value.kind.is_some()) {
                if !names.contains(&name_of(value.kind)) {
                    names.push(name_of(value.kind));
                }
            }
            AppError::Invalid(format!(
                "The results of {user} have to be of one type, but they are {}.",
                names.join(" and ")
            ))
        })?;
        Ok((values.iter().map(|value| value.of(kind)).collect(), Some(kind)))
    }
}

/// `*`, `/` or `^`. The result is empty if one of the values is.
fn calculate(left: &Value, operator: Operator, right: &Value) -> Value {
    let is_never_empty = left.is_never_empty && right.is_never_empty;
    let decimal = |value: &Value| value.of(ColumnType::Decimal);
    let (sql, kind, is_never_empty) = match operator {
        Operator::Multiply => {
            let kind = common_number(&[left.clone(), right.clone()]);
            (format!("({} * {})", left.of(kind), right.of(kind)), kind, is_never_empty)
        }
        Operator::Divide => (
            format!("({} / nullif({}, 0))", decimal(left), decimal(right)),
            ColumnType::Decimal,
            false,
        ),
        _ => (
            format!("pow({}, {})", decimal(left), decimal(right)),
            ColumnType::Decimal,
            is_never_empty,
        ),
    };
    Value { sql, kind: Some(kind), is_never_empty }
}

pub fn common_number(values: &[Value]) -> ColumnType {
    match values.iter().any(|value| value.kind == Some(ColumnType::Decimal)) {
        true => ColumnType::Decimal,
        false => ColumnType::Integer,
    }
}

/// The type that holds all values without turning them into text.
fn common<'v>(values: impl Iterator<Item = &'v Value>) -> Option<ColumnType> {
    let mut kinds = values.filter_map(|value| value.kind);
    let Some(first) = kinds.next() else { return Some(ColumnType::Integer) };
    kinds.try_fold(first, |known, kind| match known.common(kind) {
        ColumnType::Text if known != kind => None,
        common => Some(common),
    })
}

fn symbol(operator: Operator) -> &'static str {
    match operator {
        Operator::Add => "“+”",
        Operator::Subtract => "“-”",
        Operator::Multiply => "“*”",
        Operator::Divide => "“/”",
        _ => "“^”",
    }
}

fn wrong_type(expression: &Expr, value: &Value, user: &str, wanted: &str, hint: &str) -> AppError {
    let found = name_of(value.kind);
    AppError::Invalid(match expression {
        Expr::Column(name) => format!("{user} needs {wanted}, but “{name}” is {found}.{hint}"),
        _ => format!("{user} needs {wanted}, but gets {found}.{hint}"),
    })
}

fn name_of(kind: Option<ColumnType>) -> &'static str {
    match kind {
        None => "empty",
        Some(ColumnType::Text) => "text",
        Some(ColumnType::Integer | ColumnType::Decimal) => "a number",
        Some(ColumnType::Boolean) => "true or false",
        Some(ColumnType::Date | ColumnType::Timestamp) => "a date",
    }
}

fn capital(text: &str) -> String {
    text[..1].to_uppercase() + &text[1..]
}
