//! Partial and approximate dates, as family records give them.
//!
//! A date is a year, a year and month, or a full day, optionally qualified. It is
//! stored as short text, such as `1890`, `about 1890-05` or `between 1890 and 1895`.
//! Nothing is guessed: a missing month or day stays missing.
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Qualifier {
    Exact,
    About,
    Before,
    After,
    Between,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct FamilyDate {
    pub(super) qualifier: Qualifier,
    pub(super) start: String,
    #[serde(default)]
    pub(super) end: Option<String>,
}

type Day = (u16, u8, u8);

/// The first and last day that a year, month or day can mean.
fn span(text: &str) -> Option<(Day, Day)> {
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'-')
    {
        return None;
    }
    let number = |part: &str, digits: usize| {
        (part.len() == digits)
            .then(|| part.parse::<u16>().ok())
            .flatten()
            .filter(|value| *value > 0)
    };
    let mut parts = text.split('-');
    let year = number(parts.next()?, 4)?;
    let Some(month) = parts.next() else {
        return Some(((year, 1, 1), (year, 12, 31)));
    };
    let month = u8::try_from(number(month, 2)?).ok()?;
    // The Gregorian rule. A Julian leap day such as 1700-02-29 needs the detail text.
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    let Some(day) = parts.next() else {
        return Some(((year, month, 1), (year, month, days)));
    };
    let day = u8::try_from(number(day, 2)?).ok()?;
    (day <= days && parts.next().is_none()).then_some(((year, month, day), (year, month, day)))
}

impl FamilyDate {
    /// The possible days, open at one side for `before` and `after`. `about` has
    /// no agreed width, so it rules nothing out.
    fn bounds(&self) -> Option<(Option<Day>, Option<Day>)> {
        let (first, last) = span(&self.start)?;
        match (self.qualifier, &self.end) {
            (Qualifier::Exact, None) => Some((Some(first), Some(last))),
            (Qualifier::About, None) => Some((None, None)),
            (Qualifier::Before, None) => Some((None, Some(first))),
            (Qualifier::After, None) => Some((Some(last), None)),
            (Qualifier::Between, Some(end)) => {
                let (_, end) = span(end)?;
                (first < end).then_some((Some(first), Some(end)))
            }
            _ => None,
        }
    }

    pub(super) fn is_valid(&self) -> bool {
        self.bounds().is_some()
    }

    /// Whether every possible day of `self` comes after every possible day of `other`.
    pub(super) fn certainly_after(&self, other: &Self) -> bool {
        match (self.bounds(), other.bounds()) {
            (Some((Some(first), _)), Some((_, Some(last)))) => first > last,
            _ => false,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let (qualifier, rest) = match text.split_once(' ') {
            None => (Qualifier::Exact, text),
            Some(("about", rest)) => (Qualifier::About, rest),
            Some(("before", rest)) => (Qualifier::Before, rest),
            Some(("after", rest)) => (Qualifier::After, rest),
            Some(("between", rest)) => (Qualifier::Between, rest),
            Some(_) => return None,
        };
        let (start, end) = match rest.split_once(" and ") {
            Some((start, end)) => (start, Some(end.to_owned())),
            None => (rest, None),
        };
        Some(Self {
            qualifier,
            start: start.to_owned(),
            end,
        })
        .filter(Self::is_valid)
    }
}

impl std::fmt::Display for FamilyDate {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self.qualifier {
            Qualifier::Exact => "",
            Qualifier::About => "about ",
            Qualifier::Before => "before ",
            Qualifier::After => "after ",
            Qualifier::Between => "between ",
        })?;
        out.write_str(&self.start)?;
        match &self.end {
            Some(end) => write!(out, " and {end}"),
            None => Ok(()),
        }
    }
}

impl ToSql for FamilyDate {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.to_string().into())
    }
}

impl FromSql for FamilyDate {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::parse(value.as_str()?).ok_or(FromSqlError::InvalidType)
    }
}
