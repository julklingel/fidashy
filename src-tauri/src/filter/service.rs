use crate::core::AppState;
use crate::core::database::{self, find_column, quote};
use crate::core::error::AppResult;
use crate::core::filters::{self, Filter};

/// More values than this are easier to type than to find in a list.
const MAX_CHOICES: usize = 50;

/// Checks filters before they are used, so that a mistake shows where it was made.
pub fn check(state: &AppState, table: &str, filters: &[Filter]) -> AppResult<()> {
    let columns = database::table_columns(&state.db.reader()?, table)?;
    filters::condition(&columns, filters).map(drop)
}

/// Stops reading as soon as there are too many values, so columns with ids are quick as well.
pub fn choices(state: &AppState, table: &str, column: &str) -> AppResult<Option<Vec<String>>> {
    let connection = state.db.reader()?;
    let columns = database::table_columns(&connection, table)?;
    let name = quote(&find_column(&columns, column)?.name);
    let choices: Vec<String> = connection
        .prepare(&format!(
            "SELECT CAST(choice AS VARCHAR) FROM (
                 SELECT DISTINCT {name} AS choice FROM main.{}
                 WHERE CAST({name} AS VARCHAR) != '' LIMIT {}
             ) ORDER BY choice",
            quote(table),
            MAX_CHOICES + 1
        ))?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok((choices.len() <= MAX_CHOICES).then_some(choices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::error::AppError;
    use crate::core::filters::Operator;
    use crate::core::testing;

    #[test]
    fn offers_the_values_of_columns_with_few() {
        let (state, _dir) = testing::state();
        state
            .db
            .writer()
            .execute_batch(
                "CREATE TABLE t AS SELECT range AS id, range % 11 AS month, range / 4 AS rate,
                     CASE range % 4 WHEN 0 THEN 'USD' WHEN 1 THEN 'EUR' WHEN 2 THEN '' END AS currency
                 FROM range(1000)",
            )
            .unwrap();
        let choices = |column| choices(&state, "t", column).unwrap();
        assert_eq!(choices("currency").unwrap(), ["EUR", "USD"]);
        assert_eq!(choices("month").unwrap()[8..], ["8", "9", "10"]);
        assert_eq!(choices("id"), None);
        assert_eq!(choices("rate"), None);
    }

    #[test]
    fn explains_wrong_filters() {
        let (state, _dir) = testing::state();
        state.db.writer().execute_batch("CREATE TABLE t (n INTEGER)").unwrap();
        let check = |column: &str, values: &[&str]| {
            let values = values.iter().map(|value| value.to_string()).collect();
            check(
                &state,
                "t",
                &[Filter { column: column.into(), operator: Operator::Equals, values }],
            )
        };
        assert!(check("n", &["5", "6"]).is_ok());
        assert!(matches!(check("n", &["5", "six"]), Err(AppError::Invalid(_))));
        assert!(matches!(check("n", &[]), Err(AppError::Invalid(_))));
        assert!(matches!(check("gone", &["5"]), Err(AppError::NotFound(_))));
    }
}
