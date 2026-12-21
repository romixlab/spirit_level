//! The folder read whole: the areas file, every feature file, and what could not be read or sits in the wrong place.

use crate::{AREAS_FILE, Areas, FOLDER, Feature};
use exact_units::Bytes;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

/// The most bytes a feature file or the areas file may have; a bigger one is left unread and reported
const FILE_MAX: Bytes<u64> = Bytes::new(256 * 1024);

/// The folder under `features/` for screenshots and clips; not an area
pub const MEDIA: &str = "media";

/// A feature and the file it was read from
#[derive(Clone, Debug)]
pub struct Entry {
    /// The file relative to the repo's root
    pub path: String,
    /// What it holds
    pub feature: Feature,
}

/// A file that cannot be read, or one in the wrong place
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file relative to the repo's root
    pub path: String,
    /// The line it is about, 0 for the file as a whole
    pub line: u32,
    /// What is wrong
    pub message: String,
}

/// A repo's feature folder
#[derive(Clone, Debug, Default)]
pub struct Tracker {
    /// The areas file; empty when it cannot be read (a problem says why)
    pub areas: Areas,
    /// Every feature read, ordered by area as the areas file lists them, then by number
    pub features: Vec<Entry>,
    /// What could not be read, or sits in the wrong place
    pub problems: Vec<Problem>,
}

/// A text file under the root: Err with the reason when it cannot be read, is not UTF-8 or is too big
fn read(root: &Path, rel: &str) -> Result<String, String> {
    let f = std::fs::File::open(root.join(rel)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    f.take(FILE_MAX.get() + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > FILE_MAX.get() {
        return Err(format!("over {} KiB", FILE_MAX.get() / 1024));
    }
    Ok(text)
}

/// The names of a folder's entries, sorted, each with whether it is a folder
fn entries(dir: &Path) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            Some((
                e.file_name().into_string().ok()?,
                e.file_type().ok()?.is_dir(),
            ))
        })
        .filter(|(n, _)| !n.starts_with('.'))
        .collect();
    out.sort();
    out
}

impl Tracker {
    /// Whether the repo at `root` keeps its features in the folder
    pub fn present(root: &Path) -> bool {
        root.join(FOLDER).is_dir()
    }

    /// Reads the folder of the repo at `root`; an empty tracker with a problem when it has no areas file
    pub fn load(root: &Path) -> Self {
        let mut t = Self::default();
        match read(root, AREAS_FILE).and_then(|s| Areas::parse(&s).map_err(|e| e.to_string())) {
            Ok(a) => t.areas = a,
            Err(e) => t.problem(AREAS_FILE, 0, format!("{AREAS_FILE} cannot be read: {e}")),
        }
        for (name, dir) in entries(&root.join(FOLDER)) {
            let rel = format!("{FOLDER}/{name}");
            if !dir {
                if rel != AREAS_FILE {
                    t.problem(&rel, 0, format!("only {AREAS_FILE} and the area folders sit in {FOLDER}/; a feature file goes into its area's folder"));
                }
            } else if name != MEDIA {
                t.area_folder(root, &name);
            }
        }
        t.check_ids();
        let order: BTreeMap<&str, usize> = t
            .areas
            .areas
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id.as_str(), i))
            .collect();
        t.features.sort_by_key(|e| {
            (
                order
                    .get(e.feature.id.area.as_str())
                    .copied()
                    .unwrap_or(usize::MAX),
                e.feature.id.clone(),
            )
        });
        t
    }

    fn problem(&mut self, path: &str, line: u32, message: String) {
        self.problems.push(Problem {
            path: path.to_owned(),
            line,
            message,
        });
    }

    /// The feature files of one area's folder
    fn area_folder(&mut self, root: &Path, name: &str) {
        let folder = format!("{FOLDER}/{name}");
        let area = self
            .areas
            .areas
            .iter()
            .find(|a| a.id.to_ascii_lowercase() == name)
            .cloned();
        if area.is_none() {
            self.problem(&folder, 0, format!("folder {folder}/ is no area of {AREAS_FILE}: list the area there, or move its files"));
        }
        for (file, dir) in entries(&root.join(&folder)) {
            let rel = format!("{folder}/{file}");
            if dir || Path::new(&file).extension().is_none_or(|e| e != "md") {
                self.problem(&rel, 0, format!("only feature files (.md) sit in {folder}/; screenshots and clips go into {FOLDER}/{MEDIA}/"));
                continue;
            }
            let feature = match read(root, &rel).map(|t| Feature::parse(&t)) {
                Err(e) => {
                    self.problem(&rel, 0, format!("cannot be read: {e}"));
                    continue;
                }
                Ok(Err(e)) => {
                    self.problem(&rel, 1, e.to_string());
                    continue;
                }
                Ok(Ok(f)) => f,
            };
            let id = feature.id.to_string();
            let stem = file.trim_end_matches(".md");
            if stem != id && !stem.starts_with(&format!("{id}-")) {
                self.problem(
                    &rel,
                    2,
                    format!("the file of {id} is named `{id}-<slug>.md`, not `{file}`"),
                );
            }
            if area.as_ref().is_some_and(|a| a.id != feature.id.area) {
                self.problem(
                    &rel,
                    2,
                    format!(
                        "{id} sits in {folder}/, not in the folder of area {}",
                        feature.id.area
                    ),
                );
            }
            self.features.push(Entry { path: rel, feature });
        }
    }

    /// Every id once
    fn check_ids(&mut self) {
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        let mut twice = Vec::new();
        for e in &self.features {
            let id = e.feature.id.to_string();
            if let Some(first) = seen.get(&id) {
                twice.push((
                    e.path.clone(),
                    format!("{id} is taken by {first} too: give one of them a free id"),
                ));
            } else {
                seen.insert(id, e.path.clone());
            }
        }
        for (path, m) in twice {
            self.problem(&path, 2, m);
        }
    }

    /// The feature of id `id`
    pub fn get(&self, id: &crate::FeatureId) -> Option<&Entry> {
        self.features.iter().find(|e| &e.feature.id == id)
    }
}
