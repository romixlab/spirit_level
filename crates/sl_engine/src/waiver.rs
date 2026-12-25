//! Waivers written in the project's own files:
//!
//! - Rust: `// spirit-level: allow(lint-a, lint-b) the reason`
//! - TOML: `# spirit-level: allow(lint) the reason`
//! - Markdown: `<!-- spirit-level: allow(lint) the reason -->`
//! - a commit message: a `Spirit-Level: allow(lint) the reason` trailer, covering that commit
//! - optionally an expiry right after the list: `allow(lint) expires=2027-01-31 the reason` (or `expires=v0.5.0`)
//!
//! At the end of a line a waiver covers that line. On a line of its own it covers the next item: in Rust the whole
//! item, field or statement that follows, from its first doc comment or attribute (where findings are reported,
//! above or below the waiver) to its end; in TOML a table header covers its table; in Markdown the block below
//! (up to the next blank line, a fenced code block whole), and a waiver that is the page's first block (after the
//! front matter) covers the page.

use sl_analysis::due;
use sl_analysis::marked::{self, MARK, Syntax, fence_open};
use sl_core::{Date, Expiry, Version};
use sl_model::Project;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// One waiver comment
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Waiver {
    /// File relative to the project root
    pub file: String,
    /// The line of the comment
    pub line: u32,
    /// The lints it allows
    pub lints: Vec<String>,
    /// Why
    pub reason: String,
    /// When it stops holding
    pub expires: Option<Expiry>,
    /// The lines it covers, inclusive
    pub covers: (u32, u32),
    /// A commit's waiver: the lints that checked its commit, the only ones it can be unused for; None in a file
    pub checked_by: Option<Vec<String>>,
}

/// A waiver written wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// File
    pub file: String,
    /// Line
    pub line: u32,
    /// What is wrong
    pub message: String,
}

/// The waivers of every Rust file and manifest of the project, and the problems found reading them. `resolve` turns
/// a lint's id or code into its id; a waiver keeps the ids.
pub fn collect(
    project: &Project,
    resolve: &dyn Fn(&str) -> Option<&'static str>,
    today: Date,
    version: Option<Version>,
) -> (Vec<Waiver>, Vec<Problem>) {
    let mut ws = Vec::new();
    let mut ps = Vec::new();
    for f in marked::files(project) {
        let extents = f
            .source
            .and_then(|s| s.ast().ok())
            .map(extents)
            .unwrap_or_default();
        let file = Source {
            rel: &f.rel,
            text: &f.text,
            syntax: f.syntax,
            extents: &extents,
        };
        file.waivers(resolve, today, version, &mut ws, &mut ps);
    }
    (ws, ps)
}

/// The lines of the block below an own-line waiver at index `i`: from the next line with content to the line before
/// the next blank one, a fenced code block whole
fn markdown_block(lines: &[&str], i: usize, line: u32) -> (u32, u32) {
    let is_waiver = |l: &str| l.trim_start().starts_with("<!--") && l.contains(MARK);
    let Some(j) =
        (i + 1..lines.len()).find(|&j| !lines[j].trim().is_empty() && !is_waiver(lines[j]))
    else {
        return (line, line);
    };
    let mut end = j;
    if let Some(f) = fence_open(lines[j].trim_start()) {
        end = (j + 1..lines.len())
            .find(|&k| lines[k].trim_start().starts_with(&f))
            .unwrap_or(lines.len() - 1);
    } else {
        while end + 1 < lines.len() && !lines[end + 1].trim().is_empty() {
            end += 1;
        }
    }
    (j as u32 + 1, end as u32 + 1)
}

/// One file's text, as its waivers are read
struct Source<'a> {
    rel: &'a str,
    text: &'a str,
    syntax: Syntax,
    /// The lines of each item of a Rust file
    extents: &'a [(u32, u32)],
}

impl Source<'_> {
    /// Adds the file's waivers to `ws` and those written wrong to `ps`; a dated comment is no waiver
    fn waivers(
        &self,
        resolve: &dyn Fn(&str) -> Option<&'static str>,
        today: Date,
        version: Option<Version>,
        ws: &mut Vec<Waiver>,
        ps: &mut Vec<Problem>,
    ) {
        let lines: Vec<&str> = self.text.lines().collect();
        for m in marked::scan(self.text, self.syntax) {
            if due::parse(m.text).is_some() {
                continue;
            }
            let Some((lints, expires, reason)) =
                allow(m.text, resolve, today, version, &mut |message| {
                    ps.push(Problem {
                        file: self.rel.to_owned(),
                        line: m.line,
                        message,
                    });
                })
            else {
                continue;
            };
            let i = m.line as usize - 1;
            let covers = if !m.own_line {
                (m.line, m.line)
            } else if m.first_block {
                (1, u32::MAX)
            } else {
                match self.syntax {
                    Syntax::Rust => coverage(&lines, i, m.line, true, "//", self.extents),
                    Syntax::Toml => coverage(&lines, i, m.line, false, "#", &[]),
                    Syntax::Markdown => markdown_block(&lines, i, m.line),
                }
            };
            ws.push(Waiver {
                file: self.rel.to_owned(),
                line: m.line,
                lints,
                reason,
                expires,
                covers,
                checked_by: None,
            });
        }
    }
}

/// The lints, expiry and reason of a waiver's text after the marker (`allow(a, b) expires=... reason`); None when
/// it does not hold, its problems passed to `problem`
fn allow(
    rest: &str,
    resolve: &dyn Fn(&str) -> Option<&'static str>,
    today: Date,
    version: Option<Version>,
    problem: &mut dyn FnMut(String),
) -> Option<(Vec<String>, Option<Expiry>, String)> {
    let Some(inner) = rest.strip_prefix("allow(") else {
        problem(format!(
            "a waiver reads `{MARK} allow(lint) reason`, found `{rest}`"
        ));
        return None;
    };
    let Some(close) = inner.find(')') else {
        problem("the waiver's lint list is not closed with `)`".into());
        return None;
    };
    let named: Vec<&str> = inner[..close]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut tail = inner[close + 1..].trim();
    let mut expires = None;
    if let Some(e) = tail.strip_prefix("expires=") {
        let (val, r) = e.split_once(char::is_whitespace).unwrap_or((e, ""));
        match Expiry::parse(val) {
            Some(x) => expires = Some(x),
            None => problem(format!(
                "expires={val} is neither a date (2027-01-31) nor a release (v0.5.0)"
            )),
        }
        tail = r.trim();
    }
    if named.is_empty() {
        problem("the waiver names no lint".into());
        return None;
    }
    let mut lints = Vec::new();
    for name in named {
        match resolve(name) {
            Some(id) => lints.push(id.to_owned()),
            None => problem(format!("the waiver names {name}, which is not a lint")),
        }
    }
    if tail.is_empty() {
        problem(format!(
            "the waiver of {} gives no reason",
            lints.join(", ")
        ));
        return None;
    }
    if let Some(e) = expires
        && e.expired(today, version)
    {
        problem(format!(
            "the waiver of {} expired ({e}): fix the finding and remove it, or renew it with a new reason",
            lints.join(", ")
        ));
        return None;
    }
    Some((lints, expires, tail.to_owned()))
}

/// The waivers in the messages of the commits a lint checked: a `Spirit-Level: allow(lint) reason` trailer covers
/// its whole commit (`commit:<12 hex>`)
pub fn collect_commits(
    project: &Project,
    resolve: &dyn Fn(&str) -> Option<&'static str>,
    today: Date,
    version: Option<Version>,
) -> (Vec<Waiver>, Vec<Problem>) {
    let mut by_hash: std::collections::BTreeMap<&str, (&sl_model::git::Commit, Vec<String>)> =
        std::collections::BTreeMap::new();
    let checked = project.commits_checked();
    for (lint, list) in &checked {
        for c in list.iter() {
            by_hash
                .entry(&c.hash)
                .or_insert((c, Vec::new()))
                .1
                .push(lint.clone());
        }
    }
    let mut ws = Vec::new();
    let mut ps = Vec::new();
    for (c, checked_by) in by_hash.into_values() {
        let (w, p) = of_commit(c, &checked_by, resolve, today, version);
        ws.extend(w);
        ps.extend(p);
    }
    (ws, ps)
}

/// The waivers in the message of one commit, which the lints `checked_by` checked
pub fn of_commit(
    c: &sl_model::git::Commit,
    checked_by: &[String],
    resolve: &dyn Fn(&str) -> Option<&'static str>,
    today: Date,
    version: Option<Version>,
) -> (Vec<Waiver>, Vec<Problem>) {
    let mut ws = Vec::new();
    let mut ps = Vec::new();
    for t in c.trailers(COMMIT_TRAILER) {
        let file = c.file();
        let parsed = allow(&t.value, resolve, today, version, &mut |m| {
            ps.push(Problem {
                file: file.clone(),
                line: t.line,
                message: m,
            });
        });
        if let Some((lints, expires, reason)) = parsed {
            ws.push(Waiver {
                file,
                line: t.line,
                lints,
                reason,
                expires,
                covers: (0, u32::MAX),
                checked_by: Some(checked_by.to_vec()),
            });
        }
    }
    (ws, ps)
}

/// The trailer key of a commit waiver
pub const COMMIT_TRAILER: &str = "Spirit-Level";

/// The lines an own-line waiver at index `i` (line `line`) covers: the next item
fn coverage(
    lines: &[&str],
    i: usize,
    line: u32,
    rust: bool,
    comment: &str,
    extents: &[(u32, u32)],
) -> (u32, u32) {
    let next = (i + 1..lines.len()).find(|&j| {
        let t = lines[j].trim();
        !(t.is_empty()
            || t.starts_with(comment)
            || (rust && t.starts_with("#["))
            || (rust && t.starts_with("#![")))
    });
    match next {
        None => (line, line),
        Some(j) => {
            let n = j as u32 + 1;
            // the run of comment and attribute lines the waiver sits in: an item's span starts at its first
            // doc comment or attribute, which may be above the waiver
            let top = (0..i)
                .rev()
                .take_while(|&k| {
                    let t = lines[k].trim();
                    t.starts_with(comment) || (rust && t.starts_with("#["))
                })
                .last()
                .map_or(line, |k| k as u32 + 1);
            // an item is reported at its first doc comment or attribute, so the cover starts there
            let (start, end) = if rust {
                let inside = || extents.iter().filter(|(s, _)| *s >= top && *s <= n);
                (
                    inside().map(|(s, _)| *s).min().unwrap_or(n).min(n),
                    inside().map(|(_, e)| *e).max().unwrap_or(n).max(n),
                )
            } else if lines[j].trim().starts_with('[') {
                (
                    n,
                    (j + 1..lines.len())
                        .find(|&k| lines[k].trim().starts_with('['))
                        .map_or(lines.len() as u32, |k| k as u32),
                )
            } else {
                (n, n)
            };
            (start, end)
        }
    }
}

/// (first line, last line) of every item, impl item, trait item, field and statement
fn extents(file: &syn::File) -> Vec<(u32, u32)> {
    struct V(Vec<(u32, u32)>);
    impl V {
        fn add<T: Spanned>(&mut self, n: &T) {
            let s = n.span();
            self.0.push((s.start().line as u32, s.end().line as u32));
        }
    }
    impl<'ast> Visit<'ast> for V {
        fn visit_item(&mut self, i: &'ast syn::Item) {
            self.add(i);
            syn::visit::visit_item(self, i);
        }
        fn visit_impl_item(&mut self, i: &'ast syn::ImplItem) {
            self.add(i);
            syn::visit::visit_impl_item(self, i);
        }
        fn visit_trait_item(&mut self, i: &'ast syn::TraitItem) {
            self.add(i);
            syn::visit::visit_trait_item(self, i);
        }
        fn visit_field(&mut self, f: &'ast syn::Field) {
            self.add(f);
            syn::visit::visit_field(self, f);
        }
        fn visit_variant(&mut self, f: &'ast syn::Variant) {
            self.add(f);
            syn::visit::visit_variant(self, f);
        }
        fn visit_stmt(&mut self, s: &'ast syn::Stmt) {
            self.add(s);
            syn::visit::visit_stmt(self, s);
        }
    }
    let mut v = V(Vec::new());
    v.visit_file(file);
    v.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lints the tests know, and one code
    fn resolve(name: &str) -> Option<&'static str> {
        ["a", "x", "x-y", "god-function"]
            .into_iter()
            .find(|id| *id == name)
            .or((name == "S0001").then_some("crate-lines"))
    }

    fn run(rel: &str, text: &str) -> (Vec<Waiver>, Vec<Problem>) {
        let syntax = match std::path::Path::new(rel)
            .extension()
            .and_then(|e| e.to_str())
        {
            Some("rs") => Syntax::Rust,
            Some("md") => Syntax::Markdown,
            _ => Syntax::Toml,
        };
        let extents = if syntax == Syntax::Rust {
            extents(&syn::parse_file(text).unwrap())
        } else {
            Vec::new()
        };
        let (mut w, mut p) = (Vec::new(), Vec::new());
        let file = Source {
            rel,
            text,
            syntax,
            extents: &extents,
        };
        let today = Date::parse("2026-11-13").unwrap();
        file.waivers(&resolve, today, None, &mut w, &mut p);
        (w, p)
    }

    #[test]
    fn rust_waivers_cover_items() {
        let (w, p) = run(
            "a.rs",
            "// spirit-level: allow(god-function) parser state machine, split tracked\n#[inline]\nfn f() {\n    let x = 1;\n}\nstatic A: u8 = 0; // spirit-level: allow(x-y) set once\n",
        );
        assert!(p.is_empty(), "{p:?}");
        assert_eq!(w[0].covers, (2, 5));
        assert_eq!(w[0].lints, vec!["god-function"]);
        assert_eq!(w[1].covers, (6, 6));
        assert_eq!(w[1].reason, "set once");
    }

    #[test]
    fn waiver_inside_a_doc_block_covers_the_item() {
        let (w, _) = run(
            "a.rs",
            "/// Doc\n// spirit-level: allow(x) because\nfn f() {\n    g();\n}\n",
        );
        assert_eq!(w[0].covers, (1, 5));
    }

    /// A waiver above an item's docs, attributes, both or neither covers the item from its first line to its end
    #[test]
    fn waiver_above_docs_and_attributes_covers_the_item() {
        let w = "// spirit-level: allow(x) because\n";
        let items = [
            "/// Doc\nfn f() {\n    g();\n}\n",
            "#[inline]\nfn f() {\n    g();\n}\n",
            "/// Doc\n#[inline]\nfn f() {\n    g();\n}\n",
            "fn f() {\n    g();\n}\n",
        ];
        for item in items {
            let (found, p) = run("a.rs", &format!("{w}{item}"));
            assert!(p.is_empty(), "{p:?}");
            let last = item.lines().count() as u32 + 1;
            assert_eq!(found[0].covers, (2, last), "{item}");
        }
    }

    /// A dated comment is due-comments' own: no waiver, and no waiver written wrong
    #[test]
    fn dated_comments_are_no_waivers() {
        for (rel, text) in [
            (
                "a.rs",
                "// spirit-level: due(2026-01-01) remove f\nfn f() {}\n",
            ),
            ("a.rs", "// spirit-level: due 2026-01-01\nfn f() {}\n"),
            ("Cargo.toml", "# spirit-level: due(2026-01-01) remove it\n"),
            ("a.md", "<!-- spirit-level: due(2026-01-01) remove it -->\n"),
        ] {
            let (w, p) = run(rel, text);
            assert!(p.is_empty() && w.is_empty(), "{text}: {w:?} {p:?}");
        }
    }

    fn run_md(text: &str) -> (Vec<Waiver>, Vec<Problem>) {
        run("a.md", text)
    }

    #[test]
    fn markdown_waivers_cover_line_block_and_page() {
        let (w, p) = run_md(
            "---\ntitle: T\n---\n<!-- spirit-level: allow(a) whole page -->\n\n# H\n\ntext <!-- spirit-level: allow(x) here -->\n\n<!-- spirit-level: allow(x-y) the block -->\nline one\nline two\n\nafter\n",
        );
        assert!(p.is_empty(), "{p:?}");
        assert_eq!(w[0].covers, (1, u32::MAX));
        assert_eq!(w[1].covers, (8, 8));
        assert_eq!(w[2].covers, (11, 12));
    }

    #[test]
    fn markdown_ignores_fences_and_inline_code() {
        let (w, p) = run_md(
            "# H\n\n```md\n<!-- spirit-level: allow(a) shown -->\n```\n\nuse `<!-- spirit-level: allow(a) shown -->` so\n",
        );
        assert!(p.is_empty() && w.is_empty(), "{w:?} {p:?}");
    }

    #[test]
    fn markdown_book_markers_are_no_waivers() {
        let (w, p) = run_md("<!-- spirit-level:crates -->\n| a |\n");
        assert!(p.is_empty() && w.is_empty(), "{w:?} {p:?}");
    }

    #[test]
    fn toml_waiver_covers_table() {
        let (w, _) = run(
            "Cargo.toml",
            "# spirit-level: allow(a) why\n[dependencies]\nx = 1\ny = 2\n[features]\n",
        );
        assert_eq!(w[0].covers, (2, 4));
    }

    #[test]
    fn problems() {
        let (w, p) = run(
            "a.rs",
            "// spirit-level: allow(a)\nfn a() {}\n// spirit-level: allow(nope) r\nfn b() {}\n// spirit-level: allow(a) expires=2026-01-01 old\nfn c() {}\n// spirit-level: deny(a)\n",
        );
        let m: Vec<&str> = p.iter().map(|p| p.message.as_str()).collect();
        assert!(m[0].contains("gives no reason"));
        assert!(m[1].contains("nope, which is not a lint"));
        assert!(m[2].contains("expired"));
        assert!(m[3].contains("a waiver reads"));
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn a_code_names_its_lint() {
        let (w, p) = run(
            "a.rs",
            "// spirit-level: allow(S0001) big on purpose
fn f() {}
",
        );
        assert!(p.is_empty(), "{p:?}");
        assert_eq!(w[0].lints, vec!["crate-lines"]);
    }
}
