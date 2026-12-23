//! Docs lints: the shape of a page as a reader meets it (long runs of prose, reading time, headings, walls of code,
//! figures for the prose, paragraphs in a row under headings, prose per element, images without alternative text, code
//! without a language), its words (abbreviations, terms, synonyms, passive
//! voice, reading ease) and the practices of a Zensical book (a navigation that names real pages, no page nobody
//! reaches, one title, admonitions that render, a workflow that publishes it). One analysis, [`DOCS`]; the
//! same numbers feed `spl pages` through [`report`]. A built site that `[docs.site]` names is read in place of
//! its Markdown sources by the reading and word lints; the book lints always read the sources.

mod book;
mod glossary;
mod kinds;
mod links;
mod reading;
mod words;

use core::time::Duration;
pub use words::{Synonym, Words};

use sl_analysis::{Analysis, Context, lint};
use sl_config::Config;
use sl_core::{Confidence, Diagnostic, LintMeta, Params, Span};
use sl_docs::page::ImageRules;
use sl_docs::{
    Book, Kind, KindFrom, Kinds, Page, ReadingSpeed, Selection, Site, SiteError, Source, Stats,
};
use sl_model::Project;
use std::collections::BTreeMap;
use std::path::Path;

lint!(PROSE_RUN_WORDS, "D0001", "prose-run-words", "reading", "prose between two visual breaks stays short",
    params: [("max-words", Int, "400", "words of prose a reader meets between two headings, figures, tables or code blocks"),
             ("pages", Choice["all", "guide", "reference"], "\"all\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PAGE_READING_TIME, "D0002", "page-reading-time", "reading", "a guide reads in a bounded time",
    params: [("max-minutes", Float, "10", "minutes a page may take to read"),
             ("wpm", Int, "230", "words read per minute"),
             ("image-first-seconds", Float, "12", "seconds the first figure of a page takes"),
             ("image-min-seconds", Float, "3", "seconds every figure takes at least"),
             ("image-falloff-count", Int, "10", "figures over which the time per figure falls to the floor"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(HEADING_WORDS, "D0003", "heading-words", "reading", "a heading is a short name, not a sentence",
    params: [("max-words", Int, "8", "words a heading may have"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PAGE_HEADINGS, "D0004", "page-headings", "reading", "a long page is divided into sections",
    params: [("min-words", Int, "400", "words of prose from which a page needs a section heading"),
             ("pages", Choice["all", "guide", "reference"], "\"all\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(CODE_WALL, "D0005", "code-wall", "reading", "code comes with prose that explains it",
    params: [("max-lines", Int, "60", "lines of code a reader meets with no prose between them"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PAGE_FIGURES, "D0023", "page-figures", "reading", "a guide has a figure for every so many words of prose",
    params: [("free-words", Int, "500", "words of prose a page may have with no figure"),
             ("words-per-figure", Int, "600", "words of prose above `free-words` for each further figure"),
             ("badges", StrList, "[]", "URL parts that mark an image as a badge, beyond the built-in badge services and `badge.svg` endpoints"),
             ("figures", StrList, "[]", "URL parts that mark an image as a figure whatever else its URL holds, such as a folder of diagrams under a `/badge/` path"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PARAGRAPH_RUN_WORDS, "D0024", "paragraph-run-words", "reading", "paragraphs in a row, headings or not between them, stay short",
    params: [("max-words", Int, "350", "words of paragraphs a reader meets with no list, figure, table or code block between them; headings do not end a run"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PROSE_PER_ELEMENT, "D0025", "prose-per-element", "reading", "a guide sets lists, figures, tables or code among its prose",
    params: [("max-words", Int, "120", "words of prose a page may have per list, figure, table, code block or other element"),
             ("min-words", Int, "300", "words of prose from which a page is judged"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PAGE_KIND, "D0027", "page-kind", "reading", "a page made to be looked up says that it is a reference page",
    params: [("min-percent", Int, "55", "share of a page its items, tables and code make from which it looks like a reference page; an item is a section heading or list item that opens with inline code"),
             ("min-items", Int, "3", "items and tables a page has at least before its layout is judged")],
    needs: [], fix: None);
lint!(IMAGE_ALT, "D0006", "image-alt", "reading", "every image has alternative text",
    params: [], needs: [], fix: None);
lint!(CODE_BLOCK_LANGUAGE, "D0007", "code-block-language", "reading", "every code block names its language",
    params: [], needs: [], fix: None);
lint!(NAV_ENTRIES, "D0008", "nav-entries", "book", "the book's navigation names pages that exist",
    params: [], needs: [], fix: None);
lint!(ORPHAN_PAGES, "D0009", "orphan-pages", "book", "every page of the book is in the navigation or linked from another page",
    params: [], needs: [], fix: None);
lint!(PAGE_TITLE, "D0010", "page-title", "book", "every page of the book has one title",
    params: [], needs: [], fix: None);
lint!(ADMONITION_SYNTAX, "D0011", "admonition-syntax", "book", "admonitions use a type Zensical styles and a body indented four spaces",
    params: [("types", StrList, "[\"note\", \"abstract\", \"info\", \"tip\", \"success\", \"question\", \"warning\", \"failure\", \"danger\", \"bug\", \"example\", \"quote\"]", "the admonition types the book styles")],
    needs: [], fix: None);
lint!(ABBREVIATION_FIRST_USE, "D0012", "abbreviation-first-use", "words", "an abbreviation is one every reader knows or one the book shows the long form of on hover, and prose never spells it out",
    params: [("known", StrList, "[\"ABI\", \"ACK\", \"AES\", \"AI\", \"AMD\", \"API\", \"ASCII\", \"CI\", \"CLI\", \"CPU\", \"CRC\", \"CSS\", \"CSV\", \"DNS\", \"FAQ\", \"FFI\", \"FIFO\", \"GB\", \"GPS\", \"GPU\", \"GUI\", \"HTML\", \"HTTP\", \"HTTPS\", \"IBM\", \"ID\", \"IDE\", \"IO\", \"IP\", \"IPC\", \"ISO\", \"JPEG\", \"JSON\", \"KB\", \"LAN\", \"LED\", \"LIFO\", \"MB\", \"MIME\", \"NACK\", \"NTP\", \"OK\", \"OS\", \"PC\", \"PCB\", \"PDF\", \"PNG\", \"PR\", \"RAM\", \"README\", \"REST\", \"ROM\", \"RPC\", \"RSA\", \"SDK\", \"SHA\", \"SQL\", \"SSD\", \"SSH\", \"SVG\", \"TB\", \"TCP\", \"TLS\", \"TOML\", \"UDP\", \"UI\", \"URI\", \"URL\", \"USB\", \"UTC\", \"UTF\", \"UUID\", \"VM\", \"VPN\", \"WAN\", \"XML\", \"YAML\"]", "abbreviations every reader knows: written plain, no long form, no tooltip"),
             ("also-known", StrListAdded, "[]", "more abbreviations every reader of the project knows, added to `known` and to what the tiers add"),
             ("pages", Choice["all", "guide", "reference"], "\"all\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(TERM_BEFORE_DEFINITION, "D0013", "term-before-definition", "words", "a page defines a term before it uses it",
    params: [("ignore", StrList, "[\"note\", \"tip\", \"warning\", \"important\", \"example\", \"why\", \"how\", \"not\", \"never\", \"only\", \"always\", \"must\", \"no\", \"all\", \"none\", \"do\", \"don't\"]", "bold words that stress or label and define nothing"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(TERM_SYNONYMS, "D0014", "term-synonyms", "words", "one concept has one name",
    params: [("words", StrList, "[\"directory, folder\", \"sign in, log in\", \"email, e-mail\"]", "each entry is one concept's names separated by commas, the preferred first"),
             ("across", Choice["page", "all"], "\"page\"", "names compared on each page, or across all pages"),
             ("pages", Choice["all", "guide", "reference"], "\"all\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PASSIVE_VOICE, "D0015", "passive-voice", "words", "a guide says who does what: few passive sentences",
    params: [("max-percent", Float, "25", "percent of a page's sentences that may read as passive"),
             ("min-sentences", Int, "10", "sentences from which a page is judged"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(READING_EASE, "D0016", "reading-ease", "words", "a guide reads easily: short sentences of short words",
    params: [("min-score", Float, "30", "the lowest Flesch reading ease a page may score (0 hard, 100 easy)"),
             ("min-sentences", Int, "10", "sentences from which a page is judged"),
             ("pages", Choice["all", "guide", "reference"], "\"guide\"", "the kinds of page judged")],
    needs: [], fix: None);
lint!(PAGE_LINKS, "D0021", "page-links", "links", "a link between pages is a relative path to a Markdown file that exists",
    params: [], needs: [], fix: None);
lint!(BOOK_BUILD_STAMP, "D0017", "book-build-stamp", "book", "the book's footer shows the crate's version, commit and build age",
    params: [("partial", Str, "\"partials/copyright.html\"", "the override template, relative to the theme's custom_dir, that is expected to carry the footer's build stamp"),
             ("marker", Str, "\"stamp\"", "text that marks a build stamp in the partial, an extra_javascript file or the built site's index.html"),
             ("age-marker", Str, "\"ago\"", "text that marks the stamp showing the build's age from the reader's own clock, beside the absolute build time")],
    needs: [], fix: None);
lint!(README_INDEX_CLASH, "D0018", "readme-index-clash", "book", "no docs folder holds both README.md and index.md",
    params: [], needs: [], fix: None);
lint!(THEME_FEATURE_CONFLICTS, "D0019", "theme-feature-conflicts", "book", "theme features that exclude each other are not both on",
    params: [("pairs", StrList, "[\"navigation.prune, navigation.expand\", \"navigation.indexes, toc.integrate\"]", "theme features Zensical does not support together, each entry \"a, b\""),
             ("needs-site-url", StrList, "[\"navigation.instant\"]", "theme features that need project.site_url set, since they rely on the generated sitemap.xml")],
    needs: [], fix: None);
lint!(ZENSICAL_KEYS, "D0020", "zensical-keys", "book", "zensical.toml names only keys Zensical reads",
    params: [("known", StrList, "[\"site_name\", \"site_dir\", \"docs_dir\", \"site_url\", \"site_description\", \"site_author\", \"use_directory_urls\", \"strict\", \"dev_addr\", \"copyright\", \"watch\", \"exclude_docs\", \"draft_docs\", \"not_in_nav\", \"remote_branch\", \"remote_name\", \"repo_url\", \"repo_name\", \"edit_uri_template\", \"edit_uri\", \"extra_css\", \"extra_templates\", \"extra_javascript\", \"nav\", \"validation\", \"validation.*\", \"extra\", \"extra.*\", \"markdown_extensions\", \"markdown_extensions.*\", \"plugins\", \"plugins.*\", \"theme\", \"theme.name\", \"theme.custom_dir\", \"theme.variant\", \"theme.language\", \"theme.direction\", \"theme.features\", \"theme.favicon\", \"theme.logo\", \"theme.font\", \"theme.font.text\", \"theme.font.code\", \"theme.icon\", \"theme.icon.logo\", \"theme.icon.edit\", \"theme.icon.view\", \"theme.icon.top\", \"theme.icon.share\", \"theme.icon.menu\", \"theme.icon.alternate\", \"theme.icon.search\", \"theme.icon.close\", \"theme.icon.previous\", \"theme.icon.next\", \"theme.icon.repo\", \"theme.icon.annotation\", \"theme.icon.tag\", \"theme.icon.admonition\", \"theme.icon.admonition.*\", \"theme.icon.blog\", \"theme.icon.blog.back\", \"theme.icon.blog.date\", \"theme.icon.blog.date_updated\", \"theme.icon.blog.categories\", \"theme.icon.blog.readtime\", \"theme.palette\", \"theme.palette.media\", \"theme.palette.scheme\", \"theme.palette.primary\", \"theme.palette.accent\", \"theme.palette.toggle\", \"theme.palette.toggle.icon\", \"theme.palette.toggle.name\"]", "dotted key paths zensical.toml may use, read from Zensical's own configuration code; a path ending `.*` accepts any key below it (a plugin's options, a reader-chosen admonition icon map)")],
    needs: [], fix: None);
lint!(GLOSSARY_TERMS, "D0026", "glossary-terms", "book", "a book that marks glossary terms marks each once in every section that uses it",
    params: [("ignore", StrList, "[]", "a term's name: the term needs no mark (an everyday word the glossary also defines); any other entry is a phrase (`points into`) whose words are no use of a term")],
    needs: [], fix: None);
lint!(BOOK_DEPLOY, "D0022", "book-deploy", "book", "a book with a site_url is built strict and published with actions/deploy-pages by one workflow",
    params: [], needs: [], fix: None);

/// The docs analysis
pub struct Docs;

/// The registered instance
pub static DOCS: Docs = Docs;

static DOCS_LINTS: &[&LintMeta] = &[
    &PROSE_RUN_WORDS,
    &PAGE_READING_TIME,
    &HEADING_WORDS,
    &PAGE_HEADINGS,
    &CODE_WALL,
    &PAGE_FIGURES,
    &PARAGRAPH_RUN_WORDS,
    &PROSE_PER_ELEMENT,
    &PAGE_KIND,
    &IMAGE_ALT,
    &CODE_BLOCK_LANGUAGE,
    &NAV_ENTRIES,
    &ORPHAN_PAGES,
    &PAGE_TITLE,
    &ADMONITION_SYNTAX,
    &ABBREVIATION_FIRST_USE,
    &TERM_BEFORE_DEFINITION,
    &TERM_SYNONYMS,
    &PASSIVE_VOICE,
    &READING_EASE,
    &BOOK_BUILD_STAMP,
    &README_INDEX_CLASH,
    &THEME_FEATURE_CONFLICTS,
    &ZENSICAL_KEYS,
    &PAGE_LINKS,
    &BOOK_DEPLOY,
    &GLOSSARY_TERMS,
];

impl Analysis for Docs {
    fn name(&self) -> &'static str {
        "docs"
    }

    fn lints(&self) -> &'static [&'static LintMeta] {
        DOCS_LINTS
    }

    fn run(&self, cx: &Context<'_>) {
        let kinds = Kinds::read(&cx.project.root, &cx.config.docs);
        match pages(cx.project, cx.config, &kinds) {
            Ok(pages) => {
                reading::run(cx, &pages);
                kinds::run(cx, &pages, &kinds);
                let (long, errs) = long_forms(&cx.project.root, cx.config);
                if cx.enabled(ABBREVIATION_FIRST_USE.id) {
                    long_forms_findings(cx, &long, errs);
                }
                words::run(cx, &pages, english(cx.project, cx.config), &long);
                links::run(cx, &pages);
            }
            Err(e) => {
                for m in DOCS_LINTS.iter().filter(|m| m.category != "book") {
                    cx.not_run(m.id, "file:spirit_level.toml", format!("[docs.site]: {e}"));
                }
            }
        }
        match Book::read(&cx.project.root) {
            Ok(Some(b)) => {
                book::run(cx, &b);
                glossary::run(cx, &b);
            }
            Ok(None) => {}
            Err(e) => {
                for m in DOCS_LINTS.iter().filter(|m| m.category == "book") {
                    cx.not_run(m.id, "file:book-config", format!("cannot read it: {e}"));
                }
            }
        }
    }
}

/// The directories of the workspace members, relative to the root
fn members(project: &Project) -> Vec<&str> {
    project.packages.iter().map(|p| p.dir.as_str()).collect()
}

/// The pages the `[docs]` table selects: its Markdown files, and the built site's pages in place of their
/// sources when it names one
fn pages(project: &Project, config: &Config, kinds: &Kinds<'_>) -> Result<Vec<Page>, SiteError> {
    let d = &config.docs;
    let figures = &config.lint(PAGE_FIGURES.id).params;
    let images = ImageRules {
        badges: figures.list("badges").to_vec(),
        figures: figures.list("figures").to_vec(),
    };
    let sel = Selection {
        files: &d.files,
        skip: &d.skip,
        kinds,
        images: &images,
    };
    let mut pages = sl_docs::pages(&project.root, &members(project), &sel);
    if let Some(table) = &d.site {
        let site = Site::resolve(&project.root, table)?;
        pages.retain(|p| !site.is_source(&p.rel));
        pages.extend(site.pages(&project.root, kinds, sel.images));
    }
    Ok(pages)
}

/// Why the long forms the book shows cannot be read
struct LongFormsError {
    /// The file at fault, relative to the project root
    file: String,
    /// What is wrong
    message: String,
}

/// The long forms the word lints judge abbreviations by
#[derive(Default)]
pub(crate) struct LongForms {
    /// Abbreviation to long form: this repo's book's, then those of the book `[docs.book]` puts pages into
    pub(crate) map: BTreeMap<String, String>,
    /// `[docs.book]`, when that book's long forms are not read, and why: its pages' abbreviations in neither list
    /// are not judged
    pub(crate) unread: Option<(sl_config::docs::Book, String)>,
}

impl LongForms {
    /// Whether an abbreviation of the page `rel` in neither list is a finding: its book's long forms are read
    pub(crate) fn judges_unlisted(&self, rel: &str) -> bool {
        self.unread
            .as_ref()
            .is_none_or(|(b, _)| b.inside(rel).is_none())
    }
}

/// The long forms the books show on hover: this repo's book's and, for the pages of `[docs.book]`, those of the
/// book in its `repo` checkout; each the abbreviations file its kit settings name
fn long_forms(root: &Path, config: &Config) -> (LongForms, Vec<LongFormsError>) {
    let mut out = LongForms::default();
    let mut errs = Vec::new();
    match book_long_forms(root, "") {
        Ok(m) => out.map = m.unwrap_or_default(),
        Err(e) => errs.push(e),
    }
    let Some(b) = &config.docs.book else {
        return (out, errs);
    };
    let repo = b.repo.as_deref().unwrap_or_default();
    let why = match b.checkout().filter(|c| c.is_dir()) {
        None if b.repo.is_none() => "`[docs.book]` names no `repo`".to_owned(),
        None => format!("its checkout `{repo}` is not there"),
        Some(c) => match book_long_forms(&c, repo) {
            Ok(Some(m)) => {
                for (k, v) in m {
                    out.map.entry(k).or_insert(v);
                }
                return (out, errs);
            }
            Ok(None) => format!("its checkout `{repo}` has no book"),
            Err(e) => {
                errs.push(e);
                return (out, errs);
            }
        },
    };
    out.unread = Some((b.clone(), why));
    (out, errs)
}

/// The long forms of the book at `root`, of every language when it has a configuration file for each; none when
/// there is no book. `shown` is `root` as a finding names it, empty for the project's own root.
fn book_long_forms(
    root: &Path,
    shown: &str,
) -> Result<Option<BTreeMap<String, String>>, LongFormsError> {
    let path = |file: &str| {
        if shown.is_empty() {
            file.to_owned()
        } else {
            format!("{}/{file}", shown.trim_end_matches('/'))
        }
    };
    let books = match Book::read(root) {
        Ok(Some(book)) => vec![book],
        // the lints on the book say that its configuration does not read
        Err(_) => return Ok(None),
        Ok(None) => Book::read_languages(root)
            .into_iter()
            .map(|(file, book)| {
                book.map_err(|e| LongFormsError {
                    message: format!("the book's configuration does not read: {e}"),
                    file: path(&file),
                })
            })
            .collect::<Result<_, _>>()?,
    };
    let mut long = None;
    for book in books {
        let map: &mut BTreeMap<_, _> = long.get_or_insert_default();
        for (k, v) in kit_long_forms(root, &book).map_err(|(file, message)| LongFormsError {
            message,
            file: path(&file),
        })? {
            map.entry(k).or_insert(v);
        }
    }
    Ok(long)
}

/// The long forms in the abbreviations file a book's kit settings name, empty when it does not turn the extension
/// on; the file at fault and why when they do not read
fn kit_long_forms(root: &Path, book: &Book) -> Result<BTreeMap<String, String>, (String, String)> {
    let settings = book.kit().map_err(|e| {
        (
            book.file_rel.clone(),
            format!("the book kit's settings do not read: {e}"),
        )
    })?;
    let Some(a) = settings.abbreviations else {
        return Ok(BTreeMap::new());
    };
    sl_docs::kit::read_abbreviations(root, &a.file)
        .map(|a| a.long_forms)
        .map_err(|e| (a.file, format!("the abbreviations file does not read: {e}")))
}

/// The findings about the long forms themselves: a file that does not read, a book whose long forms are not read
fn long_forms_findings(cx: &Context<'_>, long: &LongForms, errs: Vec<LongFormsError>) {
    for e in errs {
        cx.emit(
            Diagnostic::new(
                ABBREVIATION_FIRST_USE.id,
                format!("file:{}", e.file),
                e.message,
            )
            .span(Span::new(e.file, 1))
            .help("fix the file or setting: the book's build fails on it too"),
        );
    }
    if let Some((b, why)) = &long.unread {
        cx.emit(
            Diagnostic::new(
                ABBREVIATION_FIRST_USE.id,
                format!("file:{}:docs.book", b.origin.file),
                format!(
                    "the pages of `{}` are in another repo's book, whose long forms are not read: {why}; their abbreviations in neither list are not judged",
                    b.dir
                ),
            )
            .span(Span::new(b.origin.file.clone(), b.origin.line))
            .confidence(Confidence::Candidate)
            .help("set `repo` in `[docs.book]` to the checkout of the repo that builds the book, relative to this file"),
        );
    }
}

/// Whether a page is in English: a built page's own language, else the project's
fn page_english(p: &Page, project: bool) -> bool {
    p.language
        .as_deref()
        .map_or(project, |l| l.to_ascii_lowercase().starts_with("en"))
}

/// Whether a lint that assumes a page read from its start (its runs, length, figures, elements, first uses) judges
/// a page of this kind: never a record, a list of entries each read alone, else as its `pages` parameter says
fn judges_read(p: &Params, kind: Kind) -> bool {
    kind != Kind::Record && judges(p, kind)
}

/// Whether a lint's `pages` parameter judges a page of this kind; `all` takes records too
fn judges(p: &Params, kind: Kind) -> bool {
    match p.str("pages") {
        "guide" => kind == Kind::Guide,
        "reference" => kind == Kind::Reference,
        _ => true,
    }
}

/// The reading speed `page-reading-time`'s parameters set
pub(crate) fn reading_speed(config: &Config) -> ReadingSpeed {
    let p = &config.lint(PAGE_READING_TIME.id).params;
    ReadingSpeed {
        wpm: p.float("wpm"),
        image_first: Duration::from_secs_f64(p.float("image-first-seconds")),
        image_min: Duration::from_secs_f64(p.float("image-min-seconds")),
        image_falloff_count: p.count("image-falloff-count"),
    }
}

/// Whether the pages are in English: the `[docs]` language, else the book's theme language, else English
fn english(project: &Project, config: &Config) -> bool {
    let lang = config.docs.language.clone().or_else(|| {
        Book::read(&project.root)
            .ok()
            .flatten()
            .and_then(|b| b.language)
    });
    lang.is_none_or(|l| l.to_ascii_lowercase().starts_with("en"))
}

/// One page's row of `spl pages`
#[derive(Clone, Debug, serde::Serialize)]
pub struct PageReport {
    /// The page, relative to the project root
    pub page: String,
    /// Guide, reference or record
    pub kind: Kind,
    /// What said the kind: the front matter, the nav, a path pattern, or nothing
    pub kind_from: KindFrom,
    /// Markdown or a built page
    pub source: Source,
    /// Its metrics
    #[serde(flatten)]
    pub stats: Stats,
    /// Its words, as the word lints judge them
    #[serde(flatten)]
    pub words: Words,
}

/// The metrics of every page the `[docs]` table selects, as the lints measure them
///
/// # Errors
///
/// The built site that `[docs.site]` names cannot be read.
pub fn report(project: &Project, config: &Config) -> Result<Vec<PageReport>, SiteError> {
    let speed = reading_speed(config);
    let en = english(project, config);
    let pages = pages(project, config, &Kinds::read(&project.root, &config.docs))?;
    let words = Words::all(config, &pages, &long_forms(&project.root, config).0);
    Ok(pages
        .iter()
        .zip(words)
        .map(|(p, words)| PageReport {
            page: p.rel.clone(),
            kind: p.kind,
            kind_from: p.kind_from,
            source: p.source,
            stats: sl_docs::stats::stats(p, &speed, page_english(p, en)),
            words,
        })
        .collect())
}

/// The first `n` words of a text, for a finding's stable item
fn first_words(text: &str, n: usize) -> String {
    sl_docs::text::words(text)
        .into_iter()
        .take(n)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
