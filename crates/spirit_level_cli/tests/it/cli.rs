//! The `spl` binary driven as a person or CI would: exit codes, text and JSON output, `--fix`,
//! configuration errors, expiries, `explain`, `lints`, `init`.
#![expect(
    clippy::let_underscore_must_use,
    reason = "a test removes its scratch directory as far as it can"
)]

use std::path::{Path, PathBuf};
use std::process::Output;

/// A scratch project directory, removed on drop
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("sl_cli_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (p, t) in files {
            let f = dir.join(p);
            std::fs::create_dir_all(f.parent().expect("a file path has a parent"))
                .expect("create the scratch directory");
            std::fs::write(f, t).expect("write a scratch file");
        }
        Self(dir)
    }

    fn read(&self, p: &str) -> String {
        std::fs::read_to_string(self.0.join(p)).expect("read a scratch file")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(dir: &Path, args: &[&str]) -> Output {
    crate::spl()
        .args(args)
        .current_dir(dir)
        .env("SPIRIT_LEVEL_TODAY", "2026-11-13")
        .env("NO_COLOR", "1")
        .output()
        .expect("spl starts")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

const ROOT: &str = "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n\n[workspace.package]\nedition = \"2024\"\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n";
const A: &str =
    "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition.workspace = true\ndescription = \"a\"\n";

fn workspace(config: &str) -> Scratch {
    Scratch::new(
        &format!(
            "{:x}",
            config.len() * 31 + config.bytes().map(usize::from).sum::<usize>()
        ),
        &[
            ("Cargo.toml", ROOT),
            ("crates/a/Cargo.toml", A),
            ("crates/a/src/lib.rs", "//! a\n"),
            ("spirit_level.toml", config),
        ],
    )
}

#[test]
fn denied_finding_exits_1_and_fix_repairs_it() {
    let p =
        workspace("[lints.workspace-lints]\nlevel = \"deny\"\nreason = \"policy in one table\"\n");
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("deny M0024 workspace-lints ×1"), "{t}");
    assert!(
        t.contains("  crates/a/Cargo.toml  a does not inherit"),
        "{t}"
    );
    assert!(
        t.contains("fix (--fix): add [lints] workspace = true"),
        "{t}"
    );

    let o = run(&p.0, &["check", "--fix"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(
        p.read("crates/a/Cargo.toml")
            .ends_with("\n[lints]\nworkspace = true\n")
    );
}

/// A workspace of the crates `a` and `ab`, neither inheriting the workspace lints
fn two_crates(name: &str) -> Scratch {
    Scratch::new(
        name,
        &[
            ("Cargo.toml", ROOT),
            ("crates/a/Cargo.toml", A),
            ("crates/a/src/lib.rs", "//! a\n"),
            ("crates/ab/Cargo.toml", &A.replace("\"a\"", "\"ab\"")),
            ("crates/ab/src/lib.rs", "//! ab\n"),
            (
                "spirit_level.toml",
                "[lints.workspace-lints]\nlevel = \"deny\"\nreason = \"policy in one table\"\n",
            ),
        ],
    )
}

#[test]
fn path_reports_the_findings_of_the_named_files_only() {
    let p = two_crates("path");
    let all = text(&run(&p.0, &["check"]));
    assert!(all.contains("workspace-lints ×2"), "{all}");

    // a folder, not every path that starts with its name
    let o = run(&p.0, &["check", "--path", "crates/a"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("workspace-lints ×1"), "{t}");
    assert!(t.contains("crates/a/Cargo.toml  a does not"), "{t}");
    assert!(t.contains(", findings of crates/a only: 1 denied"), "{t}");

    // a file, relative to where spl runs; a clean one exits 0 whatever the others have
    let o = run(
        &p.0.join("crates/ab"),
        &["check", "--path", "src/lib.rs", "--path", "Cargo.toml"],
    );
    let t = text(&o);
    assert_eq!(o.status.code(), Some(1), "{t}");
    assert!(t.contains("crates/ab/Cargo.toml  ab does not"), "{t}");
    let o = run(&p.0, &["check", "--path", "crates/a/src/lib.rs"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));

    let o = run(&p.0, &["check", "--format", "json", "--path", "crates/ab/"]);
    let json: serde_json::Value = serde_json::from_slice(&o.stdout).expect("a JSON report");
    assert_eq!(json["paths"], serde_json::json!(["crates/ab"]));
    assert_eq!(json["diagnostics"].as_array().map(Vec::len), Some(1));
}

#[test]
fn path_lists_every_place() {
    let names = ["c1", "c2", "c3", "c4", "c5", "c6", "c7"];
    let p = two_crates("path_all");
    for n in names {
        let dir = p.0.join("crates").join(n);
        std::fs::create_dir_all(dir.join("src")).expect("create a crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            A.replace("\"a\"", &format!("\"{n}\"")),
        )
        .expect("write a manifest");
        std::fs::write(dir.join("src/lib.rs"), "//! c\n").expect("write a source");
    }
    let sampled = text(&run(&p.0, &["check"]));
    assert!(sampled.contains("more: `spl check --all`"), "{sampled}");
    let t = text(&run(&p.0, &["check", "--path", "crates"]));
    assert!(!t.contains(" more: "), "{t}");
    for n in names {
        assert!(
            t.contains(&format!("crates/{n}/Cargo.toml  {n} does")),
            "{t}"
        );
    }
}

#[test]
fn path_keeps_fix_to_the_named_files() {
    let p = two_crates("path_fix");
    let o = run(&p.0, &["check", "--fix", "--path", "crates/ab"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(p.read("crates/ab/Cargo.toml").contains("[lints]"));
    assert!(!p.read("crates/a/Cargo.toml").contains("[lints]"));
}

#[test]
fn a_path_not_in_the_project_is_a_usage_error() {
    let p = two_crates("path_bad");
    for (path, why) in [
        ("crates/none.rs", "--path crates/none.rs: "),
        ("..", "--path ..: not in the project at "),
    ] {
        let o = run(&p.0, &["check", "--path", path]);
        assert_eq!(o.status.code(), Some(2), "{}", text(&o));
        assert!(text(&o).contains(why), "{}", text(&o));
    }
}

#[test]
fn fix_writes_the_licence_the_map_sets() {
    let p = Scratch::new(
        "map_licence",
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n\n[workspace.package]\nlicense = \"AGPL-3.0-only\"\n",
            ),
            (
                "crates/ids/Cargo.toml",
                "[package]\nname = \"ids\"\nversion = \"0.1.0\"\nlicense.workspace = true\n",
            ),
            (
                "crates/cli/Cargo.toml",
                "[package]\nname = \"cli\"\nversion = \"0.1.0\"\nlicense = \"MIT\"\n",
            ),
            (
                "crates/fonts/Cargo.toml",
                "[package]\nname = \"fonts\"\nversion = \"0.1.0\"\n",
            ),
            (
                "crates/math/Cargo.toml",
                "[package]\nname = \"math\"\nversion = \"0.1.0\"\nlicense = { workspace = true }\n",
            ),
            ("crates/math/src/lib.rs", "//! math\n"),
            ("crates/ids/src/lib.rs", "//! ids\n"),
            ("crates/cli/src/lib.rs", "//! cli\n"),
            ("crates/fonts/src/lib.rs", "//! fonts\n"),
            (
                "spirit_level.toml",
                "[lints.map-licence]\nlevel = \"deny\"\nreason = \"r\"\n\n[map.layers.utils]\nallow = [\"utils\"]\nlicence = \"MIT OR Apache-2.0\"\n\n[map.layers.app]\nallow = [\"utils\", \"app\"]\nlicence = \"AGPL-3.0-only\"\n\n[map.crates]\nids = { layer = \"utils\" }\nmath = { layer = \"utils\" }\ncli = { layer = \"app\" }\nfonts = { layer = \"app\", licence = \"MIT OR Apache-2.0\" }\n",
            ),
        ],
    );
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("map-licence ×4"), "{}", text(&o));

    let o = run(&p.0, &["check", "--fix"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(
        p.read("crates/ids/Cargo.toml")
            .ends_with("\nlicense = \"MIT OR Apache-2.0\"\n")
    );
    assert!(
        p.read("crates/math/Cargo.toml")
            .ends_with("\nlicense = \"MIT OR Apache-2.0\"\n")
    );
    assert!(
        p.read("crates/cli/Cargo.toml")
            .ends_with("\nlicense.workspace = true\n")
    );
    assert_eq!(
        p.read("crates/fonts/Cargo.toml"),
        "[package]\nname = \"fonts\"\nlicense = \"MIT OR Apache-2.0\"\nversion = \"0.1.0\"\n"
    );
}

#[test]
fn json_report() {
    let p = workspace("[lints.package-license]\nlevel = \"warn\"\nreason = \"r\"\n");
    let o = run(&p.0, &["check", "--format", "json"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "spirit_level.report/1");
    let d = &v["diagnostics"][0];
    assert_eq!(d["lint"], "package-license");
    assert_eq!(d["level"], "warn");
    assert_eq!(d["krate"], "a");
    assert_eq!(d["spans"][0]["file"], "crates/a/Cargo.toml");
}

#[test]
fn config_errors_exit_2_with_lines() {
    let p = workspace(
        "extends = \"small\"\n[lints.crate-line]\nlevel = \"deny\"\nreason = \"r\"\n[lints.package-license]\nlevel = \"warn\"\n",
    );
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(2));
    let t = text(&o);
    assert!(
        t.contains("spirit_level.toml:2: unknown lint crate-line; did you mean crate-lines?"),
        "{t}"
    );
    assert!(t.contains("lints.package-license needs a reason"), "{t}");
}

#[test]
fn expired_override_fails() {
    let p = workspace(
        "[lints.package-license]\nlevel = \"warn\"\nreason = \"r\"\nexpires = \"2026-11-13\"\n",
    );
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o).contains("expired (2026-11-13)"), "{}", text(&o));
}

#[test]
fn waivers_allow_and_are_checked() {
    let p = workspace(
        "[lints.package-license]\nlevel = \"deny\"\nreason = \"r\"\n\n[lints.waiver-unused]\nlevel = \"deny\"\nreason = \"r\"\n",
    );
    std::fs::write(
        p.0.join("crates/a/Cargo.toml"),
        format!("# spirit-level: allow(package-license) internal tool\n{A}"),
    )
    .unwrap();
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("1 allowed"), "{}", text(&o));
    // the license added: the waiver allows nothing now
    std::fs::write(
        p.0.join("crates/a/Cargo.toml"),
        format!("# spirit-level: allow(package-license) internal tool\n{A}license = \"MIT\"\n"),
    )
    .unwrap();
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(1));
    let t = text(&o);
    assert!(t.contains("deny C0013 waiver-unused ×1"), "{t}");
    assert!(t.contains("  crates/a/Cargo.toml:1  the waiver"), "{t}");
    // the excerpt shows the waiver line, marked
    assert!(t.contains("--> crates/a/Cargo.toml:1"), "{t}");
    assert!(
        t.contains("1 | # spirit-level: allow(package-license)"),
        "{t}"
    );
}

/// A dated comment warns from its day on in every shipped tier, and never fails the run by itself
#[test]
fn a_dated_comment_warns_from_its_day_and_never_fails() {
    let p = workspace("extends = \"small\"\n# dated\n");
    std::fs::write(
        p.0.join("crates/a/src/lib.rs"),
        "//! a\n\n// spirit-level: due(2026-11-13) remove the 16-bit bundle\nmod b {}\n",
    )
    .unwrap();
    for (tier, _) in spirit_level::TIERS {
        let check = |today: &str| {
            let args = [
                "check",
                "--tier",
                tier,
                "--only",
                "due-comments",
                "--show-due",
                "--today",
                today,
            ];
            let o = run(&p.0, &args);
            assert_eq!(o.status.code(), Some(0), "{tier}: {}", text(&o));
            text(&o)
        };
        let t = check("2026-11-12");
        assert!(!t.contains("warn A0013"), "{tier}: {t}");
        if !t.contains("ok: 1 lints ran") {
            // the add-on tiers that do not carry the lint
            assert!(["embedded", "ui", "egui"].contains(tier), "{tier}: {t}");
            continue;
        }
        assert!(
            t.contains(
                "  2026-11-13  1 day left  crates/a/src/lib.rs:3  remove the 16-bit bundle\n"
            ),
            "{tier}: {t}"
        );
        let t = check("2026-11-16");
        assert!(t.contains("warn A0013 due-comments ×1"), "{tier}: {t}");
        assert!(
            t.contains("due since 2026-11-13 (3 days late): remove the 16-bit bundle"),
            "{tier}: {t}"
        );
        assert!(t.contains("  2026-11-13  3 days late  "), "{tier}: {t}");
    }
}

#[test]
fn tiers_without_a_file_and_only() {
    let p = workspace("");
    let o = run(
        &p.0,
        &[
            "check",
            "--tier",
            "small-workspace",
            "--only",
            "workspace-lints",
        ],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("1 lints ran"), "{}", text(&o));
    let o = run(
        &p.0,
        &["check", "--tier", "small", "--only", "no-such-lint"],
    );
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn next_and_at_keep_the_overrides_and_write_nothing() {
    let config = "extends = [\"small-workspace\", \"ai\"]\n\n[lints.publish-false]\nlevel = \"allow\"\nreason = \"published later\"\n";
    let p = workspace(config);
    let o = run(
        &p.0,
        &[
            "check",
            "--next",
            "--only",
            "rust-version-set",
            "--only",
            "publish-false",
        ],
    );
    let t = text(&o);
    assert!(t.starts_with("at small-workspace -> medium"), "{t}");
    assert!(t.contains("rust-version-set  off, new"), "{t}");
    assert!(!t.contains("publish-false"), "the override holds: {t}");
    assert_eq!(p.read("spirit_level.toml"), config);
    let o = run(
        &p.0,
        &["check", "--at", "small", "--only", "rust-version-set"],
    );
    assert!(text(&o).contains("no finding at small"), "{}", text(&o));
    let o = run(&p.0, &["check", "--at", "ai"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("not a ladder tier"), "{}", text(&o));
    let o = run(&p.0, &["tiers"]);
    let t = text(&o);
    assert!(t.lines().any(|l| l.starts_with("* small-workspace")), "{t}");
    assert!(t.lines().any(|l| l.starts_with("* ai")), "{t}");
    assert!(t.lines().any(|l| l.starts_with("  medium")), "{t}");
    assert!(t.contains("checks it at medium"), "{t}");
}

#[test]
fn explain_lints_tiers_init() {
    let p = Scratch::new(
        "init",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"x\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            ("src/lib.rs", ""),
        ],
    );
    let o = run(&p.0, &["explain", "workspace-lints"]);
    assert!(
        text(&o).starts_with("# M0024 workspace-lints"),
        "{}",
        text(&o)
    );
    let o = run(&p.0, &["explain", "M0024"]);
    assert!(
        text(&o).starts_with("# M0024 workspace-lints"),
        "{}",
        text(&o)
    );
    let o = run(&p.0, &["lints"]);
    assert!(text(&o).contains("crate-lines"));
    let o = run(&p.0, &["tiers"]);
    assert!(text(&o).contains("small-workspace"));
    let o = run(&p.0, &["init", "--tier", "small"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(p.read("spirit_level.toml").contains("extends = \"small\""));
    let o = run(&p.0, &["init", "--tier", "small"]);
    assert_eq!(o.status.code(), Some(2));
}

/// The fixture library and its dependents of `sl_dependents`, copied into a scratch folder
fn dependents_fixtures(name: &str) -> Scratch {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("create a scratch folder");
        for e in std::fs::read_dir(from)
            .expect("read a fixture folder")
            .flatten()
        {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                copy(&src, &dst);
            } else {
                std::fs::copy(&src, &dst).expect("copy a fixture file");
            }
        }
    }
    let s = Scratch::new(name, &[]);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../sl_dependents/tests/fixtures"),
        &s.0,
    );
    s
}

#[test]
fn dependents_lists_crates_to_retest() {
    let s = dependents_fixtures("dependents");
    let lib = s.0.join("lib");
    let o = run(&lib, &["dependents", "--all"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    assert!(
        t.starts_with("lib: every crate counts as changed (--all)"),
        "{t}"
    );
    assert!(t.contains("  a_app   lib_io through a_core\n"), "{t}");
    assert!(
        t.contains("next: cd ")
            && t.contains("app_a && cargo nextest run -p a_app -p a_core -p a_tool"),
        "{t}"
    );
    assert!(
        t.contains("path: ../lib/crates/lib_core, builds against this checkout"),
        "{t}"
    );
    assert!(t.contains("4 crates to retest in 2 repos"), "{t}");

    let o = run(&lib, &["dependents", "--all", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("JSON");
    assert_eq!(v["schema"], "spirit_level.dependents/1");
    assert_eq!(v["retest"][1]["command"], "cargo nextest run -p b");
    assert_eq!(v["retest"][0]["sources"][0]["kind"], "git");

    // without git, measuring change needs --all
    let o = run(&lib, &["dependents"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains("--all counts every crate"),
        "{}",
        text(&o)
    );
}

#[test]
fn dependents_are_off_without_the_table() {
    let p = workspace("extends = \"small\"\n");
    let o = run(&p.0, &["dependents"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o).starts_with("dependents are off"), "{}", text(&o));
    let o = run(&p.0, &["dependents", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("JSON");
    assert_eq!(v["enabled"], false);
}

#[test]
fn pages_table_detail_and_json() {
    let p = workspace("extends = \"small\"\n\n[docs]\nreference = [\"docs/ref/**\"]\n");
    let guide = "# Guide\n\nOne two three four five.\n\n## Part\n\n![The board](b.png)\n\nSix seven.\n\nThe MCU is read by a **tier**. Each folder.\n\nA tier is a set. The directory.\n";
    std::fs::create_dir_all(p.0.join("docs/ref")).expect("docs folder");
    std::fs::write(p.0.join("docs/guide.md"), guide).expect("guide");
    std::fs::write(p.0.join("docs/ref/api.md"), "# API\n\nLooked up.\n").expect("reference");
    std::fs::write(
        p.0.join("docs/errors.md"),
        "---\nkind: reference\n---\n# Errors\n",
    )
    .expect("errors");
    let o = run(&p.0, &["pages"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(
        t.lines().next().is_some_and(|l| l.starts_with("page")),
        "{t}"
    );
    assert!(
        t.contains("docs/ref/api.md") && t.contains("reference"),
        "{t}"
    );
    let o = run(&p.0, &["pages", "--page", "docs/guide.md"]);
    let t = text(&o);
    assert!(
        t.starts_with("docs/guide.md (guide, from the default)"),
        "{t}"
    );
    assert!(t.contains("runs (words@line): 5@3 18@9"), "{t}");
    assert!(t.contains("passive sentences 1 of 6"), "{t}");
    assert!(t.contains("abbreviations not spelled out: MCU@11"), "{t}");
    assert!(
        t.contains("terms used before their definition: none"),
        "{t}"
    );
    assert!(
        t.contains("other names for a concept: folder@11 for directory"),
        "{t}"
    );
    let o = run(&p.0, &["pages", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("JSON");
    assert_eq!(v["schema"], "spirit_level.pages/1");
    let from = |page: &str| {
        let pages = v["pages"].as_array().expect("pages");
        let p = pages.iter().find(|p| p["page"] == page).expect("the page");
        format!("{} {}", p["kind"], p["kind_from"])
    };
    assert_eq!(from("docs/ref/api.md"), "\"reference\" \"path\"");
    assert_eq!(from("docs/errors.md"), "\"reference\" \"front-matter\"");
    assert_eq!(from("docs/guide.md"), "\"guide\" \"default\"");
    let g = v["pages"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["page"] == "docs/guide.md"))
        .expect("the guide's row");
    assert_eq!(g["kind"], "guide");
    assert_eq!(g["words"], 25);
    assert_eq!(g["abbreviations"][0]["abbr"], "MCU");
    assert!(g["passive_percent"].is_number(), "{g}");
    assert_eq!(g["figures"], 1);
    let o = run(&p.0, &["pages", "--page", "nope.md"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
}

#[test]
fn pages_and_reading_lints_over_a_built_site() {
    let p = workspace(
        "extends = \"small\"\n\n[docs.site]\ncta-classes = [\"v-btn\"]\nskip-classes = [\"v-label\"]\n\n[lints.image-alt]\nlevel = \"deny\"\nreason = \"test\"\n\n[lints.prose-run-words]\nlevel = \"deny\"\nreason = \"test\"\nmax-words = 5\n",
    );
    let w = |rel: &str, text: &str| {
        let f = p.0.join(rel);
        std::fs::create_dir_all(f.parent().expect("a parent")).expect("a folder");
        std::fs::write(f, text).expect("a file");
    };
    w("config.toml", "base_url = \"https://example.org\"\n");
    w(
        "content/_index.md",
        "+++\ntitle = \"Home\"\n+++\nOne two three four five six seven.\n",
    );
    let o = run(&p.0, &["pages"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains("the built site public/ is missing: build it first (`zola build`)"),
        "{}",
        text(&o)
    );
    w(
        "public/index.html",
        "<html lang=\"en\"><body><nav><p>Home About Blog Contact Shop Team</p></nav>\n<main>\n<p class=\"v-label\">A label of many words that is no prose</p>\n<p>One two three.</p>\n<a class=\"v-btn\" href=\"https://example.org/contact/\">Talk to us now please</a>\n<p>Four five six seven eight nine.</p>\n<figure><img src=\"b.png\"></figure>\n</main></body></html>\n",
    );
    let o = run(&p.0, &["pages", "--page", "public/index.html"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("runs (words@line): 3@4 6@6"), "{t}");
    assert!(t.contains("links 1 internal, 0 external"), "{t}");
    assert!(t.contains("calls to action 1; terminal captures 0"), "{t}");
    let o = run(&p.0, &["pages"]);
    assert!(!text(&o).contains("content/_index.md"), "{}", text(&o));
    let o = run(&p.0, &["check", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).expect("JSON");
    let found: Vec<(String, String)> = v["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|d| {
            (
                d["lint"].as_str().unwrap_or("").to_owned(),
                d["spans"][0]["file"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    for want in ["image-alt", "prose-run-words"] {
        assert!(
            found.contains(&(want.to_owned(), "public/index.html".to_owned())),
            "{want}: {found:?}"
        );
    }
}

#[test]
fn long_help_is_the_about_not_a_flattened_struct_s_rustdoc() {
    let dir = std::env::temp_dir();
    let o = run(&dir, &["--help"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.starts_with("A linter for Rust projects"), "{out}");
    assert!(!out.contains("```"), "{out}");
}

#[test]
fn badge_writes_the_same_bytes_for_the_same_configuration() {
    let w = workspace("extends = [\"medium\", \"ai\", \"units-strict\"]\n");
    let o = run(&w.0, &["badge"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        text(&o).starts_with("wrote .github/spl-badge.svg: medium +2, "),
        "{}",
        text(&o)
    );
    let svg = w.read(".github/spl-badge.svg");
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "{svg}"
    );
    assert!(svg.contains(">medium +2</text>"), "{svg}");
    let printed = run(&w.0, &["badge", "--out", "-"]);
    assert_eq!(String::from_utf8_lossy(&printed.stdout), svg);
    let o = run(&w.0, &["badge", "--out", "docs/b.svg"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(w.read("docs/b.svg"), svg);
}

#[test]
fn readme_badges_fix_writes_the_badge_and_links_the_tier() {
    let p = Scratch::new(
        "spl_badge_fix",
        &[
            ("Cargo.toml", ROOT),
            ("crates/a/Cargo.toml", A),
            ("crates/a/src/lib.rs", "//! a\n"),
            ("README.md", "# a\n\nA workspace.\n"),
            ("spirit_level.toml", "extends = \"medium\"\n"),
        ],
    );
    let check = |fix| {
        let mut args = vec!["check", "--only", "readme-badges"];
        if fix {
            args.push("--fix");
        }
        run(&p.0, &args)
    };
    let o = check(false);
    let t = text(&o);
    assert!(t.contains("there is no .github/spl-badge.svg"), "{t}");
    assert!(
        t.contains("no badge for spirit_level's tier at https://spl.vhrd.tech/tiers/medium/"),
        "{t}"
    );
    let o = check(true);
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        p.read("README.md").contains(
            "[![spirit level](.github/spl-badge.svg)](https://spl.vhrd.tech/tiers/medium/)"
        ),
        "{}",
        p.read("README.md")
    );
    let o = check(false);
    assert!(!text(&o).contains("readme-badges"), "{}", text(&o));
    let printed = run(&p.0, &["badge", "--out", "-"]);
    assert_eq!(
        String::from_utf8_lossy(&printed.stdout),
        p.read(".github/spl-badge.svg")
    );
}

/// Runs git in `dir` with no user configuration
fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.org")
        .env("GIT_COMMITTER_NAME", "fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.org")
        .output()
        .expect("git starts");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn commit_waiver_is_unused_only_while_its_lint_checks_the_commit() {
    let p = workspace(
        "[lints.fix-without-test]\nlevel = \"deny\"\nreason = \"r\"\nafter = \"start\"\n\n[lints.waiver-unused]\nlevel = \"deny\"\nreason = \"r\"\n",
    );
    git(&p.0, &["init", "-q", "-b", "main"]);
    git(&p.0, &["add", "-A"]);
    git(&p.0, &["commit", "-q", "-m", "initial"]);
    git(&p.0, &["tag", "start"]);
    git(&p.0, &["switch", "-q", "-c", "work"]);
    std::fs::write(
        p.0.join("crates/a/src/lib.rs"),
        "//! a\n\n/// One\npub fn one() {}\n",
    )
    .unwrap();
    git(
        &p.0,
        &[
            "commit",
            "-q",
            "-am",
            "Fix the timing on the board\n\nSpirit-Level: allow(fix-without-test) needs the board",
        ],
    );
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("1 allowed"), "{}", text(&o));
    // landed: after..HEAD still holds the commit, base..HEAD does not, so the lint no longer checks it
    git(&p.0, &["switch", "-q", "main"]);
    git(&p.0, &["merge", "-q", "--ff-only", "work"]);
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(!text(&o).contains("waiver-unused"), "{}", text(&o));
}

#[test]
fn a_crate_near_its_line_limit_warns_and_past_it_denies() {
    let p = workspace("[lints.crate-lines]\nlevel = \"deny\"\nreason = \"r\"\nmax-lines = 100\n");
    let lines = |n: usize| {
        let fns: Vec<String> = (0..n).map(|i| format!("pub fn f{i}() {{}}")).collect();
        std::fs::write(
            p.0.join("crates/a/src/lib.rs"),
            format!("//! a\n{}\n", fns.join("\n")),
        )
        .expect("write the crate's source");
    };

    lines(89);
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(!text(&o).contains("crate-lines"), "{}", text(&o));

    lines(91);
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("warn S0001 crate-lines ×1"), "{t}");
    assert!(
        t.contains("a has 91 of 100 code lines in src/, 9 left"),
        "{t}"
    );
    let o = run(&p.0, &["check", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let d = &v["diagnostics"][0];
    assert_eq!(d["lint"], "crate-lines");
    assert_eq!(d["level"], "warn");
    assert_eq!(d["metric"]["value"], 91.0);
    assert_eq!(d["metric"]["limit"], 100.0);
    // a warning that only says the limit is near is never recorded, so the baseline cannot hide the deny past it
    let o = run(
        &p.0,
        &[
            "baseline",
            "write",
            "--reason",
            "r",
            "--expires",
            "2027-06-30",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));

    lines(101);
    let o = run(&p.0, &["check"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("deny S0001 crate-lines ×1"), "{t}");
    assert!(
        t.contains("a has 101 code lines in src/ (limit 100)"),
        "{t}"
    );
}
