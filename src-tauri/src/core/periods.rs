//! Periods as they are written in filters: `2025`, `2025-Q1`, `2025-03`, the days from
//! `2025-01-15/2025-06-30`, or one that moves on with time like `lastMonth`.

use chrono::{Datelike, Days, Local, Months, NaiveDate};

/// From the first day up to `end`, which is not part of the period.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Period {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl Period {
    /// Reads a period as of today. Returns nothing if the text is none.
    pub fn read(text: &str) -> Option<Self> {
        Self::relative(text, Local::now().date_naive()).or_else(|| Self::fixed(text))
    }

    fn relative(name: &str, today: NaiveDate) -> Option<Self> {
        let month = today.with_day(1)?;
        let quarter = month.with_month(month.month0() / 3 * 3 + 1)?;
        let year = month.with_month(1)?;
        let until_today = |start| Some(Self { start, end: today.succ_opt()? });
        // Today is one of the days.
        let days = |count: u64| until_today(today.checked_sub_days(Days::new(count - 1))?);
        let before = |end: NaiveDate, months| Self::months(end.checked_sub_months(months)?, months);
        match name {
            "last7Days" => days(7),
            "last30Days" => days(30),
            "last90Days" => days(90),
            "last12Months" => until_today(today.succ_opt()?.checked_sub_months(Months::new(12))?),
            "thisMonth" => Self::months(month, Months::new(1)),
            "lastMonth" => before(month, Months::new(1)),
            "thisQuarter" => Self::months(quarter, Months::new(3)),
            "lastQuarter" => before(quarter, Months::new(3)),
            "thisYear" => Self::months(year, Months::new(12)),
            "lastYear" => before(year, Months::new(12)),
            _ => None,
        }
    }

    fn fixed(text: &str) -> Option<Self> {
        if let Some((first, last)) = text.split_once('/') {
            let (start, last) = (day(first)?, day(last)?);
            return (start <= last).then_some(Self { start, end: last.succ_opt()? });
        }
        let (year, part) = match text.split_once('-') {
            Some((year, part)) => (year, Some(part)),
            None => (text, None),
        };
        let year = number(year, 4)?;
        let (month, months) = match part {
            None => (1, 12),
            Some(part) => match part.strip_prefix('Q') {
                Some(quarter) => ((number(quarter, 1)? * 3).checked_sub(2)?, 3),
                None => (number(part, 2)?, 1),
            },
        };
        // Year 0 would be the year 1 BC.
        let start = NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, 1)?;
        (year > 0).then(|| Self::months(start, Months::new(months)))?
    }

    fn months(start: NaiveDate, count: Months) -> Option<Self> {
        Some(Self { start, end: start.checked_add_months(count)? })
    }
}

fn day(text: &str) -> Option<NaiveDate> {
    let mut parts = text.splitn(3, '-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let year = i32::try_from(number(year, 4)?).ok()?;
    NaiveDate::from_ymd_opt(year, number(month, 2)?, number(day, 2)?)
}

fn number(text: &str, digits: usize) -> Option<u32> {
    let is_number = text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(period: Option<Period>) -> String {
        period.map_or("none".into(), |Period { start, end }| format!("{start} {end}"))
    }

    #[test]
    fn reads_fixed_periods() {
        for (period, days) in [
            ("2025", "2025-01-01 2026-01-01"),
            ("2025-Q4", "2025-10-01 2026-01-01"),
            ("2024-02", "2024-02-01 2024-03-01"),
            ("2025-01-15/2025-06-30", "2025-01-15 2025-07-01"),
            ("2025-01-15/2025-01-15", "2025-01-15 2025-01-16"),
        ] {
            assert_eq!(text(Period::read(period)), days);
        }
        for wrong in [
            "",
            "25",
            "0000",
            "2025-",
            "2025-13",
            "2025-Q0",
            "2025-Q5",
            "2025-03-01",
            "2025-02-01/2025-01-01",
            "2025-02-30/2025-03-01",
            "20'5",
        ] {
            assert_eq!(Period::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn relative_periods_follow_the_day() {
        let today = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        for (name, days) in [
            ("last7Days", "2024-02-23 2024-03-01"),
            ("last30Days", "2024-01-31 2024-03-01"),
            ("last12Months", "2023-03-01 2024-03-01"),
            ("thisMonth", "2024-02-01 2024-03-01"),
            ("lastMonth", "2024-01-01 2024-02-01"),
            ("thisQuarter", "2024-01-01 2024-04-01"),
            ("lastQuarter", "2023-10-01 2024-01-01"),
            ("thisYear", "2024-01-01 2025-01-01"),
            ("lastYear", "2023-01-01 2024-01-01"),
        ] {
            assert_eq!(text(Period::relative(name, today)), days, "{name}");
        }
    }
}
