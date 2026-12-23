//! Dated comments: `spirit-level: due(2027-01-31) what to do`, written where a waiver is ([`crate::marked`]).
//!
//! ```
//! use sl_analysis::due;
//!
//! let (date, text) = due::parse("due(2027-01-06) remove the 16-bit bundle").unwrap().unwrap();
//! assert_eq!((date.to_string().as_str(), text), ("2027-01-06", "remove the 16-bit bundle"));
//! assert!(due::parse("due(2027-02-30) remove it").unwrap().is_err());
//! assert!(due::parse("allow(crate-lines) a waiver").is_none());
//! ```

use crate::marked::{self, MARK};
use exact_units::Days;
use sl_core::Date;
use sl_model::Project;

/// A comment that says what is to be done from a date on
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    /// File relative to the project root
    pub file: String,
    /// Its line
    pub line: u32,
    /// The workspace crate the file belongs to
    pub krate: Option<String>,
    /// The day it falls due
    pub date: Date,
    /// What is to be done
    pub text: String,
}

impl Due {
    /// Days until it falls due: 0 on the day itself, negative after it
    pub fn days_left(&self, today: Date) -> Days<i64> {
        self.date.since_epoch() - today.since_epoch()
    }
}

/// A dated comment written wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    /// File relative to the project root
    pub file: String,
    /// Its line
    pub line: u32,
    /// The workspace crate the file belongs to
    pub krate: Option<String>,
    /// What is wrong
    pub message: String,
}

/// The dated comments of a project's files, in file order, and those written wrong
pub fn collect(project: &Project) -> (Vec<Due>, Vec<Invalid>) {
    let mut due = Vec::new();
    let mut invalid = Vec::new();
    for f in marked::files(project) {
        for m in marked::scan(&f.text, f.syntax) {
            let krate = f.krate.map(str::to_owned);
            match parse(m.text) {
                None => {}
                Some(Ok((date, text))) => due.push(Due {
                    file: f.rel.clone(),
                    line: m.line,
                    krate,
                    date,
                    text: text.to_owned(),
                }),
                Some(Err(message)) => invalid.push(Invalid {
                    file: f.rel.clone(),
                    line: m.line,
                    krate,
                    message,
                }),
            }
        }
    }
    (due, invalid)
}

/// The date and text of a dated comment, from the text after its marker, or what is wrong with it; None when the
/// comment is not a dated one (its first word is not `due`)
pub fn parse(text: &str) -> Option<Result<(Date, &str), String>> {
    let rest = text.strip_prefix("due")?;
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    let Some((day, what)) = rest.strip_prefix('(').and_then(|r| r.split_once(')')) else {
        return Some(Err(format!(
            "a dated comment reads `{MARK} due(2027-01-31) what to do`, found `{text}`"
        )));
    };
    let Some(date) = Date::parse(day) else {
        return Some(Err(format!(
            "due({day}) names no day of the calendar, written YYYY-MM-DD"
        )));
    };
    let what = what.trim();
    if !what.contains(char::is_alphanumeric) {
        return Some(Err(format!("due({day}) does not say what to do")));
    }
    Some(Ok((date, what)))
}

/// Whether the text of a comment is a valid dated comment, marker included
pub fn is_dated(comment: &str) -> bool {
    comment
        .trim()
        .strip_prefix(MARK)
        .and_then(|t| parse(t.trim()))
        .is_some_and(|r| r.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> String {
        parse(text)
            .expect("a dated comment")
            .expect_err("written wrong")
    }

    #[test]
    fn wrong_forms_dates_and_texts_are_named() {
        for t in ["due 2027-01-06 remove", "due(2027-01-06 remove", "due"] {
            assert!(error(t).contains("a dated comment reads"), "{t}");
        }
        for d in ["2027-02-30", "2027-1-6", "06.01.2027", "", "2027-+1-06"] {
            assert!(
                error(&format!("due({d}) remove")).contains("no day of the calendar"),
                "{d}"
            );
        }
        for t in ["due(2027-01-06)", "due(2027-01-06) :"] {
            assert!(error(t).contains("does not say what to do"), "{t}");
        }
        assert_eq!(parse("duel(2027-01-06) x"), None);
    }

    #[test]
    fn days_left_turn_negative_after_the_day() {
        let due = Due {
            file: "a.rs".to_owned(),
            line: 1,
            krate: None,
            date: Date::parse("2027-01-06").unwrap(),
            text: "remove it".to_owned(),
        };
        let left = |today| due.days_left(Date::parse(today).unwrap()).get();
        assert_eq!(
            [
                left("2026-12-23"),
                left("2027-01-05"),
                left("2027-01-06"),
                left("2027-01-09")
            ],
            [14, 1, 0, -3]
        );
    }

    #[test]
    fn only_a_valid_one_is_dated() {
        assert!(is_dated("spirit-level: due(2027-01-06) remove the shim"));
        assert!(!is_dated("spirit-level: due(2027-01-06)"));
        assert!(!is_dated("due(2027-01-06) remove the shim"));
    }
}
