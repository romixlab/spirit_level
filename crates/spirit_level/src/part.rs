//! Parts of a run: `--shard`, `--save` and `--with`.
//!
//! The files hold [`sl_engine::saved::Saved`] as JSON. They are read and written here, the engine puts them together.

use crate::{CheckError, Options, VERSION, analyses, lints};
use sl_config::Config;
use sl_core::Shard;
use sl_engine::Findings;
use sl_engine::saved::{Origin, SCHEMA, Saved};
use sl_model::Project;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most bytes of a saved file that are read
const SAVED_BYTES_MAX: u64 = 256 * 1024 * 1024;

/// Refuses a share of the crates for a lint that does not go crate by crate: it would run whole in every share
pub(crate) fn check_shard(opts: &Options, config: &Config) -> Result<(), CheckError> {
    if opts.shard.is_none() {
        return Ok(());
    }
    let by_crate: Vec<&str> = analyses()
        .iter()
        .flat_map(|a| a.by_crate())
        .copied()
        .collect();
    let whole = lints().into_iter().find(|m| {
        config.enabled(m.id)
            && opts.only.iter().any(|o| m.is(o) || m.category == o)
            && !by_crate.contains(&m.id)
    });
    match whole {
        None if !opts.only.is_empty() => Ok(()),
        m => Err(CheckError::Part(format!(
            "--shard: {} not go crate by crate; --only takes {} with it",
            m.map_or("the lints of a whole run do".to_owned(), |m| format!(
                "{} does",
                m.id
            )),
            by_crate.join(" and ")
        ))),
    }
}

/// What a run that keeps or takes in results is about; None for any other run
pub(crate) fn origin(project: &Project, opts: &Options) -> Result<Option<Origin>, CheckError> {
    if opts.save.is_none() && opts.with.is_empty() {
        return Ok(None);
    }
    let source = sl_model::git::tracked_state(&project.root).map_err(|e| {
        CheckError::Part(format!(
            "--save and --with need the commit a result is about: {e}"
        ))
    })?;
    Ok(Some(Origin {
        version: VERSION.to_owned(),
        source,
        landing: opts.landing,
    }))
}

/// Reads the files of `--with` and puts them together
pub(crate) fn read(files: &[PathBuf], origin: Option<&Origin>) -> Result<Findings, CheckError> {
    let Some(origin) = origin.filter(|_| !files.is_empty()) else {
        return Ok(Findings::default());
    };
    let saved = files
        .iter()
        .map(|f| read_one(f).map_err(|e| CheckError::Part(format!("--with {}: {e}", f.display()))))
        .collect::<Result<Vec<_>, _>>()?;
    Saved::merge(saved, origin).map_err(|e| CheckError::Part(format!("--with: {e}")))
}

fn read_one(file: &Path) -> Result<Saved, std::io::Error> {
    let mut text = String::new();
    let mut from = std::fs::File::open(file)?.take(SAVED_BYTES_MAX + 1);
    from.read_to_string(&mut text)?;
    if from.limit() == 0 {
        return Err(std::io::Error::other(format!(
            "larger than {SAVED_BYTES_MAX} bytes"
        )));
    }
    Ok(serde_json::from_str(&text)?)
}

/// Writes what a run found to the file of `--save`
pub(crate) fn write(
    file: &Path,
    origin: Origin,
    shard: Option<Shard>,
    findings: Findings,
) -> Result<(), CheckError> {
    let saved = Saved {
        schema: SCHEMA.to_owned(),
        origin,
        shard,
        findings,
    };
    serde_json::to_string(&saved)
        .map_err(std::io::Error::from)
        .and_then(|text| std::fs::write(file, text))
        .map_err(|e| CheckError::Part(format!("--save {}: {e}", file.display())))
}
