//! `spl features split` and `spl features index`: the feature tracker as one file per feature under `features/`

use crate::registry::{Registered, Run};
use clap::{Args, Subcommand};
use sl_features::{AREAS_FILE, FOLDER, INDEX_FILE, Tracker, convert, index};
use std::path::{Path, PathBuf};
use vc_ui::Exit;

const SPLIT_HELP: &str = "Examples:
  spl features split
  spl features split ../other_repo

Each item `- <status> **ID Title**: text` of FEATURES.md becomes features/<area>/<ID>-<slug>.md: its first sentence the summary, the rest the body. Paths in backticks that name one file or folder of the repo become code, tests and media; ids of the repo's other features become related. features/areas.toml takes the title, the first paragraph and the areas in their order, and FEATURES.md becomes the index generated from the folder. Refused when features/ exists.";

const INDEX_HELP: &str = "Examples:
  spl features index

`spl check --fix` writes the same index when the feature-index lint finds it stale. Exit codes: 0 written, 1 written but some feature files could not be read (listed), 2 no features/ folder.";

/// The feature tracker as one Markdown file per feature: convert FEATURES.md, write its index
#[derive(clap::Parser)]
#[command(name = "features", display_order = 16)]
pub(crate) struct FeaturesCmd {
    #[command(subcommand)]
    cmd: Cmd,
}

inventory::submit! { Registered::of::<FeaturesCmd>() }

impl Run for FeaturesCmd {
    fn run(self) -> Result<Exit, String> {
        match self.cmd {
            Cmd::Split(a) => split(&a.path),
            Cmd::Index(a) => write_index(&a.path),
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// Turn FEATURES.md into `features/<area>/<ID>-<slug>.md`, `features/areas.toml` and a generated FEATURES.md
    #[command(after_help = SPLIT_HELP)]
    Split(Common),
    /// Write FEATURES.md from features/
    #[command(after_help = INDEX_HELP)]
    Index(Common),
}

#[derive(Args)]
struct Common {
    /// The project directory (cargo's search for the workspace root starts here)
    #[arg(default_value = ".")]
    path: PathBuf,
}

fn root(path: &Path) -> Result<sl_model::Project, String> {
    sl_model::Project::load(path).map_err(|e| e.to_string())
}

fn write(root: &Path, rel: &str, text: &str) -> Result<(), String> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("cannot write {rel}: {e}"))
}

fn split(path: &Path) -> Result<Exit, String> {
    let p = root(path)?;
    if Tracker::present(&p.root) {
        return Err(format!(
            "{FOLDER}/ exists already: `spl features index` writes the index from it"
        ));
    }
    let text = p
        .read(INDEX_FILE)
        .ok_or_else(|| format!("there is no {INDEX_FILE} to split"))?;
    let files = p
        .tracked()
        .map_err(|e| format!("cannot list the repo's files: {e}"))?;
    let t = convert::convert(&text, files).map_err(|e| format!("{INDEX_FILE}: {e}"))?;
    for e in &t.features {
        write(&p.root, &e.path, &e.feature.render())?;
    }
    write(&p.root, AREAS_FILE, &t.areas.render())?;
    write(&p.root, INDEX_FILE, &index::render(&t))?;
    println!(
        "wrote {} feature files in {} areas, {AREAS_FILE} and the index {INDEX_FILE}",
        t.features.len(),
        t.areas.areas.len()
    );
    Ok(Exit::SUCCESS)
}

fn write_index(path: &Path) -> Result<Exit, String> {
    let p = root(path)?;
    if !Tracker::present(&p.root) {
        return Err(format!(
            "there is no {FOLDER}/ folder: `spl features split` makes it from {INDEX_FILE}"
        ));
    }
    let t = Tracker::load(&p.root);
    write(&p.root, INDEX_FILE, &index::render(&t))?;
    println!("wrote {INDEX_FILE}: {} features", t.features.len());
    for pr in &t.problems {
        eprintln!("{}: {}", pr.path, pr.message);
    }
    Ok(if t.problems.is_empty() {
        Exit::SUCCESS
    } else {
        Exit::FAILURE
    })
}
