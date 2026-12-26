//! `crate-folder-layer`: a crate's folder follows its layer (and discipline) in the map; a macro crate may follow
//! its users instead.

use crate::map_line;
use sl_analysis::Context;
use sl_config::{Map, MapCrate};
use sl_core::{Diagnostic, Params, Span};
use sl_model::Project;
use std::collections::{BTreeMap, BTreeSet};

/// Folders a crate may sit below the root: its layer, then its discipline
const DEPTH_MAX: usize = 2;

/// The folders the map gives a crate: its layer, then its discipline
fn mapped_folders(c: &MapCrate) -> Vec<&str> {
    std::iter::once(c.layer.as_str())
        .chain(c.discipline.as_deref())
        .collect()
}

/// Macro crates, their compile-fail test crates and who uses them
struct Macros<'a> {
    map: &'a Map,
    /// The checked workspace, then every nested one the map names
    all: &'a [&'a Project],
    suffixes: &'a [String],
    fail_suffix: &'a str,
    hack: Option<String>,
}

/// Where a macro crate or its compile-fail test crate may sit beside its own layer's folder
#[derive(Default)]
struct Beside<'a> {
    folders: BTreeSet<Vec<&'a str>>,
    /// What the finding adds when the crate sits in none of them
    note: String,
}

impl<'a> Macros<'a> {
    fn new(map: &'a Map, all: &'a [&'a Project], params: &'a Params) -> Self {
        Self {
            map,
            all,
            suffixes: params.list("macro-suffixes"),
            fail_suffix: params.str("fail-suffix"),
            hack: all.first().and_then(|p| p.workspace_hack()),
        }
    }

    /// The name a macro crate extends (`foo` for `foo_macros`); None for any other crate
    fn base<'n>(&self, name: &'n str) -> Option<&'n str> {
        self.suffixes.iter().find_map(|s| name.strip_suffix(s))
    }

    /// The crates that use a macro crate: those that depend on it, in any dependency table. While there is none, the
    /// crate it is named after and the crates its compile-fail test crate tests it with.
    fn users(&self, krate: &str, base: &str) -> BTreeSet<&'a str> {
        let fail = format!("{krate}{}", self.fail_suffix);
        let packages = || self.all.iter().flat_map(|p| &p.packages);
        let dependents: BTreeSet<&str> = packages()
            .filter(|pkg| pkg.name != fail && pkg.name != krate)
            .filter(|pkg| pkg.deps.iter().any(|d| d.name == krate && d.path.is_some()))
            .map(|pkg| pkg.name.as_str())
            .collect();
        if !dependents.is_empty() {
            return dependents;
        }
        let tested_with = packages()
            .filter(|pkg| pkg.name == fail)
            .flat_map(|pkg| &pkg.deps)
            .filter(|d| d.path.is_some() && d.name != krate && self.hack.as_ref() != Some(&d.name))
            .map(|d| d.name.as_str())
            .filter(|name| !self.map.is_test_crate(name));
        packages()
            .map(|pkg| pkg.name.as_str())
            .filter(|name| *name == base)
            .chain(tested_with)
            .collect()
    }

    /// Where `krate` may sit beside its own layer's folder; None when it is neither a macro crate nor the
    /// compile-fail test crate of one
    fn beside(&self, krate: &str, folders_of: &BTreeMap<&str, Vec<&'a str>>) -> Option<Beside<'a>> {
        if let Some(base) = self.base(krate) {
            return Some(self.beside_users(krate, base));
        }
        let tested = krate.strip_suffix(self.fail_suffix)?;
        let users = self.beside_users(tested, self.base(tested)?);
        let at = folders_of.get(tested)?;
        Some(if users.folders.contains(at) {
            Beside {
                note: format!("; beside {tested} is right too"),
                folders: BTreeSet::from([at.clone()]),
            }
        } else {
            Beside {
                note: format!("; it may follow {tested} only where that sits beside its users"),
                ..Beside::default()
            }
        })
    }

    fn beside_users(&self, krate: &str, base: &str) -> Beside<'a> {
        let users: Vec<(&str, &MapCrate)> = self
            .users(krate, base)
            .into_iter()
            .filter_map(|name| Some((name, self.map.crates.get(name)?)))
            .collect();
        // one user per layer is enough to name the layers
        let layers: BTreeMap<&str, &str> = users
            .iter()
            .rev()
            .map(|(name, c)| (c.layer.as_str(), *name))
            .collect();
        match layers.len() {
            0 => Beside::default(),
            1 => Beside {
                folders: users.iter().map(|(_, c)| mapped_folders(c)).collect(),
                note: format!("; beside its user {} is right too", users[0].0),
            },
            _ => {
                let named: Vec<String> = layers
                    .iter()
                    .map(|(layer, user)| format!("{user} in {layer}"))
                    .collect();
                Beside {
                    note: format!(
                        "; its users are in more than one layer: {}",
                        named.join(", ")
                    ),
                    ..Beside::default()
                }
            }
        }
    }
}

/// `all` is the checked workspace `p`, then the nested ones the map names: only `p`'s crates are judged, the
/// others count as users of its macro crates
pub(crate) fn crate_folder_layer(cx: &Context<'_>, p: &Project, all: &[&Project], map: &Map) {
    let params = cx.params("crate-folder-layer");
    let root = params.str("root");
    let prefix = format!("{}/", root.trim_end_matches('/'));
    // the layout is judged on the crates that are checked: an excluded crate's folders say nothing of it
    let placed: Vec<_> = p
        .packages
        .iter()
        .filter(|pkg| !cx.excluded(&pkg.name))
        .filter_map(|pkg| {
            let rest = pkg.dir.strip_prefix(&prefix)?;
            let mut folders: Vec<&str> = rest.split('/').collect();
            folders.pop();
            Some((pkg, folders))
        })
        .collect();
    let layered = placed.iter().any(|(_, f)| !f.is_empty())
        || map.crates.values().any(|c| c.discipline.is_some());
    let macros = Macros::new(map, all, params);
    let folders_of: BTreeMap<&str, Vec<&str>> = placed
        .iter()
        .map(|(pkg, folders)| (pkg.name.as_str(), folders.clone()))
        .collect();
    for (pkg, folders) in placed {
        let msg = if folders.len() > DEPTH_MAX {
            format!(
                "{} is {} folders below {root}/; crates sit at most two deep, in their layer and then their discipline",
                pkg.dir,
                folders.len()
            )
        } else {
            let Some(me) = map.crates.get(&pkg.name).filter(|_| layered) else {
                continue;
            };
            let want = mapped_folders(me);
            if folders == want {
                continue;
            }
            let beside = macros.beside(&pkg.name, &folders_of).unwrap_or_default();
            if beside.folders.contains(&folders) {
                continue;
            }
            let by = me.discipline.as_ref().map_or_else(
                || format!("layer {}", me.layer),
                |d| format!("layer {}, discipline {d}", me.layer),
            );
            format!(
                "{} lives in {}; the map puts it in {prefix}{}/{} ({by}){}",
                pkg.name,
                pkg.dir,
                want.join("/"),
                pkg.name,
                beside.note
            )
        };
        cx.emit(
            Diagnostic::new("crate-folder-layer", format!("crate:{}", pkg.name), msg)
                .span(Span::new(pkg.manifest.rel.clone(), 1))
                .span(map_line(map, &pkg.name).label("its map entry"))
                .krate(&pkg.name)
                .help(format!("move the crate to {prefix}<layer>/<crate>, or {prefix}<layer>/<discipline>/<crate> in a layer split by discipline; the map decides the path")),
        );
    }
}
