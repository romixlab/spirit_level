//! Which function of the workspace a path call can mean, by the modules its path names and by visibility.
//!
//! Inside a crate paths resolve through [`Names`]; a path that leaves it goes on in the workspace's library of that
//! name. A path the syntax cannot place (a name from a glob, a renamed dependency) keeps every candidate that is
//! visible, narrowed by the last module it names.

use sl_analysis::api::{Names, Target};
use sl_analysis::crate_tree::{CrateKind, CrateTree, Module};
use sl_model::SourceFile;
use syn::{Item, Visibility};

/// A module of the workspace: its crate's index and its own
pub(crate) type Home = (usize, usize);

/// How many `use` items a path is followed through
const STEPS_MAX: u32 = 8;

/// Who may call a function
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Its module and those inside it
    Module,
    /// Its crate
    Crate,
    /// Every crate
    Everywhere,
}

impl Reach {
    /// The reach a visibility gives (`pub(super)` and `pub(in ..)` count as the crate's)
    pub(crate) fn of(vis: &Visibility) -> Self {
        match vis {
            Visibility::Public(_) => Self::Everywhere,
            Visibility::Restricted(_) => Self::Crate,
            Visibility::Inherited => Self::Module,
        }
    }
}

/// Where the function a path names can be
#[derive(Clone, Debug, PartialEq, Eq)]
enum Named {
    /// In this module, which defines it
    In(Home),
    /// Somewhere in this crate, behind a glob
    Crate(usize),
    /// In a module of this name
    Module(String),
    /// Anywhere
    Unknown,
}

/// The crates of the workspace and the names in them
pub(crate) struct Places<'t, 'a> {
    crates: Vec<Names<'t, 'a>>,
}

impl<'t, 'a> Places<'t, 'a> {
    pub(crate) fn new(trees: &'t [CrateTree<'a>]) -> Self {
        Self {
            crates: trees.iter().map(Names::new).collect(),
        }
    }

    /// The module a line of a file is in; None for a file no crate root reaches
    pub(crate) fn home(&self, file: &SourceFile, line: u32) -> Option<Home> {
        self.crates
            .iter()
            .enumerate()
            .find_map(|(c, n)| Some((c, n.tree().module_at(file, line)?)))
    }

    /// Whether code in the module `from` sees a function of `at` that has this reach
    pub(crate) fn sees(&self, from: Option<Home>, at: Option<Home>, reach: Reach) -> bool {
        let (Some(from), Some(at)) = (from, at) else {
            return true;
        };
        match reach {
            Reach::Everywhere => true,
            Reach::Crate => from.0 == at.0,
            Reach::Module => {
                let above = |m: &usize| self.modules(at.0)[*m].parent;
                from.0 == at.0 && std::iter::successors(Some(from.1), above).any(|m| m == at.1)
            }
        }
    }

    /// Whether the call of the free function `path` in the module `from` can mean the one defined in `at`
    pub(crate) fn names(&self, from: Option<Home>, path: &[String], at: Option<Home>) -> bool {
        let (Some(from), Some(at)) = (from, at) else {
            return true;
        };
        match self.place(from, path, 0) {
            Named::In(home) => home == at,
            Named::Crate(c) => c == at.0,
            Named::Module(name) => self.modules(at.0)[at.1].segments().last() == Some(&&*name),
            Named::Unknown => true,
        }
    }

    fn modules(&self, krate: usize) -> &'t [Module<'a>] {
        &self.crates[krate].tree().modules
    }

    fn defines(&self, (c, m): Home, name: &str) -> bool {
        self.modules(c)[m]
            .items
            .iter()
            .any(|i| matches!(i, Item::Fn(f) if f.sig.ident == name))
    }

    fn place(&self, from: Home, path: &[String], steps: u32) -> Named {
        if steps > STEPS_MAX {
            return Named::Unknown;
        }
        let (c, m) = from;
        let names = &self.crates[c];
        if let [name] = path
            && self.defines(from, name)
        {
            return Named::In(from);
        }
        match names.resolve(m, path) {
            Some(Target::Item(i, name)) if self.defines((c, i), &name) => Named::In((c, i)),
            Some(Target::Item(i, name)) => match names.import(i, &name) {
                Some(used) => self.outside((c, i), used, steps + 1),
                None => Named::Crate(c),
            },
            Some(Target::Module(_)) => Named::Unknown,
            None => {
                let used = path
                    .split_first()
                    .and_then(|(first, rest)| Some((names.import(m, first)?, rest)))
                    .map(|(used, rest)| [used, rest].concat());
                self.outside(from, used.as_deref().unwrap_or(path), steps + 1)
            }
        }
    }

    /// The place of a path that leaves the crate of `from`
    fn outside(&self, from: Home, path: &[String], steps: u32) -> Named {
        let Some((first, rest)) = path.split_first().filter(|(_, rest)| !rest.is_empty()) else {
            return Named::Unknown;
        };
        let library = self
            .crates
            .iter()
            .position(|n| n.tree().kind == CrateKind::Lib && n.tree().name == *first);
        match library {
            Some(c) if c != from.0 => {
                let path: Vec<String> = std::iter::once("crate".to_owned())
                    .chain(rest.iter().cloned())
                    .collect();
                self.place((c, 0), &path, steps)
            }
            _ => Named::Module(path[path.len() - 2].clone()),
        }
    }
}
