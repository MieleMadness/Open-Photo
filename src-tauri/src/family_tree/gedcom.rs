//! The text layer of GEDCOM 5.5.1: records, long lines and dates.
//!
//! Reading keeps structure only. What a record means is decided in the import, so
//! nothing here drops or changes a value.
use super::{
    date::{FamilyDate, Qualifier},
    Code, Error,
};
use std::fmt::Write;

pub(super) const UNREADABLE: Error = Error::new(
    Code::InvalidRecord,
    "This is not a complete GEDCOM file that Open-Photo can read. Save it again as GEDCOM 5.5.1 with UTF-8 text.",
);
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
/// Longest piece of text on one line. The standard allows 255 with its tag.
const LINE: usize = 180;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Node {
    pub(super) id: String,
    pub(super) tag: String,
    pub(super) value: String,
    pub(super) children: Vec<Node>,
}

impl Node {
    /// The record a value points to, such as `@I1@`.
    pub(super) fn pointer(&self) -> Option<&str> {
        let inner = self.value.trim().strip_prefix('@')?.strip_suffix('@')?;
        (!inner.is_empty() && !inner.contains('@')).then_some(inner)
    }
    pub(super) fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|child| child.tag == tag)
    }
    /// Text as written by a person. A doubled `@` stands for one.
    pub(super) fn text(&self) -> String {
        self.value.replace("@@", "@").trim().to_owned()
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<String, Error> {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| unit(*pair))
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
    // SQLite measures text only up to a zero character.
    .filter(|text| !text.contains('\0'))
    .ok_or(UNREADABLE)
}

fn line(text: &str) -> Option<(usize, Node)> {
    let (level, rest) = text.split_once(' ')?;
    let level: usize = level.parse().ok().filter(|level| *level < 100)?;
    let mut rest = rest.trim_start();
    let mut id = "";
    if let Some(after) = rest.strip_prefix('@') {
        (id, rest) = after.split_once('@')?;
        rest = rest.trim_start();
    }
    let (tag, value) = rest.split_once(' ').unwrap_or((rest, ""));
    let known = (1..=31).contains(&tag.len())
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    known.then(|| {
        let node = Node {
            id: id.into(),
            tag: tag.to_ascii_uppercase(),
            value: value.into(),
            children: Vec::new(),
        };
        (level, node)
    })
}

/// Every top-level record. A file without its last line was cut short.
pub(super) fn parse(text: &str) -> Result<Vec<Node>, Error> {
    let mut records = Vec::new();
    let mut open: Vec<Node> = Vec::new();
    let mut close = |open: &mut Vec<Node>, level: usize| {
        while open.len() > level {
            let node = open.pop().expect("a deeper record is open");
            match open.last_mut() {
                Some(parent) => parent.children.push(node),
                None => records.push(node),
            }
        }
    };
    for text in text.split(['\r', '\n']) {
        let text = text.trim_start();
        if text.is_empty() {
            continue;
        }
        let (level, node) = line(text).ok_or(UNREADABLE)?;
        close(&mut open, level);
        if open.len() != level {
            return Err(UNREADABLE);
        }
        match (node.tag.as_str(), open.last_mut()) {
            ("CONC", Some(parent)) => parent.value.push_str(&node.value),
            ("CONT", Some(parent)) => {
                parent.value.push('\n');
                parent.value.push_str(&node.value);
            }
            _ => open.push(node),
        }
    }
    close(&mut open, 0);
    let complete = records.first().is_some_and(|first| first.tag == "HEAD")
        && records.last().is_some_and(|last| last.tag == "TRLR");
    complete.then_some(records).ok_or(UNREADABLE)
}

/// Append one value, split over as many lines as it needs.
pub(super) fn write(out: &mut String, level: usize, tag: &str, value: &str) {
    let value = value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\0', "");
    let mut tag = tag;
    let mut depth = level;
    for (row, text) in value.lines().enumerate() {
        if row > 0 {
            (tag, depth) = ("CONT", level + 1);
        }
        let text: Vec<char> = text.replace('@', "@@").chars().collect();
        let mut start = 0;
        loop {
            let mut end = (start + LINE).min(text.len());
            // Other programs may trim a space beside a break or read half of `@@`.
            while end < text.len()
                && end > start + 1
                && [text[end - 1], text[end]]
                    .iter()
                    .any(|letter| letter.is_whitespace() || *letter == '@')
            {
                end -= 1;
            }
            let part: String = text[start..end].iter().collect();
            let gap = if part.is_empty() { "" } else { " " };
            let _ = write!(out, "{depth} {tag}{gap}{part}\r\n");
            start = end;
            if start >= text.len() {
                break;
            }
            (tag, depth) = ("CONC", level + 1);
        }
    }
    if value.is_empty() {
        let _ = write!(out, "{depth} {tag}\r\n");
    }
}

fn day(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let year = |text: &str| {
        let digits =
            (3..=4).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| format!("{text:0>4}"))
    };
    let month = |text: &str| {
        let index = MONTHS.iter().position(|month| *month == text)?;
        Some(format!("{:02}", index + 1))
    };
    match parts[..] {
        [y] => year(y),
        [m, y] => Some(format!("{}-{}", year(y)?, month(m)?)),
        [d, m, y] => {
            let number: u8 = d.parse().ok()?;
            Some(format!("{}-{}-{number:02}", year(y)?, month(m)?))
        }
        _ => None,
    }
}

/// The date, and whether it says exactly what the file says. When it does not, the
/// caller keeps the original words too.
pub(super) fn read_date(text: &str) -> (Option<FamilyDate>, bool) {
    let upper = text.trim().to_uppercase();
    let plain = upper.trim_start_matches("@#DGREGORIAN@").trim();
    let make = |qualifier, start: &str, end: Option<&str>| {
        let end = match end {
            Some(end) => Some(day(end)?),
            None => None,
        };
        Some(FamilyDate {
            qualifier,
            start: day(start)?,
            end,
        })
        .filter(FamilyDate::is_valid)
    };
    let (word, rest) = plain.split_once(' ').unwrap_or(("", plain));
    let range = |mark: &str, exact| match rest.split_once(mark) {
        Some((start, end)) => (make(Qualifier::Between, start, Some(end)), exact),
        None => (None, false),
    };
    let (date, exact) = match word {
        "ABT" => (make(Qualifier::About, rest, None), true),
        "EST" | "CAL" => (make(Qualifier::About, rest, None), false),
        "BEF" => (make(Qualifier::Before, rest, None), true),
        "AFT" => (make(Qualifier::After, rest, None), true),
        "BET" => range(" AND ", true),
        "FROM" => range(" TO ", false),
        _ => (make(Qualifier::Exact, plain, None), true),
    };
    let exact = exact && date.is_some();
    (date, exact)
}

pub(super) fn write_date(date: &FamilyDate) -> String {
    let day = |text: &str| {
        let mut parts = text.split('-');
        let year = parts.next().unwrap_or_default();
        let month = parts
            .next()
            .and_then(|month| MONTHS.get(month.parse::<usize>().ok()?.checked_sub(1)?));
        let day = parts.next().map(|day| day.trim_start_matches('0'));
        [day, month.copied(), Some(year)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let start = day(&date.start);
    match (date.qualifier, &date.end) {
        (Qualifier::Between, Some(end)) => format!("BET {start} AND {}", day(end)),
        (Qualifier::About, _) => format!("ABT {start}"),
        (Qualifier::Before, _) => format!("BEF {start}"),
        (Qualifier::After, _) => format!("AFT {start}"),
        _ => start,
    }
}

/// The stored word of a certainty or kind, for this app's own `_` tags.
pub(super) fn word(value: impl serde::Serialize) -> String {
    let value = serde_json::to_value(value).unwrap_or_default();
    value.as_str().unwrap_or_default().into()
}
pub(super) fn from_word<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(text.trim().into())).ok()
}
