//! Recognizes rows that say the same thing, although each has its own invoice number and date.

use crate::core::columns::ColumnType;
use crate::core::database::{TableColumn, literal, quote};

/// “Rent January” and “Rent February” are the same payment.
const MONTHS: &str = "januar|january|jänner|februar|february|feber|märz|maerz|march|april|mai|may|\
                      juni|june|juli|july|august|september|oktober|october|november|dezember|december";

/// A letter or digit, as a regular expression.
const WORD: &str = r"[\p{L}\p{N}]";

/// SQL for what identifies the kind of a row: the words in some of its columns. It is null if they
/// have none.
pub fn pattern(columns: &[&TableColumn]) -> String {
    let words = columns.iter().map(|column| words(column)).collect::<Vec<_>>().join(", ");
    format!("nullif(concat_ws(' ', {words}), '')")
}

fn words(column: &TableColumn) -> String {
    let name = quote(&column.name);
    if column.kind == ColumnType::Integer {
        // Whole numbers in such a column are most likely the number of a customer or an account.
        return format!("CAST({name} AS VARCHAR)");
    }
    // Long numbers are references, and short ones are days or months. What has a few digits next to
    // letters, such as “A1”, is a name. A single pass is much faster than one for each of these.
    let noise = format!(
        r"(?:[^\p{{L}}\p{{N}}]+|{WORD}*(?:\p{{N}}\p{{L}}*){{3}}{WORD}*|\b\d{{1,2}}\b|\b(?:{MONTHS})\b)+"
    );
    format!("nullif(trim(regexp_replace(lower({name}), '{noise}', ' ', 'g')), '')")
}

/// SQL that quickly rules out most rows that do not have the given pattern.
pub fn may_have(columns: &[&TableColumn], pattern: &str) -> String {
    let word = pattern.split(' ').max_by_key(|word| word.len()).unwrap_or_default();
    format!("contains(lower({}), {})", example(columns), literal(word))
}

/// SQL for the text that shows the user what a row is about.
pub fn example(columns: &[&TableColumn]) -> String {
    let values = columns.iter().map(|c| quote(&c.name)).collect::<Vec<_>>().join(", ");
    format!("concat_ws(', ', {values})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_what_changes_from_payment_to_payment() {
        let connection = duckdb::Connection::open_in_memory().unwrap();
        connection.execute_batch("CREATE TABLE t (id INTEGER, \"the text\" VARCHAR)").unwrap();
        let column = |name: &str, kind: ColumnType| TableColumn {
            name: name.into(),
            sql_type: kind.to_sql().into(),
            kind,
        };
        let columns = [column("id", ColumnType::Integer), column("the text", ColumnType::Text)];
        let sql = format!("SELECT {} FROM t", pattern(&columns.iter().collect::<Vec<_>>()));
        let of = |id: Option<i32>, text: Option<&str>| -> Option<String> {
            connection.execute_batch("DELETE FROM t").unwrap();
            connection.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![id, text]).unwrap();
            connection.query_row(&sql, [], |row| row.get(0)).unwrap()
        };
        for (text, expected) in [
            ("Miete Januar 2024 Whg 12", "miete whg"),
            ("MIETE  März 2025, Whg. 12", "miete whg"),
            ("RE-123456 vom 01.12.2024 Stadtwerke Köln", "re vom stadtwerke köln"),
            ("DE89 3704 0044 0532 0130 00 Vodafone GmbH", "de89 vodafone gmbh"),
            ("A1 Telekom", "a1 telekom"),
            ("Mainz 05 e.V. Mai", "mainz e v"),
            ("Café12/2024", "café"),
        ] {
            assert_eq!(of(None, Some(text)).as_deref(), Some(expected));
            let sql = may_have(&columns.iter().collect::<Vec<_>>(), expected);
            let sql = format!("SELECT {sql} FROM t");
            assert!(connection.query_row(&sql, [], |row| row.get::<_, bool>(0)).unwrap());
        }
        assert_eq!(of(None, Some("12/2024")), None);
        assert_eq!(of(None, None), None);
        assert_eq!(of(Some(70123), Some("Rent")).as_deref(), Some("70123 rent"));
    }
}
