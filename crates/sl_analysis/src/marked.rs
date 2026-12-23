//! The comments a project writes for `spirit_level` itself, found in the files that may hold them: Rust sources, the
//! members' `Cargo.toml` files and Markdown pages.
//!
//! - Rust: `// spirit-level: ...`, a plain line comment (a doc comment only shows one as an example)
//! - TOML: `# spirit-level: ...`
//! - Markdown: `<!-- spirit-level: ... -->` on one line, outside fenced code and inline code
//!
//! What follows the marker is a waiver (`allow(lint) reason`, read by the engine) or a dated comment
//! (`due(2027-01-31) what to do`, [`crate::due`]).

use crate::comments::{CommentKind, comments};
use sl_model::{Project, SourceFile};
use std::borrow::Cow;

/// The marker that starts a comment for `spirit_level`
pub const MARK: &str = "spirit-level:";

/// The words a Markdown marker is read with; any other (`<!-- spirit-level:crates -->`) is the book's own
const WORDS: [&str; 2] = ["allow", "due"];

/// How a file writes its comments
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// `// ...`
    Rust,
    /// `# ...`
    Toml,
    /// `<!-- ... -->`
    Markdown,
}

/// A file with at least one marker in its text
pub struct MarkedFile<'a> {
    /// Path relative to the project root
    pub rel: String,
    /// Its text
    pub text: Cow<'a, str>,
    /// How it writes comments
    pub syntax: Syntax,
    /// The workspace crate it belongs to
    pub krate: Option<&'a str>,
    /// The parsed source, for a Rust file
    pub source: Option<&'a SourceFile>,
}

/// One comment that starts with the marker
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marked<'t> {
    /// Its line (1-based)
    pub line: u32,
    /// Whether nothing else stands on its line
    pub own_line: bool,
    /// Whether only markers stand before it on a Markdown page, after the front matter
    pub first_block: bool,
    /// What follows the marker, trimmed
    pub text: &'t str,
}

/// Every file of the project that holds a marker
pub fn files(project: &Project) -> Vec<MarkedFile<'_>> {
    let mut out = Vec::new();
    for f in project.all_sources().filter(|f| f.text.contains(MARK)) {
        out.push(MarkedFile {
            rel: f.rel.clone(),
            text: Cow::Borrowed(&f.text),
            syntax: Syntax::Rust,
            krate: Some(&f.package),
            source: Some(f),
        });
    }
    let root = (!project.packages.iter().any(|p| p.dir.is_empty()))
        .then_some((&project.root_manifest, None));
    let members = project
        .packages
        .iter()
        .map(|p| (&p.manifest, Some(p.name.as_str())));
    for (t, krate) in members.chain(root).filter(|(t, _)| t.text.contains(MARK)) {
        out.push(MarkedFile {
            rel: t.rel.clone(),
            text: Cow::Borrowed(&t.text),
            syntax: Syntax::Toml,
            krate,
            source: None,
        });
    }
    let dirs: Vec<&str> = project.packages.iter().map(|p| p.dir.as_str()).collect();
    for rel in sl_docs::walk::files(&project.root, &dirs, &["**/*.md".to_owned()], &[]) {
        let Some(text) =
            sl_docs::walk::read_page(&project.root, &rel).filter(|text| text.contains(MARK))
        else {
            continue;
        };
        let krate = project
            .packages
            .iter()
            .filter(|p| !p.dir.is_empty() && rel.starts_with(&format!("{}/", p.dir)))
            .max_by_key(|p| p.dir.len())
            .map(|p| p.name.as_str());
        out.push(MarkedFile {
            rel,
            text: Cow::Owned(text),
            syntax: Syntax::Markdown,
            krate,
            source: None,
        });
    }
    out
}

/// The comments of `text` that start with the marker, in order
pub fn scan(text: &str, syntax: Syntax) -> Vec<Marked<'_>> {
    match syntax {
        Syntax::Rust => in_rust(text),
        Syntax::Toml => in_toml(text),
        Syntax::Markdown => in_markdown(text),
    }
}

fn in_rust(text: &str) -> Vec<Marked<'_>> {
    comments(text)
        .into_iter()
        .filter(|c| c.kind == CommentKind::Line)
        .filter_map(|c| {
            let body = text[c.offset..].lines().next()?.strip_prefix("//")?;
            Some(Marked {
                line: c.line,
                own_line: !c.trailing,
                first_block: false,
                text: body.trim().strip_prefix(MARK)?.trim(),
            })
        })
        .collect()
}

fn in_toml(text: &str) -> Vec<Marked<'_>> {
    text.lines()
        .zip(1..)
        .filter_map(|(l, line)| {
            let (at, _) = l.match_indices('#').find(|(at, _)| !in_string(&l[..*at]))?;
            Some(Marked {
                line,
                own_line: l[..at].trim().is_empty(),
                first_block: false,
                text: l[at + 1..].trim().strip_prefix(MARK)?.trim(),
            })
        })
        .collect()
}

fn in_markdown(text: &str) -> Vec<Marked<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    // no content yet but markers: the next marker on its own line is the page's first block
    let mut first_block = true;
    for (i, l) in lines.iter().enumerate().skip(front_matter_end(&lines)) {
        let t = l.trim_start();
        if let Some(f) = &fence {
            if t.starts_with(f.as_str()) {
                fence = None;
            }
            continue;
        }
        fence = fence_open(t);
        let Some((before, text)) = html_comment(l).filter(|_| fence.is_none()) else {
            first_block &= t.is_empty();
            continue;
        };
        let own_line = before.trim().is_empty();
        first_block &= own_line;
        out.push(Marked {
            line: i as u32 + 1,
            own_line,
            first_block,
            text,
        });
    }
    out
}

/// The text before a line's marker comment and the text after its marker; None for a line without one, a marker in
/// inline code and the book's own markers
fn html_comment(l: &str) -> Option<(&str, &str)> {
    let at = l.find(MARK)?;
    let open = l[..at].rfind("<!--")?;
    let text = l[at + MARK.len()..].trim().strip_suffix("-->")?.trim();
    let plain =
        l[open + 4..at].trim().is_empty() && l[..open].matches('`').count().is_multiple_of(2);
    (plain && WORDS.iter().any(|w| text.starts_with(w))).then_some((&l[..open], text))
}

/// The index of the first line after a page's front matter (0 when it has none)
fn front_matter_end(lines: &[&str]) -> usize {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return 0;
    }
    lines[1..]
        .iter()
        .position(|l| l.trim_end() == "---")
        .map_or(0, |e| e + 2)
}

/// The fence a fenced code block opens with (its run of backticks or tildes), if the line opens one
pub fn fence_open(t: &str) -> Option<String> {
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then(|| c.to_string().repeat(n))
}

/// Whether a position after `prefix` is inside a string literal (an odd count of unescaped quotes before it)
fn in_string(prefix: &str) -> bool {
    let mut n = 0;
    let mut esc = false;
    for c in prefix.chars() {
        match c {
            '\\' if !esc => esc = true,
            '"' if !esc => n += 1,
            _ => esc = false,
        }
        if c != '\\' {
            esc = false;
        }
    }
    n % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, syntax: Syntax) -> Vec<(u32, bool, &str)> {
        scan(text, syntax)
            .into_iter()
            .map(|m| (m.line, m.own_line, m.text))
            .collect()
    }

    #[test]
    fn rust_comments_not_docs_or_strings() {
        let src = "// spirit-level: allow(a) one\nlet u = \"http://x\"; // spirit-level: due(2027-01-06) two\n/// // spirit-level: allow(a) shown\nlet s = r#\"\n// spirit-level: allow(a) text\n\"#;\n// see spirit-level: allow(a) not first\n";
        assert_eq!(
            found(src, Syntax::Rust),
            [(1, true, "allow(a) one"), (2, false, "due(2027-01-06) two")]
        );
    }

    #[test]
    fn toml_comments_not_strings() {
        let src = "# spirit-level: allow(a) one\ncolour = \"#fff\" # spirit-level: due(2027-01-06) two\ns = \"# spirit-level: allow(a) text\"\n# see # spirit-level: allow(a) not first\n";
        assert_eq!(
            found(src, Syntax::Toml),
            [(1, true, "allow(a) one"), (2, false, "due(2027-01-06) two")]
        );
    }

    #[test]
    fn markdown_comments_not_code_or_book_markers() {
        let src = "---\ntitle: T\n---\n<!-- spirit-level: due(2027-01-06) one -->\n<!-- spirit-level: allow(a) two -->\n\n```md\n<!-- spirit-level: allow(a) shown -->\n```\n`<!-- spirit-level: allow(a) shown -->`\n<!-- spirit-level:crates -->\ntext <!-- spirit-level: due(2027-01-06) three -->\n";
        assert_eq!(
            found(src, Syntax::Markdown),
            [
                (4, true, "due(2027-01-06) one"),
                (5, true, "allow(a) two"),
                (12, false, "due(2027-01-06) three")
            ]
        );
        let first: Vec<bool> = scan(src, Syntax::Markdown)
            .iter()
            .map(|m| m.first_block)
            .collect();
        assert_eq!(first, [true, true, false]);
    }
}
