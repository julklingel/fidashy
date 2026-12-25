//! Formulas for calculated columns, written in DAX. A formula is read once and becomes a single SQL
//! expression, so DuckDB works out millions of rows without calling back.
//!
//! Only what works on a single row is supported. Text is compared without regard to case, and an
//! empty value counts as zero or empty text where DAX does so too. A row for which a formula fails,
//! such as a number that gets too large, is empty in the result.

mod compiler;
mod functions;
mod grammar;
mod lexer;
mod parser;

use super::columns::ColumnType;
use super::database::TableColumn;
use super::error::{AppError, AppResult};
use lexer::{Token, TokenKind};

pub use functions::{FUNCTIONS, Function};
pub use grammar::grammar;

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
    fn compares_numbers_text_and_dates() {
        check("[amount] > 10", Boolean, ["false", "true", "false"]);
        check("[amount] >= 10", Boolean, ["true", "true", "false"]);
        check("[amount] < 20", Boolean, ["true", "false", "true"]);
        check("[amount] <= [price] * 4", Boolean, ["true", "false", "true"]);
        check("[amount] <> 10", Boolean, ["false", "true", "true"]);
        check(r#"[direction] = "Out""#, Boolean, ["true", "false", "false"]);
        check(r#"[direction] <> "out""#, Boolean, ["false", "true", "true"]);
        check(r#"[direction] < "n""#, Boolean, ["false", "true", "true"]);
        check("[day] >= DATE(2024, 1, 1)", Boolean, ["true", "false", "false"]);
        check("[day] = DATE(2023, 12, 24)", Boolean, ["false", "true", "false"]);
        check("[paid] = TRUE()", Boolean, ["true", "false", "false"]);
        check(r#"[direction] IN {"in", "FEE"}"#, Boolean, ["false", "true", "false"]);
        check("NOT [amount] IN {10, 30}", Boolean, ["false", "true", "true"]);
    }

    #[test]
    fn combines_conditions() {
        check(r#"[paid] && [amount] < 20"#, Boolean, ["true", "false", "false"]);
        check(r#"[paid] || [amount] = 20"#, Boolean, ["true", "true", "false"]);
        check("NOT ([paid] || [amount] = 20)", Boolean, ["false", "false", "true"]);
        // `&&` binds stronger than `||`.
        check("TRUE || FALSE && FALSE", Boolean, ["true"; 3]);
        check("(TRUE || FALSE) && FALSE", Boolean, ["false"; 3]);
        check("AND([paid], NOT(ISBLANK([note])))", Boolean, ["true", "false", "false"]);
        check("OR(ISBLANK([note]), [paid])", Boolean, ["true", "false", "true"]);
    }

    #[test]
    fn chains_conditions() {
        let nested = r#"IF([amount] >= 20, "large", IF([amount] >= 10, "medium",
            IF(ISBLANK([amount]), "unknown", "small")))"#;
        check(nested, Text, ["medium", "large", "unknown"]);
        let switch = r#"SWITCH(TRUE(), [amount] >= 20, "large", [amount] >= 10, "medium",
            ISBLANK([amount]), "unknown", "small")"#;
        check(switch, Text, ["medium", "large", "unknown"]);
        // Whole numbers and decimals mix, and a missing last value is empty.
        check("SWITCH([amount], 10, 1, 20, [price])", Decimal, ["1.0", "-1.25", "∅"]);
        check("SWITCH([amount], 10, [day], BLANK())", Date, ["2024-01-31", "∅", "∅"]);
        check(
            r#"IF([direction] = "OUT" && [paid], [amount] * -1,
                IF([direction] = "IN" || [paid], [amount] * [price], 0))"#,
            Decimal,
            ["-10.0", "-25.0", "0.0"],
        );
        fails(r#"SWITCH([amount], 10, 1, 20, "many")"#, "SWITCH");
        fails(r#"IF([amount] > 1, "a", IF([amount] > 0, 1, 2))"#, "IF");
    }

    #[test]
    fn calculates_with_numbers() {
        check("ABS([price])", Decimal, ["2.5", "1.25", "∅"]);
        check("SIGN([price])", Integer, ["1", "-1", "∅"]);
        check("SIGN([amount] - 10)", Integer, ["0", "1", "-1"]);
        check("INT([price])", Integer, ["2", "-2", "∅"]);
        check("ROUND([price] * 1.01, 1)", Decimal, ["2.5", "-1.3", "∅"]);
        check("ROUND([amount] * 12, -2)", Decimal, ["100.0", "200.0", "∅"]);
        check("DIVIDE([amount], 4)", Decimal, ["2.5", "5.0", "∅"]);
        check("DIVIDE(1, [amount] - 10, -1)", Decimal, ["-1.0", "0.1", "-0.1"]);
        check("DIVIDE([amount], [amount] - 10)", Decimal, ["∅", "2.0", "∅"]);
        check("POWER([amount], 2)", Decimal, ["100.0", "400.0", "∅"]);
        check("MOD([amount], 0)", Integer, ["∅"; 3]);
        check("MOD([price], 1)", Decimal, ["0.5", "0.75", "∅"]);
        check("COALESCE([price], [amount], 0)", Decimal, ["2.5", "-1.25", "0.0"]);
        check("+[amount] - -[amount]", Integer, ["20", "40", "∅"]);
        check("1e3 + .5", Decimal, ["1000.5"; 3]);
        // The usual way to add tax, and to take it out again.
        check("ROUND([price] * (1 + 19 / 100), 2)", Decimal, ["2.98", "-1.49", "∅"]);
        check("ROUND([amount] / 1.19, 2)", Decimal, ["8.4", "16.81", "∅"]);
        // Halves are rounded away from zero, also where the computer stores them inexactly.
        check("ROUND([price] * 1.19, 2)", Decimal, ["2.98", "-1.49", "∅"]);
        check("ROUND(-1.005, 2)", Decimal, ["-1.01"; 3]);
        check("ROUND(2.4749, 2)", Decimal, ["2.47"; 3]);
        check("ROUND(123456789012345, 2)", Decimal, ["123456789012345.0"; 3]);
    }

    #[test]
    fn changes_text() {
        check("CONCATENATE([direction], [amount])", Text, ["OUT10", "in20", ""]);
        check(r#"[direction] & " " & YEAR([day])"#, Text, ["OUT 2024", "in 2023", " "]);
        check(r#"CONTAINSSTRING([note], "AN")"#, Boolean, ["false", "true", "false"]);
        check(r#"SUBSTITUTE([note], ".", ",")"#, Text, ["1,5", "many", "∅"]);
        check(r#"VALUE(SUBSTITUTE("1.234,5", ".", ""))"#, Decimal, ["∅"; 3]);
        check(
            r#"VALUE(SUBSTITUTE(SUBSTITUTE("1.234,5", ".", ""), ",", "."))"#,
            Decimal,
            ["1234.5"; 3],
        );
        check("LEFT([note], 2)", Text, ["1.", "ma", "∅"]);
        check("LEFT([note])", Text, ["1", "m", "∅"]);
        check("RIGHT([note], 2)", Text, [".5", "ny", "∅"]);
        check("LEFT([note], -1)", Text, ["", "", "∅"]);
        check("RIGHT([note], 99)", Text, ["1.5", "many", "∅"]);
        check("MID([note], 9, 1)", Text, ["", "", "∅"]);
        check("LEN([direction])", Integer, ["3", "2", "0"]);
        check("UPPER([direction]) & LOWER([direction])", Text, ["OUTout", "INin", ""]);
        check(r#"TRIM("  a   b ")"#, Text, ["a b"; 3]);
        check(r#""say ""hi""""#, Text, [r#"say "hi""#; 3]);
        check(r#"UPPER("Köln") & LEN("Köln")"#, Text, ["KÖLN4"; 3]);
    }

    #[test]
    fn calculates_with_dates() {
        check("YEAR([day]) * 100 + MONTH([day])", Integer, ["202401", "202312", "∅"]);
        check("DAY([day])", Integer, ["31", "24", "∅"]);
        check("QUARTER([day])", Integer, ["1", "4", "∅"]);
        // The 31st of January 2024 was a Wednesday, and the 24th of December 2023 a Sunday.
        check("WEEKDAY([day])", Integer, ["4", "1", "∅"]);
        check("WEEKDAY([day], 3)", Integer, ["2", "6", "∅"]);
        check("[day] - 31", Date, ["2023-12-31", "2023-11-23", "∅"]);
        check("DATE(2023, 14, 1)", Date, ["2024-02-01"; 3]);
        // The last day of the month.
        let last_day = "DATE(YEAR([day]), MONTH([day]) + 1, 1) - 1";
        check(last_day, Date, ["2024-01-31", "2023-12-31", "∅"]);
        check("DATEDIFF([day], DATE(2024, 1, 1), DAY)", Integer, ["-30", "8", "∅"]);
        check("DATEDIFF([day], DATE(2024, 1, 1), year)", Integer, ["0", "1", "∅"]);
        check("DATEDIFF([day], [day] + 1, HOUR)", Integer, ["24", "24", "∅"]);
        fails("DATEDIFF([day], [day], WEEKS)", "DATEDIFF ends");
        fails("WEEKDAY([day], 7)", "WEEKDAY");
        fails("YEAR([direction])", "YEAR");
    }

    #[test]
    fn ranks_operators_like_dax() {
        check("2 * 3 ^ 2", Decimal, ["18.0"; 3]);
        check("8 / 2 / 2", Decimal, ["2.0"; 3]);
        check("2 ^ 3 ^ 2", Decimal, ["64.0"; 3]);
        check("1 + 2 & 3 * 4", Text, ["312"; 3]);
        check(r#""a" & "b" = "AB""#, Boolean, ["true"; 3]);
        check("-(1 + 2) * 2", Integer, ["-6"; 3]);
        check("10 - 4 + 3 > 8 && 1 = 1", Boolean, ["true"; 3]);
    }

    #[test]
    fn names_what_is_missing_or_too_much() {
        fails("IF([amount] > 1)", "IF");
        fails("ROUND([price])", "ROUND");
        fails("LEN([note], 2)", "LEN");
        fails("SWITCH([amount], 1)", "SWITCH");
        fails("[amount] + ", "too early");
        fails("[amount] [price]", "[price]");
        fails("* 2", "at the start");
        fails("[amount", "closing bracket");
        fails("[direction] = 'OUT'", "double quotation marks: \"OUT\"");
        fails("[direction] = “OUT”", "straight");
        fails("[amount] % 2", "%");
        fails("/* open", "comment");
        fails("[note] + 1", "VALUE");
        fails("ABS([note])", "ABS");
        fails("[paid] && [amount]", "&&");
        fails("[day] > 5", "date");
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
