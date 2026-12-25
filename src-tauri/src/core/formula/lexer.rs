//! Splits a formula into its smallest parts.

use crate::core::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// Always with a decimal point.
    Number(String),
    Text(String),
    /// `[name]`
    Column(String),
    /// `'name'`
    Table(String),
    /// A function, a keyword or a table without quotation marks.
    Name(String),
    Symbol(&'static str),
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    /// Where it is in the formula, in bytes.
    pub start: usize,
    pub end: usize,
    followed_by_column: bool,
}

impl Token {
    /// Whether this is the table in `table[column]`.
    pub fn is_table_name(&self) -> bool {
        self.followed_by_column
            && match &self.kind {
                TokenKind::Table(_) => true,
                TokenKind::Name(name) => !is_keyword(name),
                _ => false,
            }
    }
}

fn is_keyword(name: &str) -> bool {
    ["NOT", "IN"].iter().any(|keyword| name.eq_ignore_ascii_case(keyword))
}

/// Longer ones first, so that `<=` is not read as `<`.
const SYMBOLS: [&str; 23] = [
    "&&", "||", "<=", ">=", "<>", "==", "=", "<", ">", "+", "-", "*", "/", "^", "&", "(", ")", "{",
    "}", ",", ";", "!", ":",
];

/// Where the list is separated with semicolons, numbers may have a decimal comma, like in Excel and
/// Power BI on a German computer.
pub fn tokens(formula: &str) -> AppResult<Vec<Token>> {
    let tokens = split(formula, false)?;
    if tokens.iter().any(|token| token.kind == TokenKind::Symbol(";")) {
        return split(formula, true);
    }
    Ok(tokens)
}

fn split(formula: &str, comma_is_decimal: bool) -> AppResult<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut start = 0;
    while let Some(first) = formula[start..].chars().next() {
        let rest = &formula[start..];
        if first.is_whitespace() {
            start += first.len_utf8();
            continue;
        }
        if rest.starts_with("//") || rest.starts_with("--") {
            start += rest.find('\n').unwrap_or(rest.len());
            continue;
        }
        if rest.starts_with("/*") {
            let end = rest.find("*/").ok_or_else(|| AppError::invalid("A comment has no end."))?;
            start += end + 2;
            continue;
        }
        let (kind, length) = match first {
            '"' => quoted(rest, '"')
                .map(|(text, length)| (TokenKind::Text(text), length))
                .ok_or(AppError::invalid("A text has no closing quotation mark."))?,
            '\'' => {
                quoted(rest, '\'').map(|(name, length)| (TokenKind::Table(name), length)).ok_or(
                    AppError::invalid("Write text in double quotation marks, such as \"OUT\"."),
                )?
            }
            '[' => quoted(rest, ']')
                .map(|(name, length)| (TokenKind::Column(name.trim().to_string()), length))
                .ok_or(AppError::invalid("A column has no closing bracket."))?,
            '“' | '”' | '„' => {
                return Err(AppError::invalid("Use straight quotation marks, such as \"OUT\"."));
            }
            first if first.is_ascii_digit() || starts_decimal(rest) => {
                number(rest, comma_is_decimal)
            }
            first if first.is_alphabetic() || first == '_' => {
                let length = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                    .unwrap_or(rest.len());
                (TokenKind::Name(rest[..length].to_string()), length)
            }
            first => {
                let symbol =
                    SYMBOLS.into_iter().find(|symbol| rest.starts_with(symbol)).ok_or_else(
                        || AppError::Invalid(format!("“{first}” has no meaning in a formula.")),
                    )?;
                (TokenKind::Symbol(symbol), symbol.len())
            }
        };
        if let (TokenKind::Column(_), Some(before)) = (&kind, tokens.last_mut()) {
            before.followed_by_column = true;
        }
        let end = start + length;
        tokens.push(Token { kind, start, end, followed_by_column: false });
        start = end;
    }
    Ok(tokens)
}

/// Reads up to `end`, which stands for itself when it is doubled. Returns the content and the
/// length with both marks.
fn quoted(rest: &str, end: char) -> Option<(String, usize)> {
    let mut content = String::new();
    let mut characters = rest.char_indices().skip(1).peekable();
    while let Some((index, character)) = characters.next() {
        if character == end && characters.next_if(|(_, next)| *next == end).is_none() {
            return Some((content, index + end.len_utf8()));
        }
        content.push(character);
    }
    None
}

fn starts_decimal(rest: &str) -> bool {
    rest.starts_with('.') && rest[1..].starts_with(|c: char| c.is_ascii_digit())
}

fn number(rest: &str, comma_is_decimal: bool) -> (TokenKind, usize) {
    let digits = |from: usize| {
        rest[from..].find(|c: char| !c.is_ascii_digit()).map_or(rest.len(), |length| from + length)
    };
    let mut end = digits(0);
    let is_point = |c: char| c == '.' || (comma_is_decimal && c == ',');
    if rest[end..].starts_with(is_point) && digits(end + 1) > end + 1 {
        end = digits(end + 1);
    }
    if rest[end..].starts_with(['e', 'E']) {
        let sign = usize::from(rest[end + 1..].starts_with(['+', '-']));
        if digits(end + 1 + sign) > end + 1 + sign {
            end = digits(end + 1 + sign);
        }
    }
    (TokenKind::Number(rest[..end].replace(',', ".")), end)
}
