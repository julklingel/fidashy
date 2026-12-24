//! Column types and names: how they compare, combine and map between Polars and DuckDB.

use std::collections::{HashMap, HashSet};

use polars::prelude::{DataType, TimeUnit};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnType {
    Text,
    Integer,
    Decimal,
    Boolean,
    Date,
    Timestamp,
}

impl ColumnType {
    pub fn from_polars(dtype: &DataType) -> Self {
        match dtype {
            DataType::Boolean => Self::Boolean,
            DataType::Date => Self::Date,
            DataType::Datetime(_, _) => Self::Timestamp,
            dtype if dtype.is_integer() => Self::Integer,
            dtype if dtype.is_float() => Self::Decimal,
            _ => Self::Text,
        }
    }

    pub fn to_polars(self) -> DataType {
        match self {
            Self::Text => DataType::String,
            Self::Integer => DataType::Int64,
            Self::Decimal => DataType::Float64,
            Self::Boolean => DataType::Boolean,
            Self::Date => DataType::Date,
            Self::Timestamp => DataType::Datetime(TimeUnit::Microseconds, None),
        }
    }

    pub fn from_sql(sql_type: &str) -> Self {
        match sql_type.to_ascii_uppercase().as_str() {
            "BOOLEAN" => Self::Boolean,
            "DATE" => Self::Date,
            "TINYINT" | "SMALLINT" | "INTEGER" | "BIGINT" | "HUGEINT" | "UTINYINT"
            | "USMALLINT" | "UINTEGER" | "UBIGINT" | "UHUGEINT" => Self::Integer,
            "FLOAT" | "DOUBLE" => Self::Decimal,
            other if other.starts_with("DECIMAL") => Self::Decimal,
            other if other.starts_with("TIMESTAMP") => Self::Timestamp,
            _ => Self::Text,
        }
    }

    pub fn to_sql(self) -> &'static str {
        match self {
            Self::Text => "VARCHAR",
            Self::Integer => "BIGINT",
            Self::Decimal => "DOUBLE",
            Self::Boolean => "BOOLEAN",
            Self::Date => "DATE",
            Self::Timestamp => "TIMESTAMP",
        }
    }

    /// The narrowest type that can hold the values of both.
    pub fn common(self, other: Self) -> Self {
        use ColumnType::*;
        match (self, other) {
            (a, b) if a == b => a,
            (Integer, Decimal) | (Decimal, Integer) => Decimal,
            (Date, Timestamp) | (Timestamp, Date) => Timestamp,
            _ => Text,
        }
    }
}

/// Reduces a name to what matters when comparing it: `Customer ID` and `customer_id` are equal.
pub fn normalize(name: &str) -> String {
    let reduced: String =
        name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    // Names made of symbols only would otherwise all look the same.
    if reduced.is_empty() { name.to_lowercase() } else { reduced }
}

/// Endings that say a column holds an identifier, without changing what it identifies.
const ID_ENDINGS: [&str; 7] = ["id", "key", "code", "number", "nummer", "nr", "no"];

/// Whether two names plausibly describe the same thing, such as `id` and `customer_id`, or
/// `customer` and `customer_id`.
pub fn related(a: &str, b: &str) -> bool {
    let (a, b) = (normalize(a), normalize(b));
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    let is_id_ending = |rest: &str| ID_ENDINGS.contains(&rest);
    a == b
        || (short.len() >= 2
            && (long.ends_with(short.as_str())
                || long.strip_prefix(short.as_str()).is_some_and(is_id_ending)))
}

/// Hands out names that are unique without regard to case, because DuckDB ignores case.
#[derive(Default)]
pub struct UniqueNames(HashSet<String>);

impl UniqueNames {
    pub fn claim(&mut self, wanted: &str) -> String {
        let mut name = wanted.to_string();
        let mut suffix = 2;
        while !self.0.insert(name.to_lowercase()) {
            name = format!("{wanted}_{suffix}");
            suffix += 1;
        }
        name
    }
}

/// Pairs the names in `incoming` with the ones in `existing`: first exact matches, then normalized
/// ones. Every existing name is used at most once. Returns `incoming -> existing`.
pub fn align<'a>(
    existing: impl IntoIterator<Item = &'a str> + Clone,
    incoming: impl IntoIterator<Item = &'a str> + Clone,
) -> HashMap<String, String> {
    let mut pairs = HashMap::new();
    let mut taken = HashSet::new();
    let rules: [fn(&str) -> String; 2] = [str::to_lowercase, normalize];
    for rule in rules {
        let mut free: HashMap<String, &str> = HashMap::new();
        for name in existing.clone() {
            if !taken.contains(name) {
                free.entry(rule(name)).or_insert(name);
            }
        }
        for name in incoming.clone() {
            if pairs.contains_key(name) {
                continue;
            }
            if let Some(target) = free.remove(&rule(name)) {
                taken.insert(target);
                pairs.insert(name.to_string(), target.to_string());
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_exact_names_before_similar_ones() {
        let pairs = align(["a_b", "ab", "Customer ID"], ["ab", "customer_id", "new"]);
        assert_eq!(pairs["ab"], "ab");
        assert_eq!(pairs["customer_id"], "Customer ID");
        assert!(!pairs.contains_key("new"));
    }

    #[test]
    fn unique_names_ignore_case() {
        let mut names = UniqueNames::default();
        assert_eq!(names.claim("Id"), "Id");
        assert_eq!(names.claim("id"), "id_2");
        assert_eq!(names.claim("ID"), "ID_3");
    }

    #[test]
    fn relates_foreign_keys() {
        assert!(related("id", "customer_id"));
        assert!(related("E-Mail", "email"));
        assert!(related("Customer ID", "customer"));
        assert!(!related("order", "order_date"));
        assert!(!related("name", "amount"));
    }
}
