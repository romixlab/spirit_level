//! Skill folders: a `SKILL.md` that agents load by its name and description, and the references beside it.
//!
//! A skill that does not read is `skill-front-matter`'s finding alone; the lints of its name and description need
//! both and say nothing then.

use crate::text::{find_phrase, prose_source};
use sl_analysis::Context;
use sl_core::{Diagnostic, Span};
use sl_docs::{Kind, Page, walk};
use sl_features::front;
use std::path::Path;
use yaml_rust2::{Yaml, YamlLoader};

pub(crate) fn run(cx: &Context<'_>) {
    each(cx, "skill-front-matter", |s| {
        if let Err(Unread { message, line }) = s.head() {
            let d = Diagnostic::new(
                "skill-front-matter",
                format!("skill:{}", s.rel),
                format!("{}: {message}", s.rel),
            );
            cx.emit(d.span(Span::new(s.rel.clone(), line)).help(
                "start the file with `---`, `name: ...`, `description: ...`, `---`; quote a value that holds a colon and a space",
            ));
        }
    });
    each(cx, "skill-name", |s| name(cx, s));
    each(cx, "skill-description", |s| description(cx, s));
    each(cx, "skill-body-lines", |s| body_lines(cx, s));
    each(cx, "skill-references", |s| references(cx, s));
    each(cx, "skill-blocks", |s| blocks(cx, s));
}

/// One `SKILL.md`
struct Skill {
    /// Its path relative to the project root
    rel: String,
    text: String,
}

/// What an agent reads of a skill before it loads it
struct Head {
    name: String,
    description: String,
}

/// Why the head of a skill cannot be read
struct Unread {
    message: String,
    /// The line of the file it is about
    line: u32,
}

impl From<String> for Unread {
    fn from(message: String) -> Self {
        Self { message, line: 1 }
    }
}

impl Skill {
    /// The skill's folder relative to the root; empty when that is the root itself
    fn folder(&self) -> &str {
        self.rel.rsplit_once('/').map_or("", |(d, _)| d)
    }

    /// A path in the skill's folder, relative to the root
    fn beside(&self, path: &str) -> String {
        match self.folder() {
            "" => path.to_owned(),
            d => format!("{d}/{path}"),
        }
    }

    /// The name and description, or why they cannot be read
    fn head(&self) -> Result<Head, Unread> {
        let (front, _) = front::split(&self.text)
            .ok_or_else(|| "no front matter between `---` lines at the top".to_owned())?;
        let docs = YamlLoader::load_from_str(front).map_err(|e| Unread {
            message: format!("the front matter is not YAML: {}", e.info()),
            // the front matter starts on line 2 of the file
            line: e.marker().line() as u32 + 1,
        })?;
        let doc = docs.first().filter(|d| d.as_hash().is_some());
        let doc = doc.ok_or_else(|| "the front matter is not a map of keys".to_owned())?;
        let value = |key: &str| match &doc[key] {
            Yaml::String(s) if !s.trim().is_empty() => Ok(s.trim().to_owned()),
            Yaml::BadValue | Yaml::Null => Err(format!("the front matter has no `{key}`")),
            _ => Err(format!("`{key}` is not a text")),
        };
        Ok(Head {
            name: value("name")?,
            description: value("description")?,
        })
    }

    /// The span of a front matter key
    fn key(&self, key: &str) -> Span {
        Span::new(
            self.rel.clone(),
            front::line_of(&self.text, key).unwrap_or(1),
        )
    }
}

/// Runs `check` on every skill the lint `id` reads, when it is on
fn each(cx: &Context<'_>, id: &str, check: impl Fn(&Skill)) {
    if !cx.enabled(id) {
        return;
    }
    let p = cx.params(id);
    let members: Vec<&str> = cx.project.packages.iter().map(|k| k.dir.as_str()).collect();
    let root = &cx.project.root;
    for rel in walk::files_with_hidden(root, &members, p.list("files"), p.list("skip")) {
        if let Some(text) = walk::read_page(root, &rel) {
            check(&Skill { rel, text });
        }
    }
}

fn name(cx: &Context<'_>, s: &Skill) {
    let id = "skill-name";
    let Ok(Head { name, .. }) = s.head() else {
        return;
    };
    let emit = |what: &str, message: String, help: &str| {
        cx.emit(
            Diagnostic::new(id, format!("skill:{}:{what}", s.rel), message)
                .span(s.key("name"))
                .help(help),
        );
    };
    let folder = s.folder().rsplit('/').next().unwrap_or("");
    // a skill at the root lies in a folder each checkout names as it likes
    if !folder.is_empty() && folder != name {
        emit(
            "folder",
            format!("the skill `{name}` lies in the folder `{folder}`"),
            "give both one name: agents find a skill by its folder and call it by its name",
        );
    }
    let words = name.split('-').all(|w| {
        !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    });
    if !words {
        emit(
            "form",
            format!("the skill name `{name}` is not lower-case words joined by hyphens"),
            "use a-z, 0-9 and single hyphens between them: `can-logs`",
        );
    }
    let (n, max) = (name.chars().count(), cx.params(id).count("max-chars"));
    if n > max {
        emit(
            "length",
            format!("the skill name has {n} characters (limit {max})"),
            "shorten the name of the skill and of its folder",
        );
    }
}

fn description(cx: &Context<'_>, s: &Skill) {
    let id = "skill-description";
    let Ok(Head {
        name, description, ..
    }) = s.head()
    else {
        return;
    };
    let p = cx.params(id);
    let (n, max) = (description.chars().count(), p.count("max-chars"));
    if n > max {
        cx.emit(
            Diagnostic::new(
                id,
                format!("skill:{}:length", s.rel),
                format!("the description of `{name}` has {n} characters (limit {max})"),
            )
            .span(s.key("description"))
            .metric("characters", n as f64, Some(max as f64))
            .help("keep what it is for and when to use it; the rest goes into the text below"),
        );
    }
    let phrases = p.list("phrases");
    if !phrases.is_empty()
        && !phrases
            .iter()
            .any(|w| !find_phrase(&description, w).is_empty())
    {
        cx.emit(
            Diagnostic::new(
                id,
                format!("skill:{}:when", s.rel),
                format!("the description of `{name}` does not say when to use it"),
            )
            .span(s.key("description"))
            .help(format!(
                "name the requests that need it, after one of: {}",
                phrases.join(", ")
            )),
        );
    }
}

fn body_lines(cx: &Context<'_>, s: &Skill) {
    let id = "skill-body-lines";
    let body = front::split(&s.text).map_or(s.text.as_str(), |(_, b)| b);
    let (n, max) = (body.lines().count(), cx.params(id).count("max-lines"));
    if n > max {
        let first = s.text.lines().count() - n + max + 1;
        cx.emit(
            Diagnostic::new(
                id,
                format!("skill:{}", s.rel),
                format!("{} has {n} lines below its front matter (limit {max})", s.rel),
            )
            .span(Span::new(s.rel.clone(), first as u32))
            .metric("lines", n as f64, Some(max as f64))
            .help("move what only some jobs need into a file of `references/`, and say in SKILL.md when to read it"),
        );
    }
}

/// The files of the references folder, hidden ones left out, relative to the skill's folder
fn reference_files(cx: &Context<'_>, id: &str, s: &Skill) -> Vec<String> {
    let folder = cx.params(id).str("folder");
    let root = cx.project.root.join(s.beside(folder));
    walk::files_with_hidden(&root, &[], &["**".to_owned()], &["**/.*".to_owned()])
        .into_iter()
        .map(|f| format!("{folder}/{f}"))
        .collect()
}

fn references(cx: &Context<'_>, s: &Skill) {
    let id = "skill-references";
    let folder = cx.params(id).str("folder");
    for path in reference_files(cx, id, s) {
        let f = s.beside(&path);
        let (what, message, help) = if path[folder.len() + 1..].contains('/') {
            (
                "deep",
                format!("{path} lies more than one level below SKILL.md"),
                format!(
                    "move it into {folder}/ itself: agents read a deeper file in part or not at all"
                ),
            )
        } else if find_phrase(&s.text, &path).is_empty() {
            (
                "unnamed",
                format!("SKILL.md does not name {path}"),
                "link it from SKILL.md and say when to read it, or delete it: an agent opens only what SKILL.md names".to_owned(),
            )
        } else {
            continue;
        };
        cx.emit(
            Diagnostic::new(id, format!("file:{f}:{what}"), message)
                .span(Span::new(f.clone(), 0))
                .help(help),
        );
    }
    for l in Page::parse(s.rel.clone(), Kind::Reference, &s.text).links {
        let path = l.dest.split(['#', '?']).next().unwrap_or("");
        if l.external() || path.is_empty() || path.starts_with(['/', '~']) {
            continue;
        }
        if !cx.project.exists(&s.beside(path)) {
            cx.emit(
                Diagnostic::new(
                    id,
                    format!("skill:{}:link:{path}", s.rel),
                    format!("SKILL.md links to {path}, which does not exist"),
                )
                .span(Span::new(s.rel.clone(), l.line))
                .help("fix the path or drop the link; paths are relative to SKILL.md"),
            );
        }
    }
}

/// A marker line of a generated block
#[derive(Debug, PartialEq, Eq)]
enum Marker<'a> {
    /// `<!-- text:from commands net part -->`: the tool, and what the block holds
    From(&'a str, &'a str),
    /// `<!-- text:end -->`, or `<!-- text:from-end -->`
    End(&'a str),
}

/// The marker a line is, if it is one: `tool:from ...` or `tool:end` alone in an HTML comment
fn marker(line: &str) -> Option<Marker<'_>> {
    let inner = line.trim().strip_prefix("<!--")?.strip_suffix("-->")?;
    let (tool, rest) = inner.trim().split_once(':')?;
    if tool.is_empty() || !tool.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    match rest.split_once(' ') {
        Some(("from", what)) => Some(Marker::From(tool, what.trim())),
        None if rest == "end" || rest == "from-end" => Some(Marker::End(tool)),
        _ => None,
    }
}

fn blocks(cx: &Context<'_>, s: &Skill) {
    let id = "skill-blocks";
    blocks_of(cx, id, &s.rel, &s.text);
    for path in reference_files(cx, id, s) {
        let f = s.beside(&path);
        if Path::new(&f).extension().is_some_and(|e| e == "md")
            && let Some(text) = walk::read_page(&cx.project.root, &f)
        {
            blocks_of(cx, id, &f, &text);
        }
    }
}

fn blocks_of(cx: &Context<'_>, id: &str, file: &str, text: &str) {
    let emit = |line: u32, what: &str, message: String, help: String| {
        cx.emit(
            Diagnostic::new(id, format!("file:{file}:{what}"), message)
                .span(Span::new(file, line))
                .help(help),
        );
    };
    let unended = |(tool, what, line): (&str, &str, u32)| {
        emit(
            line,
            &format!("from:{what}"),
            format!("the block `{tool}:from {what}` has no end"),
            format!(
                "close it with `<!-- {tool}:end -->`: the generator would write over the text below it"
            ),
        );
    };
    let mut open: Option<(&str, &str, u32)> = None;
    let shown = prose_source(text);
    for (line, n) in shown.lines().zip(1..) {
        match (marker(line), open) {
            (Some(Marker::From(tool, what)), before) => {
                if let Some(b) = before {
                    unended(b);
                }
                open = Some((tool, what, n));
            }
            (Some(Marker::End(tool)), Some((of, ..))) if of == tool => open = None,
            (Some(Marker::End(tool)), _) => emit(
                n,
                &format!("end:{n}"),
                format!("`{tool}:end` ends no block"),
                format!(
                    "drop the line, or put `<!-- {tool}:from ... -->` back above the generated text"
                ),
            ),
            (None, _) => {}
        }
    }
    if let Some(b) = open {
        unended(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers() {
        assert_eq!(
            marker("<!-- text:from commands net part -->"),
            Some(Marker::From("text", "commands net part"))
        );
        assert_eq!(marker("  <!-- text:end -->"), Some(Marker::End("text")));
        assert_eq!(marker("<!-- berc:from-end -->"), Some(Marker::End("berc")));
        for no in [
            "<!-- Blocks between `berc:from` lines are generated -->",
            "<!-- text:covers TOOL-4 -->",
            "<!-- note: text -->",
            "see <!-- text:end -->",
            "<!-- text:from -->",
        ] {
            assert_eq!(marker(no), None, "{no}");
        }
    }
}
