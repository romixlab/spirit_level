//! The baseline: a committed file of known findings, [`FILE`] at the project root.
//!
//! ```toml
//! reason = "findings from before the time core went to deny"
//!
//! findings = [
//!   { lint = "exact-units-quantity", crate = "a", item = "a::Config::timeout_ms", expires = "2027-06-30" },
//!   { lint = "exact-units-quantity", crate = "a", item = "a::poll", expires = "2027-06-30", reason = "new code" },
//! ]
//! ```
//!
//! An entry is keyed by lint, crate and the finding's `item`, never by line, so moved code stays known. A finding
//! an entry matches is known: it is reported at `warn` at most. A finding no entry matches has its lint's level.
//! Each entry matches one finding; two findings with the same key take two equal lines. An expired entry matches
//! nothing and is a `baseline-invalid` finding; an entry no finding matches is a `baseline-unused` one.
//!
//! The file only shrinks: `spl baseline prune` drops the entries of fixed findings, and `spl baseline write --add`
//! adds new ones, each with its own reason. Entries are sorted, one line per finding, so two branches that fix
//! different findings rarely conflict.

use crate::waiver::Problem;
use sl_core::{Confidence, Date, Diagnostic, Expiry, Level, Version};
use sl_model::TomlFile;
use sl_model::toml_edit::{TableLike, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// The file looked for at the project root
pub const FILE: &str = "spirit_level.baseline.toml";

/// The lints about the baseline itself: their findings are never recorded in it
const OWN_LINTS: &[&str] = &["baseline-invalid", "baseline-unused"];

/// One known finding
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// The lint's id
    pub lint: String,
    /// The crate the finding concerns, when it names one
    pub krate: Option<String>,
    /// The finding's item
    pub item: String,
    /// When it stops being known
    pub expires: Expiry,
    /// Why it was added after the file was written; None: the file's reason
    pub reason: Option<String>,
    /// The line it is written on (0 for an entry not read from the file)
    pub line: u32,
}

impl Entry {
    /// The entry that records `d` as known until `expires`
    pub fn of(d: &Diagnostic, expires: Expiry, reason: Option<String>) -> Self {
        Self {
            lint: d.lint.clone(),
            krate: d.krate.clone(),
            item: d.item.clone(),
            expires,
            reason,
            line: 0,
        }
    }

    /// Whether it is about the finding `d`
    pub fn matches(&self, d: &Diagnostic) -> bool {
        self.lint == d.lint && self.krate == d.krate && self.item == d.item
    }

    /// `lint:item`, the item of a finding about the entry
    pub fn key(&self) -> String {
        format!("{}:{}", self.lint, self.item)
    }

    /// The entry as a message names it: its lint and its item
    pub fn describe(&self) -> String {
        format!("{} `{}`", self.lint, self.item)
    }

    fn line_text(&self) -> String {
        let mut keys = vec![("lint", self.lint.clone())];
        if let Some(k) = &self.krate {
            keys.push(("crate", k.clone()));
        }
        keys.push(("item", self.item.clone()));
        keys.push(("expires", self.expires.to_string()));
        if let Some(r) = &self.reason {
            keys.push(("reason", r.clone()));
        }
        let pairs: Vec<String> = keys
            .iter()
            .map(|(k, v)| format!("{k} = {}", quoted(v)))
            .collect();
        format!("{{ {} }}", pairs.join(", "))
    }
}

fn quoted(s: &str) -> String {
    Value::from(s).to_string()
}

/// Whether a finding may be recorded: not allowed, not a candidate, not capped at warn by its lint, not about the
/// baseline itself. A capped finding never fails, and an entry for it would know the deny past the limit it warns of.
fn recordable(d: &Diagnostic) -> bool {
    d.allowed.is_none()
        && d.confidence != Confidence::Candidate
        && d.at_most.is_none_or(|cap| cap == Level::Deny)
        && !OWN_LINTS.contains(&d.lint.as_str())
}

/// The known findings of a project
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Baseline {
    /// Why the findings were recorded instead of fixed
    pub reason: String,
    /// The entries, sorted
    pub entries: Vec<Entry>,
}

impl Baseline {
    /// A baseline of every recordable finding of `diagnostics`
    pub fn of(diagnostics: &[Diagnostic], reason: String, expires: Expiry) -> Self {
        let mut entries: Vec<Entry> = diagnostics
            .iter()
            .filter(|d| recordable(d))
            .map(|d| Entry::of(d, expires, None))
            .collect();
        entries.sort();
        Self { reason, entries }
    }

    /// Reads [`FILE`] under `root`: None when there is none, with the problems found reading it. An entry written
    /// wrong is left out and is a problem; the others still hold. `resolve` turns a lint's id or code into its id.
    pub fn load(
        root: &Path,
        resolve: &dyn Fn(&str) -> Option<&'static str>,
    ) -> (Option<Self>, Vec<Problem>) {
        match std::fs::read_to_string(root.join(FILE)) {
            Ok(text) => Self::parse(text, resolve),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (None, Vec::new()),
            Err(e) => (None, vec![problem(0, format!("cannot be read: {e}"))]),
        }
    }

    /// Parses the text of [`FILE`]
    pub fn parse(
        text: String,
        resolve: &dyn Fn(&str) -> Option<&'static str>,
    ) -> (Option<Self>, Vec<Problem>) {
        let file = match TomlFile::parse(FILE, text) {
            Ok(f) => f,
            Err(e) => {
                let msg = e.strip_prefix(&format!("{FILE}:")).unwrap_or(&e);
                let (line, msg) = msg
                    .split_once(": ")
                    .and_then(|(l, m)| Some((l.parse().ok()?, m)))
                    .unwrap_or((0, msg));
                return (None, vec![problem(line, msg.to_owned())]);
            }
        };
        let mut ps = Vec::new();
        let root = file.root();
        for (k, _) in root {
            if k != "reason" && k != "findings" {
                ps.push(problem(
                    0,
                    format!("unknown key {k:?}: a baseline has `reason` and `findings`"),
                ));
            }
        }
        let reason = root
            .get("reason")
            .and_then(|r| r.as_str())
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        if reason.is_empty() {
            ps.push(problem(
                1,
                "no reason: say why these findings are recorded instead of fixed".to_owned(),
            ));
        }
        let mut entries = Vec::new();
        match root.get("findings").map(|f| f.as_array()) {
            None => {}
            Some(None) => ps.push(problem(
                0,
                "findings must be an array of inline tables, one per line".to_owned(),
            )),
            Some(Some(arr)) => {
                for v in arr {
                    let line = v.span().map_or(0, |s| file.line_of_offset(s.start));
                    match v.as_inline_table().map(|t| entry(t, line, resolve)) {
                        Some(Ok(e)) => entries.push(e),
                        Some(Err(m)) => ps.push(problem(line, m)),
                        None => ps.push(problem(
                            line,
                            "an entry is an inline table { lint, crate, item, expires }".to_owned(),
                        )),
                    }
                }
            }
        }
        entries.sort();
        (Some(Self { reason, entries }), ps)
    }

    /// For each finding of `diagnostics`, the index of the entry it matches: an entry `live` accepts and no earlier
    /// finding took. A finding that is not [`recordable`] matches none.
    fn assign(
        &self,
        diagnostics: &[Diagnostic],
        live: &dyn Fn(&Entry) -> bool,
    ) -> Vec<Option<usize>> {
        let mut taken = vec![false; self.entries.len()];
        diagnostics
            .iter()
            .map(|d| {
                if !recordable(d) {
                    return None;
                }
                let i = self
                    .entries
                    .iter()
                    .enumerate()
                    .position(|(i, e)| !taken[i] && live(e) && e.matches(d))?;
                taken[i] = true;
                Some(i)
            })
            .collect()
    }

    /// Marks each finding an entry knows and caps it at warn; the findings about the baseline itself: expired
    /// entries (`baseline-invalid`) and, of the lints that ran, entries no finding matches (`baseline-unused`)
    pub fn apply(
        &self,
        diagnostics: &mut [Diagnostic],
        ran: &BTreeSet<String>,
        today: Date,
        version: Option<Version>,
    ) -> Applied {
        let mut out = Applied::default();
        let expired = |e: &Entry| e.expires.expired(today, version);
        let assigned = self.assign(diagnostics, &|e| !expired(e));
        let mut used = vec![false; self.entries.len()];
        for (d, a) in diagnostics.iter_mut().zip(&assigned) {
            if let Some(i) = *a {
                used[i] = true;
                let e = &self.entries[i];
                d.known = Some(e.reason.clone().unwrap_or_else(|| self.reason.clone()));
                d.level = d.level.min(Level::Warn);
            }
        }
        for (e, u) in self.entries.iter().zip(used) {
            if let Expiry::Version(_) = e.expires
                && version.is_none()
            {
                out.invalid.push((e.clone(), "expires at a release, but the project has no version ([workspace.package] or [package] version)".to_owned()));
            } else if expired(e) {
                out.invalid.push((
                    e.clone(),
                    format!(
                        "the entry for {} expired ({}): fix the finding, or give the entry a new expiry",
                        e.describe(),
                        e.expires
                    ),
                ));
            } else if !u && ran.contains(&e.lint) {
                out.unused.push(e.clone());
            }
        }
        out
    }

    /// The entries still in use: those a finding of `diagnostics` matches, expired or not, and those of lints not
    /// in `ran`; the entries dropped
    pub fn prune(&self, diagnostics: &[Diagnostic], ran: &BTreeSet<String>) -> (Self, Vec<Entry>) {
        let assigned = self.assign(diagnostics, &|_| true);
        let mut used = vec![false; self.entries.len()];
        for i in assigned.into_iter().flatten() {
            used[i] = true;
        }
        let (keep, drop): (Vec<_>, Vec<_>) = self
            .entries
            .iter()
            .zip(used)
            .partition(|(e, u)| *u || !ran.contains(&e.lint));
        (
            Self {
                reason: self.reason.clone(),
                entries: keep.into_iter().map(|(e, _)| e.clone()).collect(),
            },
            drop.into_iter().map(|(e, _)| e.clone()).collect(),
        )
    }

    /// Adds an entry for each recordable finding of `diagnostics` that no entry knows; the entries added
    pub fn add(&mut self, diagnostics: &[Diagnostic], reason: &str, expires: Expiry) -> Vec<Entry> {
        let assigned = self.assign(diagnostics, &|_| true);
        let added: Vec<Entry> = diagnostics
            .iter()
            .zip(assigned)
            .filter(|(d, a)| a.is_none() && recordable(d))
            .map(|(d, _)| Entry::of(d, expires, Some(reason.to_owned())))
            .collect();
        self.entries.extend(added.iter().cloned());
        self.entries.sort();
        added
    }

    /// The text of [`FILE`]: the reason, then one sorted line per entry
    pub fn render(&self) -> String {
        let mut lines = vec![
            "# Known findings: `spl check` reports each at warn at most, a new one at its lint's level.".to_owned(),
            "# `spl baseline prune` drops the fixed ones; `spl baseline write --add` adds new ones with a reason."
                .to_owned(),
            format!("reason = {}", quoted(&self.reason)),
            String::new(),
        ];
        if self.entries.is_empty() {
            lines.push("findings = []".to_owned());
        } else {
            lines.push("findings = [".to_owned());
            lines.extend(self.entries.iter().map(|e| format!("  {},", e.line_text())));
            lines.push("]".to_owned());
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

/// What [`Baseline::apply`] found about the baseline itself
#[derive(Clone, Debug, Default)]
pub struct Applied {
    /// Entries that no longer hold, and why
    pub invalid: Vec<(Entry, String)>,
    /// Entries no finding matches
    pub unused: Vec<Entry>,
}

fn problem(line: u32, message: String) -> Problem {
    Problem {
        file: FILE.to_owned(),
        line,
        message,
    }
}

/// One entry of `findings`
fn entry(
    t: &dyn TableLike,
    line: u32,
    resolve: &dyn Fn(&str) -> Option<&'static str>,
) -> Result<Entry, String> {
    let s = |k: &str| t.get(k).and_then(|v| v.as_str()).map(str::to_owned);
    for (k, _) in t.iter() {
        if !["lint", "crate", "item", "expires", "reason"].contains(&k) {
            return Err(format!(
                "unknown key {k:?}: an entry has lint, crate, item, expires and reason"
            ));
        }
    }
    let lint = s("lint").ok_or("an entry needs lint, the lint's id")?;
    let lint = resolve(&lint).ok_or_else(|| format!("{lint:?} names no lint"))?;
    let item = s("item").ok_or("an entry needs item, the finding's item")?;
    let expires = s("expires").ok_or(
        "an entry needs expires: the date or release (\"2027-06-30\", \"v0.6.0\") by which it is fixed",
    )?;
    let expires = Expiry::parse(&expires).ok_or_else(|| {
        format!("expires = {expires:?} is neither a date (2027-06-30) nor a release (v0.6.0)")
    })?;
    let reason = s("reason");
    if reason.as_deref().is_some_and(|r| r.trim().is_empty()) {
        return Err("an entry's reason is empty: say why it was added".to_owned());
    }
    Ok(Entry {
        lint: lint.to_owned(),
        krate: s("crate"),
        item,
        expires,
        reason,
        line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(s: &str) -> Option<&'static str> {
        ["exact-units-quantity", "crate-lines"]
            .into_iter()
            .find(|l| *l == s || (s == "C0033" && *l == "exact-units-quantity"))
    }

    fn finding(lint: &str, krate: &str, item: &str, level: Level) -> Diagnostic {
        let mut d = Diagnostic::new(lint, item, "m").krate(krate);
        d.level = level;
        d
    }

    fn date(s: &str) -> Expiry {
        Expiry::parse(s).expect("a date")
    }

    fn ran() -> BTreeSet<String> {
        ["exact-units-quantity".to_owned()].into()
    }

    const TODAY: Date = Date {
        year: 2026,
        month: 11,
        day: 13,
    };

    #[test]
    fn render_parse_round_trip() {
        let ds = [
            finding("exact-units-quantity", "b", "b::f::t_ms", Level::Deny),
            finding("exact-units-quantity", "a", "a::\"q\"", Level::Warn),
            finding("exact-units-quantity", "a", "a::\"q\"", Level::Warn),
        ];
        let mut b = Baseline::of(&ds, "old code".into(), date("2027-06-30"));
        b.add(
            &[finding("crate-lines", "c", "crate:c", Level::Deny)],
            "split later",
            date("v1.0.0"),
        );
        let text = b.render();
        assert!(
            text.contains(
                "  { lint = \"crate-lines\", crate = \"c\", item = \"crate:c\", expires = \"v1.0.0\", reason = \"split later\" },\n"
            ),
            "{text}"
        );
        let (back, ps) = Baseline::parse(text, &resolve);
        assert!(ps.is_empty(), "{ps:?}");
        let back = back.expect("a baseline");
        assert_eq!(back.reason, "old code");
        let strip = |es: &[Entry]| -> Vec<Entry> {
            es.iter()
                .map(|e| Entry {
                    line: 0,
                    ..e.clone()
                })
                .collect()
        };
        assert_eq!(strip(&back.entries), strip(&b.entries));
        assert_eq!(back.entries[0].line, 6);
    }

    #[test]
    fn a_finding_capped_at_warn_is_never_recorded() {
        let near = finding("crate-lines", "c", "crate:c", Level::Warn).at_most(Level::Warn);
        let b = Baseline::of(std::slice::from_ref(&near), "r".into(), date("2027-06-30"));
        assert!(b.entries.is_empty(), "{:?}", b.entries);
        // an older file that holds one: it knows neither the warning nor the deny past the limit
        let mut b = Baseline::of(&[], "r".into(), date("2027-06-30"));
        b.add(
            &[finding("crate-lines", "c", "crate:c", Level::Deny)],
            "r",
            date("2027-06-30"),
        );
        let mut ds = [near];
        b.apply(&mut ds, &ran(), TODAY, None);
        assert_eq!(ds[0].known, None);
    }

    #[test]
    fn known_new_and_duplicates() {
        let b = Baseline::of(
            &[finding("exact-units-quantity", "a", "a::x", Level::Deny)],
            "r".into(),
            date("2027-06-30"),
        );
        let mut ds = [
            finding("exact-units-quantity", "a", "a::x", Level::Deny),
            finding("exact-units-quantity", "a", "a::x", Level::Deny),
            finding("exact-units-quantity", "a", "a::y", Level::Deny),
        ];
        let out = b.apply(&mut ds, &ran(), TODAY, None);
        assert_eq!(ds[0].level, Level::Warn);
        assert_eq!(ds[0].known.as_deref(), Some("r"));
        // one entry knows one finding: the second with the same key is new
        assert_eq!(ds[1].level, Level::Deny);
        assert_eq!(ds[2].level, Level::Deny);
        assert!(out.invalid.is_empty() && out.unused.is_empty());
    }

    #[test]
    fn expired_and_unused() {
        let b = Baseline {
            reason: "r".into(),
            entries: vec![
                Entry::of(
                    &finding("exact-units-quantity", "a", "a::old", Level::Deny),
                    date("2026-11-13"),
                    None,
                ),
                Entry::of(
                    &finding("exact-units-quantity", "a", "a::gone", Level::Deny),
                    date("2027-01-01"),
                    None,
                ),
                Entry::of(
                    &finding("crate-lines", "a", "crate:a", Level::Deny),
                    date("2027-01-01"),
                    None,
                ),
            ],
        };
        let mut ds = [finding("exact-units-quantity", "a", "a::old", Level::Deny)];
        let out = b.apply(&mut ds, &ran(), TODAY, None);
        assert_eq!(ds[0].level, Level::Deny, "an expired entry knows nothing");
        assert_eq!(out.invalid.len(), 1);
        assert!(
            out.invalid[0].1.contains("expired (2026-11-13)"),
            "{:?}",
            out.invalid
        );
        // crate-lines did not run: its entry is not unused
        let unused: Vec<String> = out.unused.iter().map(Entry::key).collect();
        assert_eq!(unused, ["exact-units-quantity:a::gone"]);
        // prune keeps the expired entry whose finding is still there, and the one of a lint that did not run
        let (kept, dropped) = b.prune(&ds, &ran());
        assert_eq!(kept.entries.len(), 2);
        assert_eq!(dropped[0].item, "a::gone");
    }

    #[test]
    fn add_records_only_new_findings() {
        let mut b = Baseline::of(
            &[finding("exact-units-quantity", "a", "a::x", Level::Deny)],
            "r".into(),
            date("2027-06-30"),
        );
        let mut allowed = finding("exact-units-quantity", "a", "a::z", Level::Deny);
        allowed.allowed = Some("waived".into());
        let added = b.add(
            &[
                finding("exact-units-quantity", "a", "a::x", Level::Deny),
                finding("exact-units-quantity", "a", "a::y", Level::Warn),
                allowed,
            ],
            "new api",
            date("2027-01-01"),
        );
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].item, "a::y");
        assert_eq!(b.entries.len(), 2);
    }

    #[test]
    fn problems_have_lines() {
        let text = "reason = \"r\"\nfindings = [\n  { lint = \"C0033\", item = \"a\", expires = \"2027-01-01\" },\n  { lint = \"nope\", item = \"a\", expires = \"2027-01-01\" },\n  { lint = \"crate-lines\", item = \"a\" },\n]\n";
        let (b, ps) = Baseline::parse(text.to_owned(), &resolve);
        let b = b.expect("a baseline");
        assert_eq!(b.entries.len(), 1);
        assert_eq!(b.entries[0].lint, "exact-units-quantity");
        let got: Vec<(u32, bool)> = ps
            .iter()
            .map(|p| {
                (
                    p.line,
                    p.message.contains("names no lint") || p.message.contains("needs expires"),
                )
            })
            .collect();
        assert_eq!(got, [(4, true), (5, true)]);
        let (b, ps) = Baseline::parse("reason = \nx".to_owned(), &resolve);
        assert!(b.is_none());
        assert_eq!(ps[0].line, 2, "{ps:?}");
    }
}
