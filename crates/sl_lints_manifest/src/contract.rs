//! `contract-snapshot`: a crate the map marks contract exports its version and keeps the schema snapshot of every
//! version in git, and a snapshot the base has never changes.
//!
//! The version is an integer constant of the library root (`pub const VERSION: u32 = 2;`) or the package version
//! (`0.3.0`). The snapshot path is a template in the crate's directory whose placeholders the version fills. The
//! base is a branch, or a tag glob whose newest release tag stands for what was published.

use std::collections::BTreeSet;

use sl_analysis::{Context, syntax};
use sl_core::{Confidence, Diagnostic, Span};
use sl_model::{Package, TargetKind, git};

const ID: &str = "contract-snapshot";

/// A contract's version: its parts, how a snapshot name writes it, and where it is set
struct Version {
    parts: sl_core::Version,
    written: String,
    at: Span,
}

/// Where a contract's version is read
#[derive(Clone, Copy)]
enum Source<'a> {
    /// The integer constant of this name in the library root; version `N` is `N.0.0`
    Const(&'a str),
    /// The package version, `MAJOR.MINOR.PATCH`
    Package,
}

pub(crate) fn run(cx: &Context<'_>) {
    if !cx.enabled(ID) {
        return;
    }
    let Some(map) = cx.map() else { return };
    let p = cx.project;
    let mut reported = BTreeSet::new();
    for pkg in &p.packages {
        if !map.crates.get(&pkg.name).is_some_and(|c| c.contract) {
            continue;
        }
        let params = cx.params_for(ID, pkg);
        let source = match params.str("version") {
            "package" => Source::Package,
            _ => Source::Const(params.str("const")),
        };
        let template = Template {
            text: params.str("snapshot"),
            krate: &pkg.name,
        };
        let Some(root) = lib_root(pkg) else {
            cx.emit(
                Diagnostic::new(
                    ID,
                    &pkg.name,
                    format!("contract crate {} has no library", pkg.name),
                )
                .span(Span::new(pkg.manifest.rel.clone(), 1))
                .krate(&pkg.name)
                .help("a contract is a library every party links: give the crate a src/lib.rs"),
            );
            continue;
        };
        let Some(v) = version(cx, pkg, &root, source, &template) else {
            continue;
        };
        let snap = pkg.path(&template.fill(&v));
        if !p.exists(&snap) {
            cx.emit(
                Diagnostic::new(
                    ID,
                    &snap,
                    format!("{} is at version {} but {snap} is missing", pkg.name, v.written),
                )
                .span(v.at.clone())
                .krate(&pkg.name)
                .help("write the schema of this version to the snapshot and commit it; every party checks against it"),
            );
        } else if let Ok(tracked) = p.tracked()
            && !tracked.contains(&snap)
        {
            cx.emit(
                Diagnostic::new(ID, &snap, format!("{snap} is not in git"))
                    .span(Span::new(snap.clone(), 0))
                    .krate(&pkg.name)
                    .help("commit the snapshot: a snapshot only on one machine checks nothing"),
            );
        }
        let Some(base) = Base::of(cx, pkg, params.str("base"), &mut reported) else {
            continue;
        };
        let tokens = template.tokens(source);
        for old in base.files(cx, pkg) {
            let in_package = old.strip_prefix(&pkg.path("")).unwrap_or(&old);
            if !matches(&tokens, in_package) || !base.changed(cx, &old) {
                continue;
            }
            let help = match source {
                Source::Const(name) => {
                    let n = v.parts.0 + 1;
                    let next = template.fill(&Version {
                        parts: sl_core::Version(n, 0, 0),
                        written: n.to_string(),
                        at: v.at.clone(),
                    });
                    format!(
                        "a released snapshot never changes: restore it, bump {name} to {n} and write the new schema to {next}"
                    )
                }
                Source::Package => format!(
                    "a released snapshot never changes: restore it, bump the package version and write that version's snapshot ({})",
                    template.text
                ),
            };
            cx.emit(
                Diagnostic::new(
                    ID,
                    &old,
                    format!("{old} changed or was removed since {}", base.name),
                )
                .span(Span::new(old.clone(), 1))
                .krate(&pkg.name)
                .help(help),
            );
        }
    }
}

/// The library root of a package, relative to its directory
fn lib_root(pkg: &Package) -> Option<String> {
    pkg.targets
        .iter()
        .zip(&pkg.target_roots)
        .find(|((k, _), _)| *k == TargetKind::Lib)
        .map(|(_, r)| r.clone())
}

/// The contract's version from its source; a finding and `None` when it has none
fn version(
    cx: &Context<'_>,
    pkg: &Package,
    root: &str,
    source: Source<'_>,
    template: &Template<'_>,
) -> Option<Version> {
    match source {
        Source::Const(name) => {
            let found = constant(cx, pkg, root, name);
            if found.is_none() {
                let first = Version {
                    parts: sl_core::Version(1, 0, 0),
                    written: "1".to_owned(),
                    at: Span::new(pkg.path(root), 1),
                };
                cx.emit(
                    Diagnostic::new(
                        ID,
                        &pkg.name,
                        format!(
                            "contract crate {} has no `pub const {name}: u32` in {root}",
                            pkg.name
                        ),
                    )
                    .span(first.at.clone())
                    .krate(&pkg.name)
                    .help(format!(
                        "add `pub const {name}: u32 = 1;` and write its schema snapshot to {}",
                        template.fill(&first)
                    )),
                );
            }
            found
        }
        Source::Package => {
            let at = Span::new(
                pkg.manifest.rel.clone(),
                pkg.manifest.line(&["package", "version"]),
            );
            let parts = sl_core::Version::parse(&pkg.version);
            if parts.is_none() {
                cx.emit(
                    Diagnostic::new(
                        ID,
                        &pkg.name,
                        format!(
                            "contract crate {} is at version {}, not MAJOR.MINOR.PATCH",
                            pkg.name, pkg.version
                        ),
                    )
                    .span(at.clone())
                    .krate(&pkg.name)
                    .help("a snapshot names a release: drop the pre-release or build part of the package version"),
                );
            }
            parts.map(|parts| Version {
                parts,
                written: pkg.version.clone(),
                at,
            })
        }
    }
}

/// `pub const <name>: <integer> = <literal>;` at the top of the library root
fn constant(cx: &Context<'_>, pkg: &Package, root: &str, name: &str) -> Option<Version> {
    let file = cx
        .project
        .sources(pkg)
        .iter()
        .find(|f| f.in_package == root)?;
    file.ast().ok()?.items.iter().find_map(|i| match i {
        syn::Item::Const(c) if c.ident == name && matches!(c.vis, syn::Visibility::Public(_)) => {
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Int(n),
                ..
            }) = &*c.expr
            else {
                return None;
            };
            let value: u64 = n.base10_parse().ok()?;
            Some(Version {
                parts: sl_core::Version(value, 0, 0),
                written: value.to_string(),
                at: Span::new(pkg.path(root), syntax::line(c)),
            })
        }
        _ => None,
    })
}

/// The snapshot path template of a crate, relative to its directory
struct Template<'a> {
    text: &'a str,
    krate: &'a str,
}

/// A piece of a template as a path matches it
#[derive(Debug, PartialEq)]
enum Token<'a> {
    /// This text exactly
    Text(&'a str),
    /// One or more ASCII digits
    Number,
}

impl<'a> Template<'a> {
    /// The snapshot path of a version
    fn fill(&self, v: &Version) -> String {
        self.text
            .replace("{crate}", self.krate)
            .replace("{version}", &v.written)
            .replace("{major}", &v.parts.0.to_string())
            .replace("{minor}", &v.parts.1.to_string())
            .replace("{patch}", &v.parts.2.to_string())
    }

    /// The template as a pattern every version's snapshot path matches; `{version}` is one number for a constant,
    /// three joined by dots for a package version, and an unknown `{...}` is text
    fn tokens(&self, source: Source<'_>) -> Vec<Token<'a>> {
        let mut out = Vec::new();
        let mut rest = self.text;
        while let Some(open) = rest.find('{') {
            let Some(len) = rest[open..].find('}').map(|c| c + 1) else {
                break;
            };
            let placeholder = &rest[open..open + len];
            out.push(Token::Text(&rest[..open]));
            match (placeholder, source) {
                ("{crate}", _) => out.push(Token::Text(self.krate)),
                ("{version}", Source::Package) => out.extend([
                    Token::Number,
                    Token::Text("."),
                    Token::Number,
                    Token::Text("."),
                    Token::Number,
                ]),
                ("{version}" | "{major}" | "{minor}" | "{patch}", _) => out.push(Token::Number),
                _ => out.push(Token::Text(placeholder)),
            }
            rest = &rest[open + len..];
        }
        out.push(Token::Text(rest));
        out.retain(|t| *t != Token::Text(""));
        out
    }
}

/// Whether `path` matches the tokens whole
fn matches(tokens: &[Token<'_>], path: &str) -> bool {
    match tokens.split_first() {
        None => path.is_empty(),
        Some((Token::Text(t), rest)) => path.strip_prefix(t).is_some_and(|p| matches(rest, p)),
        Some((Token::Number, rest)) => {
            let digits = path.bytes().take_while(u8::is_ascii_digit).count();
            (1..=digits).any(|n| matches(rest, &path[n..]))
        }
    }
}

/// The commit a crate's snapshots are compared with: a branch, or the newest release tag of a glob
struct Base {
    name: String,
}

impl Base {
    /// The base of `pkg` from the lint's `base`, where `{crate}` is the package name; `None`, reported, when it
    /// names nothing here. A branch that names nothing is reported once in `reported`, a glob without a tag once
    /// per crate; outside git nothing is compared and nothing reported.
    fn of(
        cx: &Context<'_>,
        pkg: &Package,
        spec: &str,
        reported: &mut BTreeSet<String>,
    ) -> Option<Self> {
        cx.project.tracked().ok()?;
        let root = &cx.project.root;
        let spec = spec.replace("{crate}", &pkg.name);
        if git::is_tag_glob(&spec) {
            if let Ok(Some(name)) = git::newest_tag(root, &spec) {
                return Some(Self { name });
            }
            cx.emit(
                Diagnostic::new(
                    ID,
                    format!("base:{spec}"),
                    format!(
                        "{} not compared: no tag matching `{spec}` is reachable from HEAD",
                        pkg.name
                    ),
                )
                .span(Span::new(pkg.manifest.rel.clone(), 0))
                .krate(&pkg.name)
                .confidence(Confidence::Candidate)
                .help("tag a release of the crate; until then its snapshots may change"),
            );
            return None;
        }
        let commit = format!("{spec}^{{commit}}");
        if git::git(root, &["rev-parse", "--verify", "--quiet", &commit]).is_ok() {
            return Some(Self { name: spec });
        }
        if reported.insert(spec.clone()) {
            cx.emit(
                Diagnostic::new(
                    ID,
                    format!("base:{spec}"),
                    format!("snapshots not compared: the base `{spec}` is not a commit here"),
                )
                .span(Span::new(".git", 0))
                .confidence(Confidence::Candidate)
                .help(
                    "set the lint's `base` to the branch work merges into (`main`, `origin/main`) or a release tag glob (`v*`)",
                ),
            );
        }
        None
    }

    /// The files the base has in a package's directory, relative to the project root
    fn files(&self, cx: &Context<'_>, pkg: &Package) -> Vec<String> {
        let dir = if pkg.dir.is_empty() { "." } else { &pkg.dir };
        git::git(
            &cx.project.root,
            &["ls-tree", "-r", "-z", "--name-only", &self.name, "--", dir],
        )
        .map(|out| {
            out.split('\0')
                .filter(|f| !f.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
    }

    /// Whether `rel` is in the base and differs from the working tree or is gone from it
    fn changed(&self, cx: &Context<'_>, rel: &str) -> bool {
        let Ok(was) = git::git(
            &cx.project.root,
            &["show", &format!("{}:./{rel}", self.name)],
        ) else {
            return false;
        };
        cx.project.read(rel).is_none_or(|now| now != was)
    }
}

#[cfg(test)]
mod tests {
    use super::{Source, Template, Token, Version, matches};
    use sl_core::Span;

    fn ww() -> Template<'static> {
        Template {
            text: "api_snapshots/{crate}_{major}_{minor}_{patch}.ron",
            krate: "ww_adc",
        }
    }

    #[test]
    fn fills_every_placeholder() {
        let v = Version {
            parts: sl_core::Version(0, 3, 1),
            written: "0.3.1".to_owned(),
            at: Span::new("Cargo.toml", 3),
        };
        assert_eq!(ww().fill(&v), "api_snapshots/ww_adc_0_3_1.ron");
        let t = Template {
            text: "schema/{crate}-v{version}.json",
            krate: "foo",
        };
        assert_eq!(t.fill(&v), "schema/foo-v0.3.1.json");
    }

    #[test]
    fn matches_each_version_and_nothing_else() {
        let t = ww().tokens(Source::Package);
        assert_eq!(t.get(1), Some(&Token::Text("ww_adc")));
        assert!(matches(&t, "api_snapshots/ww_adc_0_1_0.ron"));
        assert!(matches(&t, "api_snapshots/ww_adc_10_22_301.ron"));
        assert!(!matches(&t, "api_snapshots/index.toml"));
        assert!(!matches(
            &t,
            "api_snapshots/superseded/ww_adc_0_3_0-trait-Adc-2cc81bee16fb5511.ww"
        ));
        assert!(!matches(&t, "api_snapshots/ww_adc_hl_0_1_0.ron"));
        assert!(!matches(&t, "api_snapshots/ww_adc_0_1.ron"));
    }

    #[test]
    fn version_is_one_number_for_a_constant_and_three_for_a_package() {
        let t = Template {
            text: "schema/v{version}.json",
            krate: "a",
        };
        let c = t.tokens(Source::Const("VERSION"));
        assert!(matches(&c, "schema/v12.json"));
        assert!(!matches(&c, "schema/v1.2.0.json"));
        let p = t.tokens(Source::Package);
        assert!(matches(&p, "schema/v1.2.0.json"));
        assert!(!matches(&p, "schema/v12.json"));
    }

    #[test]
    fn unknown_placeholder_is_text() {
        let t = Template {
            text: "s/{name}_{major}.ron",
            krate: "a",
        };
        let tokens = t.tokens(Source::Package);
        assert!(matches(&tokens, "s/{name}_4.ron"));
        assert!(!matches(&tokens, "s/a_4.ron"));
    }
}
