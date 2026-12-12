//! Page-to-page links: Zensical links by a relative path to the page's Markdown source and rewrites it when it
//! builds the site. `zensical build --strict` checks that a link resolves, but only inside a book; this lint reads
//! the same Markdown pages as the other docs lints, book or not; a built page's links are the generator's.

use crate::book::target;
use sl_analysis::Context;
use sl_config::Book;
use sl_core::{Confidence, Diagnostic, Span};
use sl_docs::Source;
use sl_docs::page::Page;
use sl_docs::sources::{self, Lookup, Sources};
use std::sync::OnceLock;

/// The book's sources manifest, read on the first link that misses the book's checkout: None without one
type Manifest = OnceLock<Result<Option<Sources>, String>>;

pub(crate) fn run(cx: &Context<'_>, pages: &[Page]) {
    let id = "page-links";
    if !cx.enabled(id) {
        return;
    }
    let manifest = Manifest::new();
    for p in pages.iter().filter(|p| p.source == Source::Markdown) {
        for l in p.links.iter().filter(|l| !l.external()) {
            check(cx, id, &manifest, p, &l.dest, l.line);
        }
    }
}

fn check(cx: &Context<'_>, id: &str, manifest: &Manifest, p: &Page, dest: &str, line: u32) {
    let path = dest.split(['#', '?']).next().unwrap_or("");
    if path.is_empty() {
        return;
    }
    if path.starts_with('/') {
        cx.emit(
            Diagnostic::new(
                id,
                format!("{}:{path}", p.rel),
                format!("links to `{path}`, an absolute path from the site root"),
            )
            .span(Span::new(p.rel.clone(), line))
            .help("write it relative to this page: Zensical rewrites a page's own relative path, never an absolute one, when it moves"),
        );
        return;
    }
    if path.to_ascii_lowercase().ends_with(".html") {
        cx.emit(
            Diagnostic::new(
                id,
                format!("{}:{path}", p.rel),
                format!("links to `{path}`, the page Zensical builds, not its source"),
            )
            .span(Span::new(p.rel.clone(), line))
            .help("link to the `.md` file it builds from; Zensical rewrites the path to the built page"),
        );
        return;
    }
    let book = cx.config.docs.book.as_ref();
    let resolved = if let Some((book, inner)) = book.and_then(|b| Some((b, b.inside(&p.rel)?))) {
        // a page another repo's book takes: its links resolve from where it stands there
        let Some(in_book) = target(&format!("{}/{inner}", book.at), dest) else {
            return;
        };
        let Some(local) = book.local(&in_book) else {
            other_page(cx, id, manifest, p, book, (path, &in_book), line);
            return;
        };
        local
    } else {
        let Some(resolved) = target(&p.rel, dest) else {
            return;
        };
        resolved
    };
    if !cx.project.exists(&resolved) {
        cx.emit(
            Diagnostic::new(
                id,
                format!("{}:{path}", p.rel),
                format!("links to `{path}`, which does not exist"),
            )
            .span(Span::new(p.rel.clone(), line))
            .help("fix the path, or drop the link: a reader who follows it finds nothing"),
        );
    }
}

/// A link from a page of `[docs.book]` to another page of that book: looked up in the book's checkout when it is
/// there, then in the repos its sources manifest takes pages from. A miss is a finding when every source that could
/// hold the page was looked at, a candidate when one could not be, or when the book has no manifest.
fn other_page(
    cx: &Context<'_>,
    id: &str,
    manifest: &Manifest,
    p: &Page,
    book: &Book,
    (path, in_book): (&str, &str),
    line: u32,
) {
    let Some(checkout) = book.checkout().filter(|c| c.is_dir()) else {
        return;
    };
    if checkout.join(in_book).exists() {
        return;
    }
    let repo = book.repo.as_deref().unwrap_or_default();
    let lookup = manifest
        .get_or_init(|| Sources::read(&checkout, book.checkouts_dir()))
        .as_ref()
        .map(|m| m.as_ref().map(|s| s.find(in_book)));
    let missing = format!(
        "links to `{path}`, which is `{in_book}` in the book: not in its checkout `{repo}`"
    );
    let (message, confidence, help) = match lookup {
        Ok(Some(Lookup::Found(_))) => return,
        Ok(Some(Lookup::Missing(looked))) if looked.is_empty() => (
            format!(
                "{missing}, and no repo its `{}` lists brings it",
                sources::FILE
            ),
            Confidence::Certain,
            "fix the path, or drop the link: no repo the book takes pages from has it",
        ),
        Ok(Some(Lookup::Missing(looked))) => (
            format!("{missing}, nor in the pages of {}", names(&looked)),
            Confidence::Certain,
            "fix the path, or drop the link: no repo the book takes pages from has it",
        ),
        Ok(Some(Lookup::Unchecked(why))) => (
            format!(
                "{missing}; {} not looked at: {}",
                names(&why.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()),
                why.iter()
                    .map(|(_, w)| w.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            Confidence::Candidate,
            "fix the path if the page moved; fetch the repos the book takes pages from (`cargo fetch` in its checkout) to have the link checked",
        ),
        Ok(None) => (
            missing,
            Confidence::Candidate,
            "fix the path if the page moved; a page the book takes from another repo is not in the checkout and needs nothing",
        ),
        Err(e) => (
            format!("{missing}; its {e}"),
            Confidence::Candidate,
            "fix the path if the page moved; the repos the book takes pages from are not known while its sources manifest cannot be read",
        ),
    };
    cx.emit(
        Diagnostic::new(id, format!("{}:{path}", p.rel), message)
            .span(Span::new(p.rel.clone(), line))
            .confidence(confidence)
            .help(help),
    );
}

/// `a`, `a and b`, `a, b and c`, each in backticks
fn names(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}
