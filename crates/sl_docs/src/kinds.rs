//! What a page's kind comes from.
//!
//! Four sources say it, the first that does decides: the page's own front matter (`kind: reference`), the `records`
//! patterns of the `[docs]` table, the navigation of the book it stands in (a section named `Reference`), and the
//! table's `reference` patterns. A page none of them names is a guide.

use crate::page::Kind;
use crate::walk;
use crate::{Book, page};
use std::path::Path;

/// What said a page's kind
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KindFrom {
    /// The page's front matter
    FrontMatter,
    /// A section of the book's navigation
    Nav,
    /// A path pattern of the `[docs]` table
    Path,
    /// Nothing: a guide by default
    Default,
}

impl KindFrom {
    /// The source in words: `the front matter`, `the nav`, `a path pattern`, `the default`
    pub fn name(self) -> &'static str {
        match self {
            Self::FrontMatter => "the front matter",
            Self::Nav => "the nav",
            Self::Path => "a path pattern",
            Self::Default => "the default",
        }
    }
}

/// A page's kind and what said it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageKind {
    /// The kind
    pub kind: Kind,
    /// What said it
    pub from: KindFrom,
}

impl PageKind {
    /// A kind and its source
    pub fn new(kind: Kind, from: KindFrom) -> Self {
        Self { kind, from }
    }
}

impl Default for PageKind {
    fn default() -> Self {
        Self::new(Kind::Guide, KindFrom::Default)
    }
}

/// A `kind` in a page's front matter that names no kind
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownKind {
    /// The value as written
    pub value: String,
    /// The Markdown file it is in, relative to the project root
    pub file: String,
    /// 1-based line
    pub line: u32,
}

/// Why the navigation of the book another repo builds was not read
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavUnread {
    /// `[docs.book]` names no `repo`
    NoRepo,
    /// The checkout it names is not there
    NoCheckout(String),
    /// The checkout has neither `zensical.toml` nor `mkdocs.yml`
    NoBook(String),
    /// The book's configuration does not parse
    Unreadable(String),
}

impl std::fmt::Display for NavUnread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRepo => write!(f, "`[docs.book]` names no `repo`"),
            Self::NoCheckout(repo) => write!(f, "the book's checkout `{repo}` is not there"),
            Self::NoBook(repo) => write!(
                f,
                "the book's checkout `{repo}` has no zensical.toml or mkdocs.yml"
            ),
            Self::Unreadable(e) => write!(f, "the book's configuration does not read: {e}"),
        }
    }
}

/// The sources outside a page that say its kind
#[derive(Debug, Default)]
pub struct Kinds<'a> {
    /// Globs of the reference pages
    reference: &'a [String],
    /// Globs of the records
    records: &'a [String],
    /// Names of the nav sections whose pages are reference pages
    sections: &'a [String],
    /// The book of this project
    own: Option<Book>,
    /// The book of another repo this project's pages are part of
    other: Option<(&'a sl_config::Book, Result<Book, NavUnread>)>,
}

impl<'a> Kinds<'a> {
    /// Reads the sources the `[docs]` table and the book's navigation give. A book of the project itself that does
    /// not parse says nothing here: the book lints report it.
    pub fn read(root: &Path, docs: &'a sl_config::Docs) -> Self {
        let (own, other) = if docs.reference_sections.is_empty() {
            (None, None)
        } else {
            (
                Book::read(root).ok().flatten(),
                docs.book.as_ref().map(|b| (b, other_book(b))),
            )
        };
        Self {
            reference: &docs.reference,
            records: &docs.records,
            sections: &docs.reference_sections,
            own,
            other,
        }
    }

    /// The kind of a Markdown page, before its front matter
    pub fn of(&self, rel: &str) -> PageKind {
        self.outside(rel, rel)
    }

    /// The kind of a built page: by its Markdown `source` where one is known and by its own path; with a `kind` of
    /// the source's front matter that names none
    pub fn of_built(
        &self,
        root: &Path,
        rel: &str,
        source: Option<&str>,
    ) -> (PageKind, Option<UnknownKind>) {
        let outside = self.outside(rel, source.unwrap_or(rel));
        let Some(source) = source else {
            return (outside, None);
        };
        walk::read_page(root, source).map_or((outside, None), |text| {
            page::front_kind(&text, source).resolve(outside)
        })
    }

    /// Why the navigation of the book that `rel` is part of was not read; None when it was, or the page is in no
    /// other repo's book
    pub fn nav_unread(&self, rel: &str) -> Option<&NavUnread> {
        let (table, book) = self.other.as_ref()?;
        table.inside(rel)?;
        book.as_ref().err()
    }

    /// The kind of the page at `rel` written in the Markdown file `source`, before its front matter. The records
    /// come before the navigation: a changelog listed under Reference stays a list of entries.
    fn outside(&self, rel: &str, source: &str) -> PageKind {
        let any =
            |globs: &[String], path: &str| globs.iter().any(|g| sl_core::glob::matches(g, path));
        if any(self.records, source) || any(self.records, rel) {
            PageKind::new(Kind::Record, KindFrom::Path)
        } else if self.in_reference_section(source) {
            PageKind::new(Kind::Reference, KindFrom::Nav)
        } else if any(self.reference, rel) {
            PageKind::new(Kind::Reference, KindFrom::Path)
        } else {
            PageKind::default()
        }
    }

    /// Whether the navigation lists a page under a section that holds reference pages
    fn in_reference_section(&self, rel: &str) -> bool {
        let marked = |book: &Book, rel: &str| {
            book.sections(rel).iter().any(|s| {
                self.sections
                    .iter()
                    .any(|name| name.to_lowercase() == s.to_lowercase())
            })
        };
        if self.own.as_ref().is_some_and(|b| marked(b, rel)) {
            return true;
        }
        let Some((table, Ok(book))) = &self.other else {
            return false;
        };
        table
            .inside(rel)
            .is_some_and(|inner| marked(book, &format!("{}/{inner}", table.at)))
    }
}

/// The book whose repo `[docs.book]` names, read from its checkout
fn other_book(table: &sl_config::Book) -> Result<Book, NavUnread> {
    let (Some(checkout), Some(repo)) = (table.checkout(), &table.repo) else {
        return Err(NavUnread::NoRepo);
    };
    if !checkout.is_dir() {
        return Err(NavUnread::NoCheckout(repo.clone()));
    }
    Book::read(&checkout)
        .map_err(NavUnread::Unreadable)?
        .ok_or_else(|| NavUnread::NoBook(repo.clone()))
}

/// What a page's front matter says of its kind
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FrontKind {
    /// Nothing
    Unsaid,
    /// This kind
    Said(Kind),
    /// A value that names no kind
    Unknown(UnknownKind),
}

impl FrontKind {
    /// The page's kind: the front matter's, else what the sources outside the page say
    pub(crate) fn resolve(self, outside: PageKind) -> (PageKind, Option<UnknownKind>) {
        match self {
            Self::Unsaid => (outside, None),
            Self::Said(kind) => (PageKind::new(kind, KindFrom::FrontMatter), None),
            Self::Unknown(u) => (outside, Some(u)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch project root, removed when dropped
    struct Root(std::path::PathBuf);

    impl Root {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let dir =
                std::env::temp_dir().join(format!("sl_docs_kinds_{}_{name}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("a folder");
            for (rel, text) in files {
                let f = dir.join(rel);
                std::fs::create_dir_all(f.parent().expect("a parent")).expect("a folder");
                std::fs::write(f, text).expect("a file");
            }
            Self(dir)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("the scratch folder goes");
        }
    }

    const NAV: &str = "[project]\nnav = [\n  { \"Start\" = [\"a.md\"] },\n  { \"reference\" = [{ \"Traits\" = [\"api/b.md\"] }, \"CHANGELOG.md\"] },\n]\n";

    fn docs() -> sl_config::Docs {
        sl_config::Docs {
            reference: vec!["docs/lints/**".to_owned()],
            ..sl_config::Docs::default()
        }
    }

    fn book(repo: Option<&str>, base: &Path) -> sl_config::Book {
        sl_config::Book {
            dir: "docs".to_owned(),
            at: "docs/api".to_owned(),
            added: Vec::new(),
            repo: repo.map(str::to_owned),
            checkouts: None,
            base: base.to_path_buf(),
            origin: sl_config::Origin {
                file: "spirit_level.toml".to_owned(),
                line: 1,
            },
        }
    }

    #[test]
    fn records_before_nav_before_reference_paths() {
        let r = Root::new("own", &[("zensical.toml", NAV)]);
        let d = docs();
        let k = Kinds::read(&r.0, &d);
        let of = |rel: &str| (k.of(rel).kind, k.of(rel).from);
        assert_eq!(of("docs/a.md"), (Kind::Guide, KindFrom::Default));
        assert_eq!(of("docs/api/b.md"), (Kind::Reference, KindFrom::Nav));
        assert_eq!(of("docs/CHANGELOG.md"), (Kind::Record, KindFrom::Path));
        assert_eq!(of("docs/lints/x.md"), (Kind::Reference, KindFrom::Path));
        assert_eq!(of("CHANGELOG.md"), (Kind::Record, KindFrom::Path));
        assert_eq!(k.nav_unread("docs/a.md"), None);
    }

    #[test]
    fn no_section_names_turn_the_nav_off() {
        let r = Root::new("off", &[("zensical.toml", NAV)]);
        let d = sl_config::Docs {
            reference_sections: Vec::new(),
            book: Some(book(None, &r.0)),
            ..docs()
        };
        let k = Kinds::read(&r.0, &d);
        assert_eq!(k.of("docs/api/b.md"), PageKind::default());
        assert_eq!(k.nav_unread("docs/api/b.md"), None);
    }

    #[test]
    fn the_nav_of_another_repos_book() {
        let r = Root::new("other", &[("book/zensical.toml", NAV), ("bare/x.md", "")]);
        let read = |repo: Option<&str>| sl_config::Docs {
            book: Some(book(repo, &r.0)),
            ..docs()
        };
        let d = read(Some("book"));
        let k = Kinds::read(&r.0, &d);
        assert_eq!(k.of("docs/b.md").from, KindFrom::Nav);
        assert_eq!(k.of("docs/a.md"), PageKind::default());
        assert_eq!(k.of("b.md"), PageKind::default());
        assert_eq!(k.nav_unread("docs/b.md"), None);
        for (repo, why) in [
            (None, NavUnread::NoRepo),
            (Some("gone"), NavUnread::NoCheckout("gone".to_owned())),
            (Some("bare"), NavUnread::NoBook("bare".to_owned())),
        ] {
            let d = read(repo);
            let k = Kinds::read(&r.0, &d);
            assert_eq!(k.nav_unread("docs/b.md"), Some(&why));
            assert_eq!(k.nav_unread("README.md"), None);
            assert_eq!(k.of("docs/lints/x.md").from, KindFrom::Path);
        }
    }

    #[test]
    fn a_built_page_takes_its_sources_kind() {
        let r = Root::new(
            "built",
            &[
                ("zensical.toml", NAV),
                ("docs/a.md", "---\nkind: record\n---\n# A\n"),
                ("docs/api/b.md", "# B\n"),
                ("docs/CHANGELOG.md", "# Changelog\n"),
            ],
        );
        let d = docs();
        let k = Kinds::read(&r.0, &d);
        let of = |rel: &str, source: Option<&str>| k.of_built(&r.0, rel, source).0;
        assert_eq!(
            of("site/a/index.html", Some("docs/a.md")),
            PageKind::new(Kind::Record, KindFrom::FrontMatter)
        );
        assert_eq!(
            of("site/api/b/index.html", Some("docs/api/b.md")).from,
            KindFrom::Nav
        );
        assert_eq!(
            of("site/CHANGELOG/index.html", Some("docs/CHANGELOG.md")),
            PageKind::new(Kind::Record, KindFrom::Path)
        );
        assert_eq!(of("docs/lints/x.html", None).from, KindFrom::Path);
    }
}
