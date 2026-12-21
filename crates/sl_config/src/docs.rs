//! The `[docs]` table: which Markdown files are the project's pages, and which of them are reference pages and
//! records (the docs lints and `spl pages`).
//!
//! ```toml
//! [docs]
//! files = ["**/*.md"]                             # globs of the pages, relative to the root
//! skip = ["**/tests/**"]                         # files left out
//! reference = ["docs/lints/**"]                   # pages read by lookup; every other page is a guide
//! reference-sections = ["Reference"]              # sections of the book's nav whose pages are reference pages
//! records = ["CHANGELOG.md", "**/CHANGELOG.md"]   # records and agent files: no page shape judged
//! language = "en"                                 # default: the book's theme language, else English
//!
//! [docs.site]                    # read a built site's pages in place of their Markdown sources
//! generator = "zola"             # "zola" or "zensical"; default: zensical.toml, else zola.toml or config.toml
//! dir = "public"                 # the built site; default: zola `public`, Zensical `site_dir`
//! content = "main"               # the element holding a page's content: `tag`, `.class` or `tag.class`
//! sources = ["content/**"]       # the Markdown files whose built pages replace them
//! url = "https://example.org"    # the site's own address: a link to it is internal
//! files = ["**/*.html"]          # the pages, relative to `dir`
//! skip = ["404.html"]            # pages left out, relative to `dir`
//! skip-classes = ["v-label"]     # elements whose text is not prose: labels, badges, spec lists
//! cta-classes = ["v-btn"]        # links and buttons that are calls to action: a visual break
//! capture-classes = ["term-fig"] # figures that show a terminal capture: a break, not an image
//!
//! [docs.book]                    # the pages are part of a book another repo builds
//! dir = "docs"                   # the folder of pages that book takes
//! at = "docs/serdes"             # where they stand in the book's repo
//! added = ["conformance.md"]     # pages the book's repo keeps in that folder itself, relative to `at`
//! repo = "../wire_weaver"        # that repo's checkout, relative to this file: its other pages are looked up there
//! checkouts = "~/.cache/ww_book" # the checkouts of the git sources its book_sources.toml names; default: ww_book's
//! ```
//!
//! Without `dir`, `content`, `sources` and `url`, the generator's own settings decide: zola reads `main` from
//! `content/**` and `base_url`; Zensical reads `article` from `docs_dir` and `site_url`.

use crate::error::ConfigError;
use crate::reader::Reader;
use std::path::{Path, PathBuf};

/// The pages when the table names none
const DEFAULT_FILES: &[&str] = &["**/*.md"];
/// The files left out when the table names none: test data
const DEFAULT_SKIP: &[&str] = &["**/tests/**"];
/// The records when the table names none: changelogs, feature trackers and agent files, kept and looked up, never
/// read through
const DEFAULT_RECORDS: &[&str] = &[
    "CHANGELOG.md",
    "**/CHANGELOG.md",
    "FEATURES.md",
    "**/FEATURES.md",
    "features/**",
    "AGENTS.md",
    "**/AGENTS.md",
    "CLAUDE.md",
    "**/CLAUDE.md",
];

/// The nav sections that hold reference pages when the table names none
const DEFAULT_REFERENCE_SECTIONS: &[&str] = &["Reference"];

/// The built pages when the table names none, relative to the site's folder
const DEFAULT_SITE_FILES: &[&str] = &["**/*.html"];
/// The built pages left out when the table names none: the page shown for a missing address
const DEFAULT_SITE_SKIP: &[&str] = &["404.html"];
/// The classes whose text is not prose when the table names none: Zensical's heading anchors, admonition
/// titles, tab labels, edit buttons and page dates
const DEFAULT_SKIP_CLASSES: &[&str] = &[
    "headerlink",
    "admonition-title",
    "tabbed-labels",
    "md-content__button",
    "md-source-file",
];
/// The calls to action when the table names none: Zensical's buttons
const DEFAULT_CTA_CLASSES: &[&str] = &["md-button"];

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// The program that builds the site
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Generator {
    /// zola: `zola.toml` or `config.toml`
    Zola,
    /// Zensical: `zensical.toml`
    Zensical,
}

impl Generator {
    /// `zola`, `zensical`
    pub fn name(self) -> &'static str {
        match self {
            Self::Zola => "zola",
            Self::Zensical => "zensical",
        }
    }
}

/// A built site whose pages are read in place of their Markdown sources; None in a key leaves it to the
/// generator's own settings
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Site {
    /// The generator; None: found from its configuration file
    pub generator: Option<Generator>,
    /// The built site's folder, relative to the root
    pub dir: Option<String>,
    /// The element holding a page's content: `tag`, `.class` or `tag.class`
    pub content: Option<String>,
    /// Globs of the Markdown files whose built pages replace them, relative to the root
    pub sources: Option<Vec<String>>,
    /// The site's own address
    pub url: Option<String>,
    /// Globs of the built pages, relative to `dir`
    pub files: Vec<String>,
    /// Globs of built pages left out, relative to `dir`
    pub skip: Vec<String>,
    /// Classes of elements whose text is not prose
    pub skip_classes: Vec<String>,
    /// Classes of links and buttons that are calls to action
    pub cta_classes: Vec<String>,
    /// Classes of figures that show a terminal capture
    pub capture_classes: Vec<String>,
}

impl Default for Site {
    fn default() -> Self {
        Self {
            generator: None,
            dir: None,
            content: None,
            sources: None,
            url: None,
            files: owned(DEFAULT_SITE_FILES),
            skip: owned(DEFAULT_SITE_SKIP),
            skip_classes: owned(DEFAULT_SKIP_CLASSES),
            cta_classes: owned(DEFAULT_CTA_CLASSES),
            capture_classes: Vec::new(),
        }
    }
}

impl Site {
    fn read(mut r: Reader<'_>, errs: &mut Vec<ConfigError>) -> Self {
        let d = Self::default();
        let generator = match r.opt_str("generator", errs).as_deref() {
            None => None,
            Some("zola") => Some(Generator::Zola),
            Some("zensical") => Some(Generator::Zensical),
            Some(g) => {
                errs.push(r.err(
                    "generator",
                    format!("docs.site.generator is \"{g}\": use \"zola\" or \"zensical\""),
                ));
                None
            }
        };
        let content = r.opt_str("content", errs);
        if let Some(c) = &content
            && !valid_selector(c)
        {
            errs.push(r.err(
                "content",
                format!("docs.site.content is \"{c}\": name a tag, `.class` or `tag.class`"),
            ));
        }
        let site = Self {
            generator,
            dir: r.opt_str("dir", errs),
            content,
            sources: r.opt_list("sources", true, errs),
            url: r.opt_str("url", errs),
            files: r.opt_list("files", true, errs).unwrap_or(d.files),
            skip: r.opt_list("skip", true, errs).unwrap_or(d.skip),
            skip_classes: r
                .opt_list("skip-classes", false, errs)
                .unwrap_or(d.skip_classes),
            cta_classes: r
                .opt_list("cta-classes", false, errs)
                .unwrap_or(d.cta_classes),
            capture_classes: r
                .opt_list("capture-classes", false, errs)
                .unwrap_or_default(),
        };
        if site.files.is_empty() {
            errs.push(r.err(
                "files",
                "docs.site.files is empty: name the pages, or drop the key for the default",
            ));
        }
        r.finish(errs);
        site
    }
}

/// Whether a selector is `tag`, `.class` or `tag.class`
fn valid_selector(s: &str) -> bool {
    let (tag, class) = s.split_once('.').unwrap_or((s, ""));
    let name = |n: &str| {
        n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    !(tag.is_empty() && class.is_empty())
        && name(tag)
        && name(class)
        && (s.contains('.') != class.is_empty())
}

/// Pages that are part of a book another repo builds: `dir` of this repo stands at `at` in that repo, so a link
/// from them to another page of the book resolves there, not here
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Book {
    /// The folder of pages the book takes, relative to the root
    pub dir: String,
    /// Where the folder stands in the book's repo, relative to that repo's root
    pub at: String,
    /// Globs of pages the book's repo keeps in the folder itself, relative to `at`: they are its pages, not `dir`'s
    pub added: Vec<String>,
    /// The book's repo checkout, as written; None: links to its other pages are not looked up
    pub repo: Option<String>,
    /// The folder of the checkouts of the git sources the book's sources manifest names, as written (`~/` is the
    /// home folder); None: where `ww_book` keeps them
    pub checkouts: Option<String>,
    /// The directory a relative `repo` starts from: the directory of the file the table is in
    pub base: PathBuf,
    /// Where the table is written
    pub origin: crate::Origin,
}

impl Book {
    fn read(mut r: Reader<'_>, base: &Path, errs: &mut Vec<ConfigError>) -> Option<Self> {
        let origin = crate::Origin {
            file: r.file.rel.clone(),
            line: r.line(""),
        };
        let mut folder = |key: &str, errs: &mut Vec<ConfigError>| {
            let v = r.str(key, errs)?;
            let v = v.trim_matches('/').to_owned();
            if v.is_empty() || v.split('/').any(|s| s == ".." || s == ".") {
                errs.push(r.err(
                    key,
                    format!(
                        "docs.book.{key} is \"{v}\": name a folder by its path from the repo's root"
                    ),
                ));
                return None;
            }
            Some(v)
        };
        let dir = folder("dir", errs);
        let at = folder("at", errs);
        let added = r.opt_list("added", true, errs).unwrap_or_default();
        let repo = r.opt_str("repo", errs);
        let checkouts = r.opt_str("checkouts", errs);
        r.finish(errs);
        Some(Self {
            dir: dir?,
            at: at?,
            added,
            repo,
            checkouts,
            base: base.to_path_buf(),
            origin,
        })
    }

    /// The path of a page of `dir` inside it (`docs/derive.md` is `derive.md`); None for any other page
    pub fn inside<'p>(&self, rel: &'p str) -> Option<&'p str> {
        below(&self.dir, rel).filter(|r| !r.is_empty())
    }

    /// Where a path of the book's repo is in this repo: below `at` it is a page of `dir`; None for the book's
    /// other pages, those it adds to the folder included
    pub fn local(&self, in_book: &str) -> Option<String> {
        below(&self.at, in_book)
            .filter(|rest| !self.added.iter().any(|g| sl_core::glob::matches(g, rest)))
            .map(|rest| format!("{}/{rest}", self.dir))
    }

    /// The book's repo checkout; None when the table names none
    pub fn checkout(&self) -> Option<PathBuf> {
        self.repo.as_ref().map(|r| self.base.join(r))
    }

    /// The folder of the git sources' checkouts the table names: relative to the file, `~/` from the home folder;
    /// None when it names none, or `~/` and there is no home folder
    pub fn checkouts_dir(&self) -> Option<PathBuf> {
        let c = self.checkouts.as_deref()?;
        match c.strip_prefix("~/") {
            Some(rest) => Some(PathBuf::from(std::env::var_os("HOME")?).join(rest)),
            None => Some(self.base.join(c)),
        }
    }
}

/// `path` relative to `folder` when it is the folder or lies below it
fn below<'p>(folder: &str, path: &'p str) -> Option<&'p str> {
    let rest = path.strip_prefix(folder)?;
    if rest.is_empty() {
        Some(rest)
    } else {
        rest.strip_prefix('/')
    }
}

/// The project's pages
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Docs {
    /// Globs of the pages, relative to the root
    pub files: Vec<String>,
    /// Globs of files left out
    pub skip: Vec<String>,
    /// Globs of the reference pages
    pub reference: Vec<String>,
    /// Titles of the sections of the book's navigation whose pages are reference pages, matched without regard to
    /// case; empty: the navigation says no page's kind
    pub reference_sections: Vec<String>,
    /// Globs of the records: changelogs, feature trackers, agent files
    pub records: Vec<String>,
    /// The language of the pages (`en`); None: the book's theme language, else English
    pub language: Option<String>,
    /// The built site read in place of its Markdown sources: the `[docs.site]` table
    pub site: Option<Site>,
    /// The book of another repo these pages are part of: the `[docs.book]` table
    pub book: Option<Book>,
}

impl Default for Docs {
    fn default() -> Self {
        Self {
            files: owned(DEFAULT_FILES),
            skip: owned(DEFAULT_SKIP),
            reference: Vec::new(),
            reference_sections: owned(DEFAULT_REFERENCE_SECTIONS),
            records: owned(DEFAULT_RECORDS),
            language: None,
            site: None,
            book: None,
        }
    }
}

impl Docs {
    pub(crate) fn read(mut r: Reader<'_>, dir: &Path, errs: &mut Vec<ConfigError>) -> Self {
        let d = Self::default();
        let files = r.opt_list("files", true, errs).unwrap_or(d.files);
        let skip = r.opt_list("skip", true, errs).unwrap_or(d.skip);
        let reference = r.opt_list("reference", true, errs).unwrap_or_default();
        let reference_sections = r
            .opt_list("reference-sections", false, errs)
            .unwrap_or(d.reference_sections);
        let records = r.opt_list("records", true, errs).unwrap_or(d.records);
        let language = r.opt_str("language", errs);
        let site = r.table("site", errs).map(|t| Site::read(t, errs));
        let book = r.table("book", errs).and_then(|t| Book::read(t, dir, errs));
        if files.is_empty() {
            errs.push(r.err(
                "files",
                "docs.files is empty: name the pages, or drop the key for the default",
            ));
        }
        r.finish(errs);
        Self {
            files,
            skip,
            reference,
            reference_sections,
            records,
            language,
            site,
            book,
        }
    }
}
