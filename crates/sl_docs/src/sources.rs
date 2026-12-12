//! The repos a book takes pages from at build time: `book_sources.toml` at the root of the book's repo, the
//! manifest `ww_book` reads.
//!
//! ```toml
//! [[source]]
//! package = "ww_si"       # a package the book's Cargo.lock pins: its pages are relative to the package's folder
//! name = "ww_base"        # the repo's name; default: the package, or the last part of the git URL
//! pages = "../docs"       # the folder of its pages
//! into = "std_library"    # the folder under `docs/` the pages go to
//!
//! [[source]]
//! git = "https://github.com/vhrdtech/ww_stdlib"   # a repo taken by URL and branch: its pages are relative to the
//! branch = "main"                                 # root of a checkout of it, kept in the checkouts folder
//! pages = "docs"
//! into = "std_library"
//! ```
//!
//! A page of the book that is not in its checkout is looked up in the sources whose `into` holds it. A package's
//! folder comes from `cargo metadata --offline` in the book's checkout; a git source's checkout is the folder of
//! its name in the checkouts folder.

use exact_units::Bytes;
use sl_model::{ConfigNode, TomlFile};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The manifest, at the root of the book's repo
pub const FILE: &str = "book_sources.toml";

/// The book's folder of pages, which `into` is relative to
const DOCS_DIR: &str = "docs";

/// The variable naming the checkouts folder of git sources, as `ww_book` reads it
const CHECKOUTS_ENV: &str = "WW_BOOK_CHECKOUTS";

/// The checkouts folder of git sources in the user's cache folder, as `ww_book` keeps it
const CHECKOUTS_CACHE: &str = "ww_book";

/// The largest manifest read
const FILE_MAX: Bytes<u64> = Bytes::new(1024 * 1024);

/// Where one source's repo is found
#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    /// A package the book's Cargo.lock pins
    Package(String),
    /// A repo taken by its git URL: its checkout in the checkouts folder
    Git,
}

/// One repo the book takes pages from
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The repo's name, as the book shows it
    pub name: String,
    origin: Origin,
    /// The folder of its pages, relative to the package's folder or the checkout's root
    pages: String,
    /// The folder under `docs/` its pages go to
    into: String,
}

/// What a lookup of a page of the book in its sources found
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// The page is in the pages of this source
    Found(String),
    /// No source has the page: the names of those whose `into` holds it, each looked at; empty when none does
    Missing(Vec<String>),
    /// Not in the sources looked at, and these could not be looked at: each source's name and why
    Unchecked(Vec<(String, String)>),
}

/// The sources of a book, read from its checkout
#[derive(Debug)]
pub struct Sources {
    sources: Vec<Source>,
    checkout: PathBuf,
    checkouts: Option<PathBuf>,
    packages: OnceLock<Result<Vec<(String, PathBuf)>, String>>,
}

impl Sources {
    /// Reads [`FILE`] in the book's `checkout`; `checkouts` is the folder of the git sources' checkouts, None for
    /// `ww_book`'s own (`$WW_BOOK_CHECKOUTS`, else `ww_book` in the user's cache folder). None when the checkout has
    /// no manifest
    ///
    /// # Errors
    /// The manifest cannot be read, is not TOML, or a source lacks a key it needs
    pub fn read(checkout: &Path, checkouts: Option<PathBuf>) -> Result<Option<Self>, String> {
        let path = checkout.join(FILE);
        let Ok(f) = std::fs::File::open(&path) else {
            return Ok(None);
        };
        let mut text = String::new();
        f.take(FILE_MAX.get() + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{FILE}: {e}"))?;
        if text.len() as u64 > FILE_MAX.get() {
            return Err(format!("{FILE}: over {} bytes", FILE_MAX.get()));
        }
        let tree = TomlFile::parse(FILE, text)?.tree();
        let sources = tree
            .get(&["source"])
            .and_then(ConfigNode::as_sequence)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, s)| Source::read(s).map_err(|e| format!("{FILE}: source {}: {e}", i + 1)))
            .collect::<Result<_, _>>()?;
        Ok(Some(Self {
            sources,
            checkout: checkout.to_path_buf(),
            checkouts,
            packages: OnceLock::new(),
        }))
    }

    /// Looks a page of the book up in the sources: `in_book` is its path from the root of the book's repo
    pub fn find(&self, in_book: &str) -> Lookup {
        let Some(rest) = in_book
            .strip_prefix(DOCS_DIR)
            .and_then(|r| r.strip_prefix('/'))
        else {
            return Lookup::Missing(Vec::new());
        };
        let mut looked = Vec::new();
        let mut unchecked = Vec::new();
        for s in &self.sources {
            let Some(page) = rest
                .strip_prefix(s.into.as_str())
                .and_then(|r| r.strip_prefix('/'))
            else {
                continue;
            };
            match self.dir(s) {
                Ok(dir) if dir.join(&s.pages).join(page).is_file() => {
                    return Lookup::Found(s.name.clone());
                }
                Ok(_) => looked.push(s.name.clone()),
                Err(why) => unchecked.push((s.name.clone(), why)),
            }
        }
        if unchecked.is_empty() {
            Lookup::Missing(looked)
        } else {
            Lookup::Unchecked(unchecked)
        }
    }

    /// The package's folder, or the git checkout's root
    fn dir(&self, s: &Source) -> Result<PathBuf, String> {
        match &s.origin {
            Origin::Package(package) => {
                let dirs = self
                    .packages
                    .get_or_init(|| sl_model::package_dirs(&self.checkout))
                    .as_ref()
                    .map_err(|e| {
                        let first = e.lines().next().unwrap_or_default();
                        format!("cargo cannot resolve the book's packages offline: {first}")
                    })?;
                dirs.iter()
                    .find(|(name, _)| name == package)
                    .map(|(_, dir)| dir.clone())
                    .ok_or_else(|| format!("package `{package}` is not in the book's Cargo.lock"))
            }
            Origin::Git => {
                let folder = self
                    .checkouts
                    .clone()
                    .or_else(default_checkouts)
                    .ok_or_else(|| "no home folder for the checkouts of git sources".to_owned())?;
                let dir = folder.join(&s.name);
                if dir.is_dir() {
                    Ok(dir)
                } else {
                    Err(format!("no checkout at `{}`", dir.display()))
                }
            }
        }
    }
}

impl Source {
    fn read(node: &ConfigNode) -> Result<Self, String> {
        let get = |k: &str| {
            node.get(&[k])
                .and_then(ConfigNode::as_str)
                .map(str::to_owned)
        };
        let (package, git) = (get("package"), get("git"));
        let (origin, default_name) = match (package, git, get("branch")) {
            (Some(p), None, None) => (Origin::Package(p.clone()), p),
            (None, Some(url), Some(_)) => (Origin::Git, url_name(&url).to_owned()),
            _ => return Err("needs either `package`, or `git` with `branch`".to_owned()),
        };
        let pages = get("pages").ok_or("needs `pages`")?;
        let into = get("into").ok_or("needs `into`")?;
        let into = into.trim_matches('/').to_owned();
        if into.is_empty() || Path::new(&into).is_absolute() {
            return Err(format!("`into` is \"{into}\": name a folder under docs/"));
        }
        Ok(Self {
            name: get("name").unwrap_or(default_name),
            origin,
            pages,
            into,
        })
    }
}

/// A git URL's last part, without `.git`
fn url_name(url: &str) -> &str {
    let url = url.trim_end_matches('/');
    let last = url.rsplit(['/', ':']).next().unwrap_or(url);
    last.strip_suffix(".git").unwrap_or(last)
}

/// `ww_book`'s checkouts folder: `$WW_BOOK_CHECKOUTS`, else `ww_book` in `$XDG_CACHE_HOME`, else in `~/.cache`
fn default_checkouts() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(CHECKOUTS_ENV) {
        return Some(PathBuf::from(dir));
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    Some(cache.join(CHECKOUTS_CACHE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sl_docs-sources-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear the scratch folder");
        }
        std::fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folder");
        std::fs::write(path, text).expect("write");
    }

    #[test]
    fn git_source_found_and_missing() {
        let root = scratch("git");
        let book = root.join("book");
        write(
            &book.join(FILE),
            "[[source]]\ngit = \"https://example.org/x/units.git\"\nbranch = \"main\"\npages = \"docs\"\ninto = \"std\"\n",
        );
        write(&root.join("cache/units/docs/si.md"), "# SI\n");
        let s = Sources::read(&book, Some(root.join("cache")))
            .expect("reads")
            .expect("a manifest");
        assert_eq!(s.find("docs/std/si.md"), Lookup::Found("units".to_owned()));
        assert_eq!(
            s.find("docs/std/gone.md"),
            Lookup::Missing(vec!["units".to_owned()])
        );
        assert_eq!(s.find("docs/other/si.md"), Lookup::Missing(Vec::new()));
        let none = Sources::read(&book, Some(root.join("nowhere")))
            .expect("reads")
            .expect("a manifest");
        assert!(matches!(none.find("docs/std/si.md"), Lookup::Unchecked(u) if u[0].0 == "units"));
    }

    #[test]
    fn no_manifest_and_bad_source() {
        let root = scratch("bad");
        assert!(Sources::read(&root, None).expect("reads").is_none());
        write(
            &root.join(FILE),
            "[[source]]\npages = \"docs\"\ninto = \"std\"\n",
        );
        let e = Sources::read(&root, None).expect_err("no package or git");
        assert!(e.contains("source 1"), "{e}");
    }
}
