//! Finding a project's files: a walk from the root that leaves out `target/`, hidden folders and nested cargo
//! projects that are not workspace members (test fixtures), and bounded reads of what it finds.

use exact_units::Bytes;
use sl_core::glob;
use std::io::Read;
use std::path::Path;

/// The most bytes a page may have; a bigger file is not a page a person reads, and is left unread
const PAGE_MAX: Bytes<u64> = Bytes::new(4 * 1024 * 1024);

/// Which folders a walk enters
#[derive(Clone, Copy, PartialEq, Eq)]
enum Enter {
    /// Not the hidden ones
    Shown,
    /// The hidden ones too, but no other checkout and no installed packages
    Hidden,
}

impl Enter {
    /// Whether the walk goes into the folder `name` at `path`
    fn enters(self, name: &str, path: &Path) -> bool {
        match self {
            _ if name == "target" => false,
            Self::Shown => !name.starts_with('.'),
            Self::Hidden => name != ".git" && name != "node_modules" && !path.join(".git").exists(),
        }
    }
}

/// Every file under `root` matching one of `include` and none of `skip`, relative to the root and sorted; `members`
/// are the directories of the workspace members, relative to the root
pub fn files(root: &Path, members: &[&str], include: &[String], skip: &[String]) -> Vec<String> {
    select(root, members, include, skip, Enter::Shown)
}

/// Like [`files`], with those in hidden folders (`.claude/skills`); a folder that is a checkout of its own (a
/// worktree, a submodule) and `node_modules` are left out
pub fn files_with_hidden(
    root: &Path,
    members: &[&str],
    include: &[String],
    skip: &[String],
) -> Vec<String> {
    select(root, members, include, skip, Enter::Hidden)
}

fn select(
    root: &Path,
    members: &[&str],
    include: &[String],
    skip: &[String],
    enter: Enter,
) -> Vec<String> {
    let mut out = Vec::new();
    walk(root, "", members, enter, &mut out);
    out.retain(|f| {
        include.iter().any(|g| glob::matches(g, f)) && !skip.iter().any(|g| glob::matches(g, f))
    });
    out.sort();
    out
}

fn walk(root: &Path, rel: &str, members: &[&str], enter: Enter, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(root.join(rel)) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !enter.enters(&name, &e.path()) {
                continue;
            }
            if e.path().join("Cargo.toml").exists() && !members.contains(&path.as_str()) {
                continue;
            }
            walk(root, &path, members, enter, out);
        } else if ft.is_file() {
            out.push(path);
        }
    }
}

/// A page's text: None when it cannot be read, is not UTF-8 or is over 4 MiB
pub fn read_page(root: &Path, rel: &str) -> Option<String> {
    let f = std::fs::File::open(root.join(rel)).ok()?;
    let mut text = String::new();
    f.take(PAGE_MAX.get() + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= PAGE_MAX.get()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_folders_are_entered_on_request_and_other_checkouts_never() {
        let root = std::env::temp_dir().join(format!("sl_docs-walk-{}", std::process::id()));
        for f in [
            "a/SKILL.md",
            ".claude/skills/b/SKILL.md",
            ".claude/worktrees/w/.git",
            ".claude/worktrees/w/a/SKILL.md",
            ".git/SKILL.md",
            "node_modules/p/SKILL.md",
            "target/SKILL.md",
        ] {
            let path = root.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let all = ["**/SKILL.md".to_owned()];
        let hidden = files_with_hidden(&root, &[], &all, &[]);
        let shown = files(&root, &[], &all, &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(hidden, [".claude/skills/b/SKILL.md", "a/SKILL.md"]);
        assert_eq!(shown, ["a/SKILL.md", "node_modules/p/SKILL.md"]);
    }
}
