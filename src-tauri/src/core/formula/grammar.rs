//! The language of the formulas in the form that the AI model can be held to. It then cannot write
//! functions or columns that do not exist.

use super::functions::{FUNCTIONS, Function, UNITS};
use crate::core::database::TableColumn;

/// A grammar in the GBNF format of llama.cpp. Its rule for a formula is `formula`, and `root` is up
/// to the caller. What fits can still have mistakes, such as a sum of texts.
pub fn grammar(columns: &[TableColumn]) -> String {
    let calls = FUNCTIONS.iter().map(call).collect::<Vec<_>>().join(" | ");
    let columns = columns
        .iter()
        .map(|column| quoted(&format!("[{}]", column.name.replace(']', "]]"))))
        .collect::<Vec<_>>()
        .join(" | ");
    let units = UNITS.map(quoted).join(" | ");
    format!(
        r#"formula ::= operand (operator operand)*
operand ::= "NOT "? "-"? value (" IN {{" constant (", " constant)* "}}")?
operator ::= " " ("=" | "==" | "<>" | "<" | "<=" | ">" | ">=" | "&&" | "||" | "&" | "+" | "-" | "*" | "/" | "^") " "
value ::= constant | column | call | "(" formula ")"
constant ::= number | text | "TRUE()" | "FALSE()"
number ::= [0-9]{{1,15}} ("." [0-9]{{1,10}})?
text ::= "\"" [^"\n\r]* "\""
column ::= {columns}
call ::= {calls}
unit ::= {units}
start ::= ("\n" " "{{0,24}})?
next ::= "," (" " | "\n" " "{{0,24}})
"#
    )
}

fn call(function: &Function) -> String {
    let name = quoted(&format!("{}(", function.name));
    if function.name == "DATEDIFF" {
        return format!(r#"{name} start formula next formula next unit start ")""#);
    }
    match function.arguments {
        (_, 0) => format!(r#"{name} ")""#),
        (1, 1) => format!(r#"{name} start formula start ")""#),
        (least, most) => {
            let most = if most == usize::MAX { String::new() } else { (most - 1).to_string() };
            format!(r#"{name} start formula (next formula){{{},{most}}} start ")""#, least - 1)
        }
    }
}

/// A literal of the grammar.
fn quoted(text: &str) -> String {
    let mut result = String::from("\"");
    for character in text.chars() {
        match character {
            '"' | '\\' => result.extend(['\\', character]),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            character => result.push(character),
        }
    }
    result.push('"');
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::columns::ColumnType;

    #[test]
    fn allows_only_what_exists() {
        let columns = ["amount", "a\"b]\\c"].map(|name| TableColumn {
            name: name.into(),
            sql_type: "BIGINT".into(),
            kind: ColumnType::Integer,
        });
        let grammar = grammar(&columns);
        let has = |line: &str| assert!(grammar.contains(line), "{line}\n{grammar}");
        has(r#"column ::= "[amount]" | "[a\"b]]\\c]""#);
        has(r#""IF(" start formula (next formula){1,2} start ")""#);
        has(r#""SWITCH(" start formula (next formula){2,} start ")""#);
        has(r#""ABS(" start formula start ")""#);
        has(r#""BLANK(" ")""#);
        has(r#"next unit start ")""#);
        assert!(!grammar.contains("SUM"));
    }
}
