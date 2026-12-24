//! The rustfmt adapter: `cargo fmt --all --check --message-format short`, one finding per unformatted file.
//!
//! In the short format cargo fmt prints the absolute path of each file rustfmt would change, one per line, and
//! exits 1 when there is any; a file that does not parse is an error on stderr, also with exit 1.

use sl_analysis::{Analysis, Context, lint};
use sl_core::{Diagnostic, LintMeta, Need, Span};
use std::path::Path;

lint!(RUSTFMT_UNFORMATTED, "X0027", "rustfmt-unformatted", "rustfmt", "every Rust file is formatted the way cargo fmt writes it",
    tool: ("rustfmt", Executable, docs: "https://rust-lang.github.io/rustfmt/"), params: [], needs: [Need::Tool("rustfmt")], fix: None);

/// The rustfmt analysis
pub struct Rustfmt;

/// The registered instance
pub static RUSTFMT: Rustfmt = Rustfmt;

static LINTS: &[&LintMeta] = &[&RUSTFMT_UNFORMATTED];

impl Analysis for Rustfmt {
    fn name(&self) -> &'static str {
        "rustfmt"
    }

    fn lints(&self) -> &'static [&'static LintMeta] {
        LINTS
    }

    fn run(&self, cx: &Context<'_>) {
        let root = &cx.project.root;
        let Some(exe) = sl_tools::find("rustfmt", None) else {
            cx.not_run_all("tool:rustfmt", &sl_tools::missing_reason("rustfmt"));
            return;
        };
        // with members excluded, the checked ones by name: code that does not parse in an excluded crate stops
        // the run otherwise
        let mut args = vec!["fmt"];
        if cx.excluded_members().is_empty() {
            args.push("--all");
        } else {
            for pkg in cx.project.packages.iter().filter(|k| !cx.excluded(&k.name)) {
                args.extend(["-p", pkg.name.as_str()]);
            }
        }
        args.extend(["--check", "--message-format", "short"]);
        let out = match sl_tools::run_subcommand(&exe, &args, root, &[]) {
            Ok(o) => o,
            Err(e) => {
                cx.not_run_all("run:rustfmt", &format!("cannot run cargo fmt: {e}"));
                return;
            }
        };
        let files = parse(&out.stdout, root);
        if out.code != Some(0) && files.is_empty() {
            cx.not_run_all("run:rustfmt", &format!("cargo fmt {}", out.failure()));
            return;
        }
        for f in files {
            let krate = cx
                .project
                .packages
                .iter()
                .filter(|p| p.dir.is_empty() || f.starts_with(&format!("{}/", p.dir)))
                .max_by_key(|p| p.dir.len())
                .map(|p| p.name.clone());
            let mut d = Diagnostic::new(
                "rustfmt-unformatted",
                f.clone(),
                format!("{f} is not formatted"),
            )
            .span(Span::new(&f, 0))
            .help("run `cargo fmt --all`");
            if let Some(k) = krate {
                d = d.krate(k);
            }
            cx.emit(d);
        }
    }
}

/// The files cargo fmt would change, relative to `root`
pub fn parse(stdout: &str, root: &Path) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| Path::new(l).extension().is_some_and(|e| e == "rs"))
        .map(|l| {
            if let Some(rel) = verbatim_in(l, root) {
                return rel;
            }
            Path::new(l)
                .strip_prefix(root)
                .map_or_else(|_| l.to_owned(), |r| r.to_string_lossy().replace('\\', "/"))
        })
        .collect()
}

/// A Windows verbatim path (`\\?\C:\...`, `\\?\UNC\server\...`) relative to `root`, which cargo gives in the plain form.
///
/// rustfmt prints the verbatim form on Windows. None for any other path and for one outside `root`.
fn verbatim_in(path: &str, root: &Path) -> Option<String> {
    let path = plain(path)?;
    let root = root.to_string_lossy();
    let root = plain(&root).unwrap_or_else(|| root.replace('\\', "/"));
    let root = root.trim_end_matches('/');
    // Windows compares names without case, and the drive letter comes in both
    let same = path.get(..root.len())?.eq_ignore_ascii_case(root);
    let rel = path.get(root.len()..)?.strip_prefix('/')?;
    same.then(|| rel.to_owned())
}

/// A verbatim path in its plain form, with `/`; None when it is not verbatim
fn plain(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    let plain = rest
        .strip_prefix(r"UNC\")
        .map_or_else(|| rest.to_owned(), |share| format!(r"\\{share}"));
    Some(plain.replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn files_relative_to_root() {
        let got = super::parse(
            include_str!("../tests/samples/fmt-short.txt"),
            std::path::Path::new("/work/sample"),
        );
        assert_eq!(got, vec!["src/lib.rs".to_owned()]);
    }

    #[test]
    fn verbatim_windows_paths_relative_to_root() {
        let rel = |line: &str, root: &str| super::parse(line, std::path::Path::new(root));
        assert_eq!(
            rel(r"\\?\C:\work\sample\src\lib.rs", r"C:\work\sample"),
            ["src/lib.rs"]
        );
        assert_eq!(
            rel(r"\\?\C:\work\sample\src\lib.rs", r"c:\work\sample"),
            ["src/lib.rs"]
        );
        assert_eq!(
            rel(r"\\?\UNC\nas\work\src\lib.rs", r"\\nas\work"),
            ["src/lib.rs"]
        );
        // a sibling that shares the root's first letters is outside it
        let outside = r"\\?\C:\work\sample2\src\lib.rs";
        assert_eq!(rel(outside, r"C:\work\sample"), [outside]);
    }
}
