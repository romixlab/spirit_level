//! Size and complexity lints, one analysis: [`SIZE`].

use sl_analysis::syntax::{complexity, functions, without_tests};
use sl_analysis::{Analysis, Context, lint};
use sl_core::{Diagnostic, Level, LintMeta, Span};
use sl_model::{FileKind, LineCount, count_lines};
use std::collections::BTreeMap;

lint!(CRATE_LINES, "S0001", "crate-lines", "size", "a crate's src/ stays under its line limit",
    params: [("max-lines", Int, "20000", "code lines in src/ above which a crate is reported"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);
lint!(TEST_LINES, "S0005", "test-lines", "size", "a library's or binary's test code stays under its line limit",
    params: [("max-lines", Int, "20000", "code lines in tests/, benches/ and examples/ above which a crate is reported"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);
lint!(MODULE_LINES, "S0004", "module-lines", "size", "a source file stays under its line limit",
    params: [("max-lines", Int, "1000", "code lines of one file above which it is reported"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);
lint!(FUNCTION_LINES, "S0003", "function-lines", "size", "a function stays under its line limit",
    params: [("max-lines", Int, "150", "code lines of one function above which it is reported"),
             ("target-lines", Int, "0", "a lower limit to tighten toward: a function above it but within max-lines is reported as a warning at most; 0: none"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);
lint!(CRATE_FOLDER_SIZE, "S0006", "crate-folder-size", "size", "a folder holds no more crate folders than its limit",
    params: [("max-flat", Int, "80", "crate folders side by side in a folder that is not a layer folder (a flat crates/) above which it is reported"),
             ("max-crates", Int, "100", "crate folders in one layer or discipline folder above which it is reported"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);
lint!(FUNCTION_COMPLEXITY, "S0002", "function-complexity", "size", "a function's cyclomatic complexity stays under its limit",
    params: [("max", Int, "15", "the highest complexity allowed"),
             ("warn-share", Float, "0.9", "share of the limit past which a finding is a warning before the limit; 1: none")],
    needs: [], fix: None);

/// The size analysis
pub struct Size;

/// The registered instance
pub static SIZE: Size = Size;

static LINTS: &[&LintMeta] = &[
    &CRATE_LINES,
    &TEST_LINES,
    &MODULE_LINES,
    &FUNCTION_LINES,
    &FUNCTION_COMPLEXITY,
    &CRATE_FOLDER_SIZE,
];

// Each help weighs a split along a real seam against an exception asked of the owner.
const CRATE_HELP: &str = "split it along a real seam: where module-graph-scc reports a module cycle in it, the references it lists are spl's cheapest cut; else types, a heavy dependency, parts that change at their own pace. If the crate is one cohesive thing a split would scatter, ask its owner for an exception with a reason and an expiry; never split only to pass";
const TEST_HELP: &str = "split along a real seam: move the tests into a crate of their own, or split the crate they test. If the tests are one cohesive suite a split would scatter, ask its owner for an exception with a reason and an expiry; never split only to pass";
const MODULE_HELP: &str = "split it along a real seam, by what its parts are about; a type and its impls can move to a file of their own. If the file is one cohesive thing a split would scatter, such as one table, ask its owner for an exception with a reason and an expiry; never split only to pass";
const FUNCTION_HELP: &str = "split it along a real seam, into steps with names; a long match often wants a function per arm. If it is one cohesive thing a split would scatter, such as a flat table, ask its owner for a waiver with a reason and an expiry; never split only to pass";
const COMPLEXITY_HELP: &str = "split it along a real seam: pull branches out into functions or a table; early returns flatten nesting. If it is one cohesive decision a split would scatter, ask its owner for a waiver with a reason and an expiry; never split only to pass";
const FLAT_HELP: &str = "group the crates along a real seam, by layer, crates/<layer>/<crate>, as the crate map's layers say; a layer of about 100 crates then splits by discipline. If the folder is one cohesive set a regrouping would scatter, ask its owner for a raised max-flat with a reason and an expiry; never move crates only to pass";
const LAYER_HELP: &str = "split the layer folder along a real seam, by discipline, crates/<layer>/<discipline>/<crate>, with the map key `discipline`. If the layer is one cohesive set a split would scatter, ask its owner for a raised max-crates with a reason and an expiry; never move crates only to pass";

/// Where a measure stands against its limit
enum Against {
    /// Past the limit: reported at the lint's level
    Over,
    /// Past the lint's `warn-share` of the limit but within it: a warning, with what is left
    Near(i64),
    /// Not reported
    Under,
}

impl Against {
    fn of(count: i64, max: i64, share: f64) -> Self {
        if count > max {
            Self::Over
        } else if count as f64 > share * max as f64 {
            Self::Near(max - count)
        } else {
            Self::Under
        }
    }

    /// The finding with the message of its case, capped at warn when near; None when under
    fn finding(
        self,
        lint: &str,
        item: impl Into<String>,
        over: impl FnOnce() -> String,
        near: impl FnOnce(i64) -> String,
        help: &str,
    ) -> Option<Diagnostic> {
        match self {
            Self::Over => Some(Diagnostic::new(lint, item, over()).help(help)),
            Self::Near(left) => Some(
                Diagnostic::new(lint, item, near(left))
                    .at_most(Level::Warn)
                    .help(format!("the limit is near, plan it now: {help}")),
            ),
            Self::Under => None,
        }
    }
}

impl Analysis for Size {
    fn name(&self) -> &'static str {
        "size"
    }

    fn lints(&self) -> &'static [&'static LintMeta] {
        LINTS
    }

    fn run(&self, cx: &Context<'_>) {
        let p = cx.project;
        folder_size(cx);
        for pkg in &p.packages {
            if cx
                .map()
                .and_then(|m| m.crates.get(&pkg.name))
                .is_some_and(|c| c.generated)
            {
                continue;
            }
            let files = p.sources(pkg);
            let (mut src, mut test) = (LineCount::default(), LineCount::default());
            for f in files {
                match f.kind {
                    FileKind::Build => {}
                    _ if cx.is_test_file(pkg, f) => test += f.lines,
                    _ => src += f.lines,
                }
            }
            let root = files
                .iter()
                .find(|f| f.is_crate_root())
                .map_or_else(|| pkg.manifest.rel.clone(), |f| f.rel.clone());
            for (id, count, what) in [
                ("crate-lines", src.code, "src/"),
                ("test-lines", test.code, "tests, benches and examples"),
            ] {
                // a crate of nothing but tests is where the help sends them: test-binaries judges it, by its binaries
                if id == "test-lines" && src.code == 0 {
                    continue;
                }
                let params = cx.params_for(id, pkg);
                let max = params.int("max-lines");
                let name = &pkg.name;
                let found = Against::of(i64::from(count), max, params.float("warn-share")).finding(
                    id,
                    format!("crate:{name}"),
                    || format!("{name} has {count} code lines in {what} (limit {max})"),
                    |left| format!("{name} has {count} of {max} code lines in {what}, {left} left"),
                    if id == "crate-lines" {
                        CRATE_HELP
                    } else {
                        TEST_HELP
                    },
                );
                if let Some(d) = found {
                    cx.emit(d.span(Span::new(root.clone(), 0)).krate(name).metric(
                        "code-lines",
                        f64::from(count),
                        Some(max as f64),
                    ));
                }
            }
            let module = cx.params_for("module-lines", pkg);
            let (module_max, module_share) = (module.int("max-lines"), module.float("warn-share"));
            let function = cx.params_for("function-lines", pkg);
            let (fn_max, fn_target, fn_share) = (
                function.int("max-lines"),
                function.int("target-lines"),
                function.float("warn-share"),
            );
            let complex = cx.params_for("function-complexity", pkg);
            let (cx_max, cx_share) = (complex.int("max"), complex.float("warn-share"));
            for f in files
                .iter()
                .filter(|f| f.kind == FileKind::Src && !cx.is_test_file(pkg, f))
            {
                let code = f.lines.code;
                let found = Against::of(i64::from(code), module_max, module_share).finding(
                    "module-lines",
                    format!("file:{}", f.rel),
                    || format!("{} has {code} code lines (limit {module_max})", f.rel),
                    |left| {
                        format!(
                            "{} has {code} of {module_max} code lines, {left} left",
                            f.rel
                        )
                    },
                    MODULE_HELP,
                );
                if let Some(d) = found {
                    cx.emit(d.span(Span::new(f.rel.clone(), 0)).krate(&pkg.name).metric(
                        "code-lines",
                        f64::from(code),
                        Some(module_max as f64),
                    ));
                }
                if !(cx.enabled("function-lines") || cx.enabled("function-complexity")) {
                    continue;
                }
                let Ok(ast) = f.ast() else { continue };
                let ast = without_tests(ast);
                let lines: Vec<&str> = f.text.lines().collect();
                for func in functions(&ast, &f.module) {
                    let (a, b) = func.lines;
                    let body = lines
                        .get(a.saturating_sub(1) as usize..(b as usize).min(lines.len()))
                        .map(|l| l.join("\n"))
                        .unwrap_or_default();
                    let code = count_lines(&body).code;
                    let item = format!("{}::{}", pkg.name, func.path);
                    let span = Span::new(f.rel.clone(), a).to(b);
                    let against = Against::of(i64::from(code), fn_max, fn_share);
                    if !matches!(against, Against::Over)
                        && fn_target > 0
                        && i64::from(code) > fn_target
                    {
                        cx.emit(
                            Diagnostic::new("function-lines", &item, format!("{} has {code} code lines, above the target {fn_target} (limit {fn_max})", func.path))
                                .span(span.clone())
                                .krate(&pkg.name)
                                .metric("code-lines", f64::from(code), Some(fn_target as f64))
                                .at_most(Level::Warn)
                                .help("the limit is moving down to the target: split it into steps with names while it is in hand"),
                        );
                    } else if let Some(d) = against.finding(
                        "function-lines",
                        &item,
                        || format!("{} has {code} code lines (limit {fn_max})", func.path),
                        |left| {
                            format!(
                                "{} has {code} of {fn_max} code lines, {left} left",
                                func.path
                            )
                        },
                        FUNCTION_HELP,
                    ) {
                        cx.emit(d.span(span.clone()).krate(&pkg.name).metric(
                            "code-lines",
                            f64::from(code),
                            Some(fn_max as f64),
                        ));
                    }
                    let c = complexity(func.block);
                    if let Some(d) = Against::of(i64::from(c), cx_max, cx_share).finding(
                        "function-complexity",
                        &item,
                        || {
                            format!(
                                "{} has cyclomatic complexity {c} (limit {cx_max})",
                                func.path
                            )
                        },
                        |left| {
                            format!(
                                "{} has cyclomatic complexity {c} of {cx_max}, {left} left",
                                func.path
                            )
                        },
                        COMPLEXITY_HELP,
                    ) {
                        cx.emit(d.span(span).krate(&pkg.name).metric(
                            "complexity",
                            f64::from(c),
                            Some(cx_max as f64),
                        ));
                    }
                }
            }
        }
    }
}

/// `crate-folder-size`: counts the crate folders in each folder that holds some
fn folder_size(cx: &Context<'_>) {
    let p = cx.project;
    let mut folders: BTreeMap<&str, u32> = BTreeMap::new();
    for pkg in p
        .packages
        .iter()
        .filter(|pkg| !pkg.dir.is_empty() && !cx.excluded(&pkg.name))
    {
        let parent = pkg.dir.rsplit_once('/').map_or("", |(parent, _)| parent);
        *folders.entry(parent).or_default() += 1;
    }
    let is_layer = |name: &str| cx.map().is_some_and(|m| m.layer(name).is_some());
    let params = cx.params("crate-folder-size");
    let share = params.float("warn-share");
    let root = &p.root_manifest;
    let span = Span::new(root.rel.clone(), root.line(&["workspace", "members"]));
    for (folder, count) in folders {
        let mut names = folder.rsplit('/');
        let name = names.next().unwrap_or_default();
        let layered = is_layer(name) || names.next().is_some_and(is_layer);
        let (max, help) = if layered {
            (params.int("max-crates"), LAYER_HELP)
        } else {
            (params.int("max-flat"), FLAT_HELP)
        };
        let shown = if folder.is_empty() {
            "the workspace root"
        } else {
            folder
        };
        let found = Against::of(i64::from(count), max, share).finding(
            "crate-folder-size",
            format!("folder:{folder}"),
            || format!("{shown} holds {count} crate folders (limit {max})"),
            |left| format!("{shown} holds {count} of {max} crate folders, {left} left"),
            help,
        );
        if let Some(d) = found {
            cx.emit(d.span(span.clone()).metric(
                "crate-folders",
                f64::from(count),
                Some(max as f64),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_help_and_page_weighs_a_split_against_an_exception() {
        for help in [
            CRATE_HELP,
            TEST_HELP,
            MODULE_HELP,
            FUNCTION_HELP,
            COMPLEXITY_HELP,
            FLAT_HELP,
            LAYER_HELP,
        ] {
            assert!(help.contains("a real seam"), "{help}");
            assert!(help.contains("ask its owner"), "{help}");
            assert!(help.contains("a reason and an expiry"), "{help}");
            assert!(help.contains("only to pass"), "{help}");
        }
        assert!(CRATE_HELP.contains("module-graph-scc"), "{CRATE_HELP}");
        for meta in LINTS {
            let path = format!("{}/docs/{}.md", env!("CARGO_MANIFEST_DIR"), meta.id);
            let page = std::fs::read_to_string(&path).expect("every lint has its page");
            assert!(page.contains("\n## Split or exception\n"), "{path}");
            assert!(page.contains("\n## Near the limit\n"), "{path}");
        }
        let page = include_str!("../docs/crate-lines.md");
        assert!(page.contains("module-graph-scc"), "crate-lines.md");
    }
}
