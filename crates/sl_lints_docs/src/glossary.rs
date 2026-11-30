//! `glossary-terms`: a book whose pages mark glossary terms (`[[piece]]`, the book kit's `vhrd_zensical.glossary`
//! extension) marks each term once in every section that uses it, at its first use there.
//!
//! A reader arrives in any section, from search or a link, and finds the card of each term where the section
//! first uses it. Marking every occurrence would underline half of every page, so one mark per section is the rule.
//! The words are matched without regard to sense: "blocks the thread" reads as the term "block", which is why the
//! finding is an estimate and the lint's `ignore` list takes terms that are also everyday words. Inline code and the
//! text of links are not read: no mark can go inside them. A phrase in `ignore` ("points into") hides its own words
//! only.

use crate::GLOSSARY_TERMS;
use sl_analysis::Context;
use sl_core::{Confidence, Diagnostic, Span};
use sl_docs::page::{Item, MarkKind};
use sl_docs::{Book, Page, Selection};
use std::collections::{BTreeMap, BTreeSet};
use vz_core::glossary::Glossary;

pub(crate) fn run(cx: &Context<'_>, book: &Book) {
    let id = GLOSSARY_TERMS.id;
    if !cx.enabled(id) {
        return;
    }
    let g = match book.kit() {
        Ok(settings) => settings.glossary,
        Err(e) => {
            cx.emit(
                Diagnostic::new(
                    id,
                    format!("file:{}", book.file_rel),
                    format!("the book kit's settings do not read: {e}"),
                )
                .span(Span::new(book.file_rel.clone(), 1))
                .help("fix the setting: the book's build fails on it too"),
            );
            return;
        }
    };
    let Some(g) = g else {
        return;
    };
    let glossary = match sl_docs::kit::read_glossary(&cx.project.root, &g.file) {
        Ok(glossary) => glossary,
        Err(e) => {
            cx.emit(
                Diagnostic::new(
                    id,
                    format!("file:{}", g.file),
                    format!("the glossary does not read: {e}"),
                )
                .span(Span::new(g.file.clone(), 1))
                .help("fix the file: the book's build fails on it too"),
            );
            return;
        }
    };
    let words = Words::new(&glossary, cx.config.lint(id).params.list("ignore"));
    for page in book_pages(cx, book) {
        for section in sections(&page) {
            check(cx, &page, &section, &glossary, &words);
        }
    }
}

/// The Markdown pages the book builds
fn book_pages(cx: &Context<'_>, book: &Book) -> Vec<Page> {
    let members: Vec<&str> = cx.project.packages.iter().map(|p| p.dir.as_str()).collect();
    let files = [format!("{}/**/*.md", book.docs_dir)];
    let images = sl_docs::page::ImageRules::default();
    let sel = Selection {
        files: &files,
        skip: &[],
        reference: &[],
        records: &[],
        images: &images,
    };
    let mut pages = sl_docs::pages(&cx.project.root, &members, &sel);
    pages.retain(|p| book.builds(&p.rel));
    pages
}

/// One section: the prose between two headings
struct Section<'a> {
    /// Its heading, empty before the first
    heading: &'a str,
    /// Its prose
    prose: Vec<Para<'a>>,
}

/// One prose item of a section
struct Para<'a> {
    text: &'a str,
    line: u32,
    /// The byte ranges not read as prose: its inline code and link text
    skipped: Vec<(usize, usize)>,
}

fn sections(page: &Page) -> Vec<Section<'_>> {
    let mut out = vec![Section {
        heading: "",
        prose: Vec::new(),
    }];
    for item in &page.items {
        match item {
            Item::Heading { text, .. } => out.push(Section {
                heading: text,
                prose: Vec::new(),
            }),
            Item::Prose {
                text, line, marks, ..
            } => {
                let skipped = marks
                    .iter()
                    .filter(|m| matches!(m.kind, MarkKind::Code | MarkKind::Link))
                    .map(|m| (m.start, m.end))
                    .collect();
                if let Some(s) = out.last_mut() {
                    s.prose.push(Para {
                        text,
                        line: *line,
                        skipped,
                    });
                }
            }
            Item::Code { .. } | Item::Break { .. } => {}
        }
    }
    out
}

/// The forms of the terms judged, longest first, so "content hash" is taken before "hash", and the phrases whose
/// words are no use of a term
struct Words {
    forms: Vec<(String, String)>,
    phrases: Vec<String>,
}

impl Words {
    /// `ignore` holds the names of terms not judged and phrases: an entry that is no term's name is a phrase
    fn new(glossary: &Glossary, ignore: &[String]) -> Self {
        let mut phrases: BTreeSet<String> = ignore
            .iter()
            .map(|e| {
                e.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .filter(|e| !e.is_empty())
            .collect();
        let mut forms = Vec::new();
        let mut named = Vec::new();
        for t in &glossary.terms {
            let name = t.name.to_lowercase();
            if phrases.contains(&name) {
                named.push(name);
            } else {
                forms.extend(t.all_forms().map(|f| (f.to_lowercase(), t.name.clone())));
            }
        }
        for name in named {
            phrases.remove(&name);
        }
        forms.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        Self {
            forms,
            phrases: phrases.into_iter().collect(),
        }
    }

    /// The terms used in `text` outside the `taken` ranges and the phrases, each with the first form written
    fn uses(&self, text: &str, taken: &mut Vec<(usize, usize)>) -> Vec<(String, String)> {
        let lower = text.to_lowercase();
        for phrase in &self.phrases {
            taken.extend(whole_words(&lower, phrase));
        }
        let mut out = Vec::new();
        for (form, term) in &self.forms {
            for (at, end) in whole_words(&lower, form) {
                if taken.iter().any(|&(a, b)| at < b && a < end) {
                    continue;
                }
                taken.push((at, end));
                out.push((term.clone(), text.get(at..end).unwrap_or(form).to_owned()));
            }
        }
        out
    }
}

/// The byte ranges where `needle` stands in `text` as whole words
fn whole_words<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = (usize, usize)> + 'a {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(needle)
        .map(|(at, found)| (at, at + found.len()))
        .filter(move |&(at, end)| {
            !word(text.get(..at).and_then(|s| s.chars().next_back()))
                && !word(text.get(end..).and_then(|s| s.chars().next()))
        })
}

/// The `[[...]]` references in a text outside its skipped ranges: their byte ranges and the term each names
fn references(
    text: &str,
    skipped: &[(usize, usize)],
    glossary: &Glossary,
) -> Vec<(usize, usize, Option<String>)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text
        .get(from..)
        .and_then(|s| s.find("[["))
        .map(|i| i + from)
    {
        let Some(close) = text
            .get(open..)
            .and_then(|s| s.find("]]"))
            .map(|i| i + open)
        else {
            break;
        };
        let end = close + 2;
        if !skipped.iter().any(|&(a, b)| open < b && a < end) {
            let inner = text.get(open + 2..close).unwrap_or("");
            let name = inner.rsplit('|').next().unwrap_or(inner);
            out.push((open, end, glossary.find(name).map(|t| t.name.clone())));
        }
        from = end;
    }
    out
}

/// The terms a section uses and never marks: each with the line and the form of its first use
fn unmarked(
    section: &Section<'_>,
    glossary: &Glossary,
    words: &Words,
) -> BTreeMap<String, (u32, String)> {
    let mut marked = BTreeSet::new();
    let mut unmarked = BTreeMap::new();
    for p in &section.prose {
        let refs = references(p.text, &p.skipped, glossary);
        marked.extend(refs.iter().filter_map(|r| r.2.clone()));
        let mut taken: Vec<(usize, usize)> = p.skipped.clone();
        taken.extend(refs.iter().map(|&(a, b, _)| (a, b)));
        for (term, form) in words.uses(p.text, &mut taken) {
            unmarked.entry(term).or_insert((p.line, form));
        }
    }
    unmarked.retain(|term, _| !marked.contains(term));
    unmarked
}

fn check(cx: &Context<'_>, page: &Page, section: &Section<'_>, glossary: &Glossary, words: &Words) {
    for (term, (line, form)) in unmarked(section, glossary, words) {
        let at = if section.heading.is_empty() {
            "before the first heading".to_owned()
        } else {
            format!("in the section \"{}\"", section.heading)
        };
        cx.emit(
            Diagnostic::new(
                GLOSSARY_TERMS.id,
                format!("{}#{}:{term}", page.rel, section.heading),
                format!("\"{form}\" is the glossary term \"{term}\", never marked {at}"),
            )
            .span(Span::new(page.rel.clone(), line))
            .confidence(Confidence::Estimate)
            .help(format!(
                "write [[{form}]] at its first use in the section, so a reader arriving there finds its card; a word that is not the term here stays, waived, or the term goes into the lint's `ignore` list"
            )),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sl_docs::page::Kind;

    fn glossary() -> Glossary {
        Glossary::parse(
            "[[term]]\nname = \"piece\"\nforms = [\"pieces\"]\nshort = \"x\"\n\n[[term]]\nname = \"content hash\"\nshort = \"x\"\n\n[[term]]\nname = \"hash\"\nshort = \"x\"\n",
        )
        .unwrap()
    }

    #[test]
    fn longer_forms_first_and_whole_words_only() {
        let g = glossary();
        let w = Words::new(&g, &[]);
        let mut taken = Vec::new();
        let uses = w.uses(
            "The Content hash of two pieces, a piecemeal hash.",
            &mut taken,
        );
        let got: Vec<(&str, &str)> = uses.iter().map(|(t, f)| (t.as_str(), f.as_str())).collect();
        assert_eq!(
            got,
            [
                ("content hash", "Content hash"),
                ("piece", "pieces"),
                ("hash", "hash")
            ]
        );
    }

    #[test]
    fn link_text_is_not_a_use() {
        let g = glossary();
        let w = Words::new(&g, &[]);
        let found = |text: &str| {
            let page = Page::parse("p.md", Kind::Guide, text);
            sections(&page)
                .iter()
                .flat_map(|s| unmarked(s, &g, &w))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            found("See [Pieces](pieces.md) and [the hash](#hash).\n"),
            []
        );
        assert_eq!(
            found("See [Pieces](pieces.md).\n\nEach piece ends.\n"),
            [("piece".to_owned(), (3, "piece".to_owned()))]
        );
        assert_eq!(
            found("See [Pieces](pieces.md), where a piece ends.\n"),
            [("piece".to_owned(), (1, "piece".to_owned()))]
        );
    }

    #[test]
    fn an_ignored_phrase_hides_only_its_words() {
        let g =
            Glossary::parse("[[term]]\nname = \"point\"\nforms = [\"points\"]\nshort = \"x\"\n")
                .unwrap();
        let w = Words::new(&g, &["Points  into".to_owned()]);
        let found = |text: &str| {
            let uses = w.uses(text, &mut Vec::new());
            uses.into_iter().map(|(_, form)| form).collect::<Vec<_>>()
        };
        assert_eq!(found("the pointer points into the buffer"), [""; 0]);
        assert_eq!(found("a point on the line"), ["point"]);
        assert_eq!(found("it points into one of two points"), ["points"]);
        assert_eq!(found("it points intolerably"), ["points"]);
        let whole = Words::new(&g, &["Point".to_owned()]);
        assert_eq!(whole.uses("a point, two points", &mut Vec::new()), []);
    }

    #[test]
    fn references_outside_code_name_their_terms() {
        let g = glossary();
        let text = "A [[Pieces]], [[the end|hash]], `[[piece]]` and [[nothing]].";
        let code = vec![(33, 44)];
        let refs = references(text, &code, &g);
        let names: Vec<Option<&str>> = refs.iter().map(|r| r.2.as_deref()).collect();
        assert_eq!(names, [Some("piece"), Some("hash"), None]);
    }
}
