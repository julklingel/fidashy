//! Finds out what belongs together in a formula.

use super::lexer::{Token, TokenKind};
use crate::core::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Integer(i64),
    Decimal(f64),
    Text(String),
    Boolean(bool),
    Column(String),
    /// A word without brackets or quotation marks, such as `MONTH` in `DATEDIFF`.
    Name(String),
    Negative(Box<Expr>),
    Not(Box<Expr>),
    /// Operators of the same rank, from left to right.
    Chain(Box<Expr>, Vec<(Operator, Expr)>),
    /// `value IN { … }`
    OneOf(Box<Expr>, Vec<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Or,
    And,
    Equal,
    /// `==`, which tells empty values and zero apart.
    Same,
    NotEqual,
    Less,
    AtMost,
    Greater,
    AtLeast,
    Join,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
}

/// Operators by rank. The first ones bind the weakest.
const RANKS: [&[(&str, Operator)]; 7] = [
    &[("||", Operator::Or)],
    &[("&&", Operator::And)],
    &[
        ("=", Operator::Equal),
        ("==", Operator::Same),
        ("<>", Operator::NotEqual),
        ("<", Operator::Less),
        ("<=", Operator::AtMost),
        (">", Operator::Greater),
        (">=", Operator::AtLeast),
    ],
    &[("&", Operator::Join)],
    &[("+", Operator::Add), ("-", Operator::Subtract)],
    &[("*", Operator::Multiply), ("/", Operator::Divide)],
    &[("^", Operator::Power)],
];
const COMPARISON: usize = 2;
const POWER: usize = 6;

/// Deeper formulas could use up the stack.
const MAX_DEPTH: usize = 40;

pub fn parse(tokens: &[Token], table: &str) -> AppResult<Expr> {
    let mut parser = Parser { tokens, table, next: 0, depth: 0 };
    let expression = parser.expression()?;
    match parser.peek() {
        None => Ok(expression),
        Some(_) => Err(parser.unexpected("the end of the formula")),
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    table: &'a str,
    next: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&TokenKind> {
        self.tokens.get(self.next).map(|token| &token.kind)
    }

    fn take(&mut self, symbol: &str) -> bool {
        let found = matches!(self.peek(), Some(TokenKind::Symbol(next)) if *next == symbol);
        self.next += usize::from(found);
        found
    }

    fn take_keyword(&mut self, keyword: &str) -> bool {
        let found =
            matches!(self.peek(), Some(TokenKind::Name(n)) if n.eq_ignore_ascii_case(keyword));
        self.next += usize::from(found);
        found
    }

    fn expect(&mut self, symbol: &str) -> AppResult<()> {
        if self.take(symbol) { Ok(()) } else { Err(self.unexpected(&format!("“{symbol}”"))) }
    }

    fn unexpected(&self, wanted: &str) -> AppError {
        let Some(found) = self.peek() else {
            return AppError::Invalid(format!("The formula ends too early: {wanted} is missing."));
        };
        let before = self.next.checked_sub(1).map(|index| &self.tokens[index].kind);
        let after = self.tokens.get(self.next + 1).map(|token| &token.kind);
        if let (Some(TokenKind::Number(a)), TokenKind::Symbol(","), Some(TokenKind::Number(b))) =
            (before, found, after)
        {
            return AppError::Invalid(format!("Write decimals with a point, such as {a}.{b}."));
        }
        let place = before.map_or(" at the start".into(), |t| format!(" after {}", describe(t)));
        AppError::Invalid(format!("Expected {wanted}{place}, but found {}.", describe(found)))
    }

    fn expression(&mut self) -> AppResult<Expr> {
        self.nested(0)
    }

    fn nested(&mut self, rank: usize) -> AppResult<Expr> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(AppError::invalid(
                "This formula is nested too deeply. Split it into several calculated columns.",
            ));
        }
        let expression = self.chain(rank);
        self.depth -= 1;
        expression
    }

    fn chain(&mut self, rank: usize) -> AppResult<Expr> {
        if rank == COMPARISON && self.take_keyword("NOT") {
            return Ok(Expr::Not(Box::new(self.nested(rank)?)));
        }
        let first = self.operand(rank)?;
        let mut rest = Vec::new();
        loop {
            if rank == COMPARISON && rest.is_empty() && self.take_keyword("IN") {
                self.expect("{")?;
                return Ok(Expr::OneOf(Box::new(first), self.list("}")?));
            }
            let Some(TokenKind::Symbol(symbol)) = self.peek() else { break };
            let Some((_, operator)) = RANKS[rank].iter().find(|(known, _)| known == symbol) else {
                break;
            };
            self.next += 1;
            rest.push((*operator, self.operand(rank)?));
        }
        Ok(if rest.is_empty() { first } else { Expr::Chain(Box::new(first), rest) })
    }

    fn operand(&mut self, rank: usize) -> AppResult<Expr> {
        match rank {
            // A sign is weaker than a power on its right, so `-2 ^ 2` is `-4`.
            _ if rank + 1 == POWER => self.signed(|parser| parser.chain(POWER)),
            // But `2 ^ -1` works too.
            POWER => self.signed(Self::value),
            _ => self.chain(rank + 1),
        }
    }

    fn signed(&mut self, value: impl Fn(&mut Self) -> AppResult<Expr>) -> AppResult<Expr> {
        let mut is_negative = false;
        loop {
            if self.take("-") {
                is_negative = !is_negative;
            } else if !self.take("+") {
                break;
            }
        }
        let value = value(self)?;
        Ok(if is_negative { Expr::Negative(Box::new(value)) } else { value })
    }

    fn value(&mut self) -> AppResult<Expr> {
        let tokens = self.tokens;
        let Some(token) = tokens.get(self.next) else {
            return Err(self.unexpected("a value"));
        };
        if token.is_table_name() {
            let (TokenKind::Name(name) | TokenKind::Table(name)) = &token.kind else {
                unreachable!("only these are table names")
            };
            if name.to_lowercase() != self.table.to_lowercase() {
                return Err(AppError::Invalid(format!(
                    "A formula can only read columns of its own table, not of “{name}”."
                )));
            }
            self.next += 1;
            return self.value();
        }
        let value = match &token.kind {
            TokenKind::Number(number) => match number.parse() {
                Ok(integer) => Expr::Integer(integer),
                Err(_) => {
                    Expr::Decimal(number.parse().ok().filter(|n: &f64| n.is_finite()).ok_or_else(
                        || AppError::Invalid(format!("The number {number} is too large.")),
                    )?)
                }
            },
            TokenKind::Text(text) => Expr::Text(text.clone()),
            TokenKind::Column(name) => Expr::Column(name.clone()),
            TokenKind::Name(name) => {
                self.next += 1;
                return self.name(name);
            }
            TokenKind::Symbol("(") => {
                self.next += 1;
                let inner = self.expression()?;
                self.expect(")")?;
                return Ok(inner);
            }
            TokenKind::Table(name) => {
                return Err(AppError::Invalid(format!(
                    "Write text in double quotation marks: \"{name}\"."
                )));
            }
            TokenKind::Symbol(_) => return Err(self.unexpected("a value")),
        };
        self.next += 1;
        Ok(value)
    }

    fn name(&mut self, written: &str) -> AppResult<Expr> {
        let name = written.to_uppercase();
        let is_call = self.take("(");
        if let "TRUE" | "FALSE" = name.as_str() {
            if is_call {
                self.expect(")")?;
            }
            return Ok(Expr::Boolean(name == "TRUE"));
        }
        if !is_call {
            return Ok(Expr::Name(written.to_string()));
        }
        Ok(Expr::Call(name, self.list(")")?))
    }

    /// Reads values up to `end`.
    fn list(&mut self, end: &str) -> AppResult<Vec<Expr>> {
        let mut values = Vec::new();
        if self.take(end) {
            return Ok(values);
        }
        loop {
            values.push(self.expression()?);
            if self.take(end) {
                return Ok(values);
            }
            if !self.take(",") && !self.take(";") {
                return Err(self.unexpected(&format!("a comma or “{end}”")));
            }
        }
    }
}

fn describe(token: &TokenKind) -> String {
    match token {
        TokenKind::Number(number) => format!("“{number}”"),
        TokenKind::Text(text) => format!("\"{text}\""),
        TokenKind::Column(name) => format!("“[{name}]”"),
        TokenKind::Table(name) | TokenKind::Name(name) => format!("“{name}”"),
        TokenKind::Symbol(symbol) => format!("“{symbol}”"),
    }
}
