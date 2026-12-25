//! Formulas for calculated columns, written in DAX. A formula is read once and becomes a single SQL
//! expression, so DuckDB works out millions of rows without calling back.
//!
//! Only what works on a single row is supported. Text is compared without regard to case, and an
//! empty value counts as zero or empty text where DAX does so too. A row for which a formula fails,
//! such as a number that gets too large, is empty in the result.

mod compiler;
mod functions;
mod lexer;
mod parser;

use super::columns::ColumnType;
use super::database::TableColumn;
use super::error::{AppError, AppResult};
use lexer::{Token, TokenKind};

pub use functions::{FUNCTIONS, Function};

/// Longer formulas could overwhelm the database.
const MAX_LENGTH: usize = 5_000;

pub struct Compiled {
    /// Refers to the columns of the table by name. Only for queries: definitions in the database
    /// file must not contain it, see `convert`.
    pub sql: String,
    pub kind: ColumnType,
}

/// Turns a formula into SQL for the rows of a table with these columns.
pub fn compile(formula: &str, table: &str, columns: &[TableColumn]) -> AppResult<Compiled> {
    let expression = parser::parse(&tokens(formula)?, table)?;
    compiler::compile(&expression, columns)
}

/// The column that a formula means. Upper and lower case make no difference.
pub fn find_column<'a>(columns: &'a [TableColumn], reference: &str) -> Option<&'a TableColumn> {
    columns.iter().find(|column| is_same_column(reference, &column.name))
}

pub fn is_same_column(reference: &str, column: &str) -> bool {
    reference.trim().to_lowercase() == column.trim().to_lowercase()
}

/// The columns that a formula reads, as they are written there.
pub fn references(formula: &str) -> AppResult<Vec<String>> {
    Ok(tokens(formula)?
        .into_iter()
        .filter_map(|token| match token.kind {
            TokenKind::Column(name) => Some(name),
            _ => None,
        })
        .collect())
}

/// Gives the columns in a formula the names that `rename` returns. Table names in front of them
/// disappear, because the table may be renamed.
pub fn rename_columns(formula: &str, rename: impl Fn(&str) -> String) -> AppResult<String> {
    let tokens = tokens(formula)?;
    let mut result = String::new();
    let mut copied = 0;
    for (index, token) in tokens.iter().enumerate() {
        let TokenKind::Column(name) = &token.kind else { continue };
        let first = match index.checked_sub(1).map(|before| &tokens[before]) {
            Some(before) if before.is_table_name() => before,
            _ => token,
        };
        result.push_str(&formula[copied..first.start]);
        result.push_str(&format!("[{}]", rename(name).replace(']', "]]")));
        copied = token.end;
    }
    result.push_str(&formula[copied..]);
    Ok(result)
}

fn tokens(formula: &str) -> AppResult<Vec<Token>> {
    if formula.trim().is_empty() {
        return Err(AppError::invalid("Enter a formula."));
    }
    if formula.len() > MAX_LENGTH {
        return Err(too_long());
    }
    lexer::tokens(formula)
}

fn too_long() -> AppError {
    AppError::invalid("This formula is too long. Split it into several calculated columns.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{database, testing};

    /// The results of a formula for all rows of a small table, with their type.
    fn results(formula: &str) -> AppResult<(ColumnType, Vec<String>)> {
        let (state, _dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE \"my sales\" AS SELECT * FROM (VALUES
                     ('OUT', 10, 2.5::DOUBLE, DATE '2024-01-31', true, '1.5', 'x'),
                     ('in', 20, -1.25, DATE '2023-12-24', false, 'many', 'y'),
                     (NULL, NULL, NULL, NULL, NULL, NULL, NULL)
                 ) t(direction, amount, price, day, paid, note, \"odd]name\")",
            )
            .unwrap();
        let connection = state.db.reader().unwrap();
        let columns = database::table_columns(&connection, "my sales").unwrap();
        let Compiled { sql, kind } = compile(formula, "my sales", &columns)?;
        let sql = format!("SELECT CAST({sql} AS VARCHAR) FROM \"my sales\"");
        let values = testing::rows(&state, &sql)
            .into_iter()
            .map(|mut row| row.remove(0).unwrap_or("∅".into()))
            .collect();
        Ok((kind, values))
    }

    #[track_caller]
    fn check(formula: &str, kind: ColumnType, expected: [&str; 3]) {
        let (found, values) = results(formula).unwrap_or_else(|e| panic!("{formula}: {e}"));
        assert_eq!((found, values.as_slice()), (kind, expected.map(String::from).as_slice()));
    }

    #[track_caller]
    fn fails(formula: &str, part: &str) {
        match results(formula) {
            Err(AppError::Invalid(message)) if message.contains(part) => {}
            other => panic!("{formula}: {:?}", other.map_err(|e| e.to_string())),
        }
    }

    use ColumnType::*;

    #[test]
    fn turns_outgoing_amounts_negative() {
        let expected = ["-10", "20", "∅"];
        check(r#"IF([Direction] = "out", [Amount] * -1, [Amount])"#, Integer, expected);
        check(r#"SWITCH([direction], "OUT", -1, "IN", 1) * [amount]"#, Integer, expected);
        check(
            r#"if('my sales'[direction] IN {"OUT"; "x"}; -[amount]; [amount])"#,
            Integer,
            expected,
        );
    }

    #[test]
    fn follows_the_order_of_operations() {
        check("1 + 2 * 3 - 4", Integer, ["3"; 3]);
        check("-2 ^ 2", Decimal, ["-4.0"; 3]);
        check("2 ^ -1 * 4", Decimal, ["2.0"; 3]);
        check("(1 + 2) * 3 = 9 && NOT 1 > 2 || FALSE", Boolean, ["true"; 3]);
        check("10 / 4 // half\n/* and */ -- more", Decimal, ["2.5"; 3]);
        check("1 - 2 - 3", Integer, ["-4"; 3]);
    }

    #[test]
    fn reads_decimal_commas_together_with_semicolons() {
        check("IF([amount] > 10; 1,5; 2)", Decimal, ["2.0", "1.5", "2.0"]);
        fails("[amount] * 1,5", "1.5");
    }

    #[test]
    fn empty_values_count_like_in_dax() {
        check("[amount] + [price]", Decimal, ["12.5", "18.75", "∅"]);
        check("[amount] + 1", Integer, ["11", "21", "1"]);
        check("[amount] - BLANK()", Integer, ["10", "20", "∅"]);
        check("[amount] - ([price] - [amount])", Decimal, ["17.5", "41.25", "∅"]);
        check("[amount] * 2", Integer, ["20", "40", "∅"]);
        check("[amount] = 0", Boolean, ["false", "false", "true"]);
        check("[amount] == 0", Boolean, ["false"; 3]);
        check("[direction] = BLANK()", Boolean, ["false", "false", "true"]);
        check("NOT [paid]", Boolean, ["false", "true", "true"]);
        check(r#"[direction] & "-" & [price]"#, Text, ["OUT-2.5", "in--1.25", "-"]);
        check("IF([amount] > 10, [day])", Date, ["∅", "2023-12-24", "∅"]);
    }

    #[test]
    fn a_failing_row_is_empty() {
        check("[amount] / ([amount] - 10)", Decimal, ["∅", "2.0", "∅"]);
        check("[amount] * 900000000000000000", Integer, ["9000000000000000000", "∅", "∅"]);
        check("SQRT([price] + 1.5)", Decimal, ["2.0", "0.5", "1.224744871391589"]);
        check("SQRT([price])", Decimal, ["1.5811388300841898", "∅", "∅"]);
        check("10 ^ ([amount] * 20)", Decimal, ["1e+200", "∅", "∅"]);
    }

    #[test]
    fn calculates_with_text_and_dates() {
        check("VALUE([note]) * 2", Decimal, ["3.0", "∅", "∅"]);
        check("MID([note], 2, 2) & LEN([note])", Text, [".53", "an4", "0"]);
        check("[day] + 1", Date, ["2024-02-01", "2023-12-25", "∅"]);
        check("DATE(YEAR([day]), MONTH([day]) + 1, 1)", Date, ["2024-02-01", "2024-01-01", "∅"]);
        check("DATEDIFF([day], DATE(2024, 3, 1), MONTH)", Integer, ["2", "3", "∅"]);
        check("WEEKDAY([day], 2)", Integer, ["3", "7", "∅"]);
        check("MOD(-[amount], 3)", Integer, ["2", "1", "∅"]);
        check("ROUND([price], 0)", Decimal, ["3.0", "-1.0", "∅"]);
        check("[odd]]name]", Text, ["x", "y", "∅"]);
    }

    #[test]
    fn says_what_is_wrong() {
        fails("[amont]", "“amont”");
        fails("amount * 2", "[amount]");
        fails("[note] * 2", "VALUE");
        fails("[amount] = \"10\"", "number");
        fails("IF([amount], 1, 2)", "IF");
        fails("IF(TRUE, 1, \"a\")", "IF");
        fails("SUM([amount])", "SUM");
        fails("IF([amount] > 1", ")");
        fails("ABS()", "ABS");
        fails("\"open", "quotation mark");
        fails("other[amount]", "other");
        fails("  ", "Enter");
        fails(&"(".repeat(100), "nested");
        fails(&"1+".repeat(2_600), "too long");
    }

    #[test]
    fn long_formulas_stay_manageable() {
        let long = format!("[amount]{}", " + [amount]".repeat(400));
        check(&long, Integer, ["4010", "8020", "∅"]);
        let mut nested = "[price]".to_string();
        for _ in 0..30 {
            nested = format!("({nested} + [amount])");
        }
        check(&nested, Decimal, ["302.5", "598.75", "∅"]);
        let mut cases = "[price]".to_string();
        for _ in 0..30 {
            cases = format!("IF([amount] > 100, 1, {cases})");
        }
        check(&cases, Decimal, ["2.5", "-1.25", "∅"]);
        let mut sums = "[price]".to_string();
        for _ in 0..6 {
            sums = format!("ABS({sums} - [amount])");
        }
        check(&sums, Decimal, ["2.5", "1.25", "∅"]);
        let mut doubling = "[amount]".to_string();
        for _ in 0..30 {
            doubling = format!("ABS({doubling} + [amount])");
        }
        fails(&doubling, "too long");
    }

    #[test]
    fn renames_columns() {
        let formula = "'My Sales'[Amount] * [amount] -- [amount]\n & \"[amount]\"";
        let renamed = rename_columns(formula, |_| "a]b".into()).unwrap();
        assert_eq!(renamed, "[a]]b] * [a]]b] -- [amount]\n & \"[amount]\"");
        assert_eq!(rename_columns("NOT [a]", |_| "b".into()).unwrap(), "NOT [b]");
        assert_eq!(references("[a] + t[b]").unwrap(), ["a", "b"]);
    }

    /// The interface shows this list, so everything in it has to work as described there.
    #[test]
    fn every_listed_function_works() {
        for Function { name, example, .. } in FUNCTIONS {
            assert!(example.contains(name));
            let names = ["Text", "Number", "Date"];
            let formula = rename_columns(example, |column| {
                let index = names.iter().position(|name| *name == column).unwrap();
                ["note", "amount", "day"][index].into()
            });
            results(&formula.unwrap()).unwrap_or_else(|e| panic!("{example}: {e}"));
        }
    }
}
