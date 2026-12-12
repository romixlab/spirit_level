//! What a page says of its kind: a page laid out to be looked up that nothing calls a reference page, a `kind` in
//! the front matter that names none, and the navigation of another repo's book that was not read.

use sl_analysis::Context;
use sl_core::{Confidence, Diagnostic, Span};
use sl_docs::page::{Kind, Page};
use sl_docs::stats::lookup;
use sl_docs::{KindFrom, Kinds};

const ID: &str = "page-kind";

pub(crate) fn run(cx: &Context<'_>, pages: &[Page], kinds: &Kinds<'_>) {
    if !cx.enabled(ID) {
        return;
    }
    nav_unread(cx, pages, kinds);
    for p in pages {
        if p.kind_unknown.is_some() {
            unknown(cx, p);
        } else if p.kind_from == KindFrom::Default {
            layout(cx, p);
        }
    }
}

/// One finding for the book's navigation, when a page that is no record and has no `kind` of its own needed it
fn nav_unread(cx: &Context<'_>, pages: &[Page], kinds: &Kinds<'_>) {
    let mut unsaid = pages
        .iter()
        .filter(|p| p.kind_from != KindFrom::FrontMatter && p.kind != Kind::Record)
        .filter_map(|p| kinds.nav_unread(&p.rel));
    let Some(why) = unsaid.next() else {
        return;
    };
    let n = 1 + unsaid.count();
    let pages = if n == 1 { "page has" } else { "pages have" };
    cx.emit(
        Diagnostic::new(
            ID,
            "docs.book:nav",
            format!("the book's nav was not read ({why}): {n} {pages} a kind from path patterns alone"),
        )
        .span(Span::new("spirit_level.toml", 0))
        .confidence(Confidence::Candidate)
        .help("check the book's repo out and name it in `repo` of `[docs.book]`, or write `kind: reference` in the front matter of the pages that are looked up"),
    );
}

/// A `kind` in the front matter that is none
fn unknown(cx: &Context<'_>, p: &Page) {
    let Some(u) = &p.kind_unknown else {
        return;
    };
    cx.emit(
        Diagnostic::new(
            ID,
            format!("{}:kind", u.file),
            format!(
                "the front matter's `kind: {}` names no kind of page: the page is judged as a {}",
                u.value,
                p.kind.name()
            ),
        )
        .span(Span::new(u.file.clone(), u.line))
        .help("write `kind: guide`, `kind: reference` or `kind: record`"),
    );
}

/// A guide by default whose layout is a reference page's: a hint, the kind stays
fn layout(cx: &Context<'_>, p: &Page) {
    let params = cx.params(ID);
    let l = lookup(p);
    let min = params.count("min-percent") as f64;
    if p.kind != Kind::Guide
        || l.items + l.tables < params.count("min-items")
        || l.share().get() < min
    {
        return;
    }
    cx.emit(
        Diagnostic::new(
            ID,
            p.rel.clone(),
            format!(
                "probably a reference page, and nothing says its kind: items, tables and code are {:.0} % of it (items {}, tables {}, code blocks {}, paragraphs {})",
                l.share().get(),
                l.items,
                l.tables,
                l.code,
                l.prose
            ),
        )
        .span(Span::new(p.rel.clone(), 1))
        .metric("percent", l.share().get(), Some(min))
        .confidence(Confidence::Candidate)
        .help("write `kind: reference` in its front matter or match its path in `reference` of `[docs]`; `kind: guide` when it is read from start to end"),
    );
}
