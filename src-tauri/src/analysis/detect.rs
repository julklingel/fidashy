//! Finds the type of every column. A type is only chosen when each value in the whole file can be
//! converted, so an import never loses values.

use polars::prelude::*;

use crate::core::columns::ColumnType;
use crate::core::error::AppResult;
use crate::core::frame::{self, column};

const SAMPLE_ROWS: IdxSize = 2_000;

/// Numbers that are really labels: `+49…`, `00123`, and digits beyond what the type can hold.
const INTEGER_LABEL: &str = r"^(\+|-?0\d)";
const DECIMAL_LABEL: &str = r"^(\+|-?0\d|-?\d{16,}$)";
/// `1.234,56`
const COMMA_DECIMAL: &str = r"^-?(\d{1,3}(\.\d{3})+|\d+)(,\d+)?$";

const DATES: [&str; 4] = ["%Y-%m-%d", "%d.%m.%Y", "%d/%m/%Y", "%m/%d/%Y"];
const TIMESTAMPS: [&str; 7] = [
    "%Y-%m-%d %H:%M:%S%.f",
    "%Y-%m-%dT%H:%M:%S%.f",
    "%Y-%m-%dT%H:%M:%S%.fZ",
    "%Y-%m-%d %H:%M",
    "%d.%m.%Y %H:%M:%S",
    "%d.%m.%Y %H:%M",
    "%d/%m/%Y %H:%M:%S",
];

/// One way to turn text into a typed value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    Integer,
    Decimal,
    CommaDecimal,
    Boolean,
    Date(&'static str),
    Timestamp(&'static str),
}

impl Reading {
    fn all(comma_decimals: bool) -> Vec<Self> {
        let mut readings = vec![Self::Integer, Self::Decimal, Self::Boolean];
        if comma_decimals {
            readings.push(Self::CommaDecimal);
        }
        readings.extend(DATES.map(Self::Date));
        readings.extend(TIMESTAMPS.map(Self::Timestamp));
        readings
    }

    fn kind(self) -> ColumnType {
        match self {
            Self::Integer => ColumnType::Integer,
            Self::Decimal | Self::CommaDecimal => ColumnType::Decimal,
            Self::Boolean => ColumnType::Boolean,
            Self::Date(_) => ColumnType::Date,
            Self::Timestamp(_) => ColumnType::Timestamp,
        }
    }

    /// Converts text, giving null for anything that does not fit.
    pub fn apply(self, text: Expr) -> Expr {
        let dtype = self.kind().to_polars();
        let keep = |condition: Expr, value: Expr| when(condition).then(value).otherwise(lit(NULL));
        let options = |format: &str| StrptimeOptions {
            format: Some(format.into()),
            strict: false,
            exact: true,
            cache: true,
        };
        match self {
            Self::Integer => {
                let label = text.clone().str().contains(lit(INTEGER_LABEL), true);
                keep(label.not(), text.cast(dtype))
            }
            Self::Decimal => {
                let label = text.clone().str().contains(lit(DECIMAL_LABEL), true);
                let number = text.cast(dtype);
                // `nan` and `inf` are words here, not numbers.
                keep(label.not().and(number.clone().is_finite()), number)
            }
            Self::CommaDecimal => {
                let valid = text
                    .clone()
                    .str()
                    .contains(lit(COMMA_DECIMAL), true)
                    .and(text.clone().str().contains(lit(DECIMAL_LABEL), true).not());
                let number = text
                    .str()
                    .replace_all(lit("."), lit(""), true)
                    .str()
                    .replace_all(lit(","), lit("."), true)
                    .cast(dtype);
                keep(valid, number)
            }
            Self::Boolean => {
                let lower = text.str().to_lowercase();
                when(lower.clone().eq(lit("true")))
                    .then(lit(true))
                    .when(lower.eq(lit("false")))
                    .then(lit(false))
                    .otherwise(lit(NULL))
                    .cast(dtype)
            }
            Self::Date(format) => {
                let date = text.str().to_date(options(format));
                keep(is_full_year(date.clone()), date)
            }
            Self::Timestamp(format) => {
                let time = text.str().to_datetime(
                    Some(TimeUnit::Microseconds),
                    None,
                    options(format),
                    lit("raise"),
                );
                keep(is_full_year(time.clone()), time)
            }
        }
    }
}

/// `01.02.24` parses as the year 24, which is never what was meant.
fn is_full_year(value: Expr) -> Expr {
    let year = value.dt().year();
    year.clone().gt_eq(lit(1000)).and(year.lt_eq(lit(9999)))
}

/// Picks a reading for each column of a text-only frame. `None` means the column stays text.
pub fn readings(
    data: &LazyFrame,
    names: &[String],
    comma_decimals: bool,
) -> AppResult<Vec<Option<Reading>>> {
    let all = vec![Reading::all(comma_decimals); names.len()];
    // A small sample rules out most readings, so the full pass has little left to verify.
    let sample = frame::collect(data.clone().limit(SAMPLE_ROWS))?.lazy();
    let plausible = fitting(&sample, names, all)?;
    let fitting = fitting(data, names, plausible)?;
    Ok(fitting.iter().map(|readings| choose(readings)).collect())
}

/// Keeps the readings that convert every value of their column.
fn fitting(
    data: &LazyFrame,
    names: &[String],
    candidates: Vec<Vec<Reading>>,
) -> AppResult<Vec<Vec<Reading>>> {
    let mut checks = Vec::new();
    for (index, (name, readings)) in names.iter().zip(&candidates).enumerate() {
        if readings.is_empty() {
            continue;
        }
        checks.push(column(name).count().alias(format!("{index}")));
        for (position, reading) in readings.iter().enumerate() {
            checks.push(reading.apply(column(name)).count().alias(format!("{index}_{position}")));
        }
    }
    if checks.is_empty() {
        return Ok(candidates);
    }
    let counts = frame::collect(data.clone().select(checks))?;
    candidates
        .into_iter()
        .enumerate()
        .map(|(index, readings)| {
            let mut kept = Vec::new();
            for (position, reading) in readings.into_iter().enumerate() {
                let filled = frame::number(&counts, &index.to_string())?;
                let converted = frame::number(&counts, &format!("{index}_{position}"))?;
                if filled == converted {
                    kept.push(reading);
                }
            }
            Ok(kept)
        })
        .collect()
}

fn choose(readings: &[Reading]) -> Option<Reading> {
    let first = *readings.first()?;
    // An empty column fits everything, which says nothing.
    if readings.contains(&Reading::Integer) && readings.contains(&Reading::Boolean) {
        return None;
    }
    // `03/04/2024` could be March or April. Guessing would corrupt dates without anyone noticing.
    let dates = readings.iter().filter(|r| matches!(r, Reading::Date(_))).count();
    if dates > 1 { None } else { Some(first) }
}
