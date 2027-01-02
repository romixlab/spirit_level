# Features

Status: ✅ done · 🚧 in progress · 📋 planned · 🐛 bug. Ids are stable; never renumber or reuse.

## CFG - configuration format

- ✅ `CFG-1` Tiers as TOML files that extend each other; a project extends one or several, or a shared file by path (`sl_config`).
- ✅ `CFG-2` Overrides per lint: level, parameters, required reason, optional expiry (date or release); expired fails.
- ✅ `CFG-3` Unknown keys, lint ids, parameters and wrong types fail loudly with file and line.
- ✅ `CFG-4` Scoped exceptions by crate or path glob: level and/or parameters, reason, expiry.
- ✅ `CFG-5` The crate map: layers with allow lists, crates with layer and flags, forbid, external, third-party.
- ✅ `CFG-6` `foreign-map-keys`: `[map-file] foreign` names the key paths the map's owner checks; spl leaves them unread, and a typo in an spl key stays an error.
- ✅ `CFG-7` `per-crate-tiers`: `[[crate-tiers]]` and the map key `tiers` hold chosen crates to more tiers; their levels and parameters resolve per crate.
- ✅ `CFG-8` `exclude-code`: `[[exclude]]` leaves crates or paths out of every lint until a required expiry; the report counts what it left out; workspace-level lints compute on the crates that are checked ([configuration](docs/configuration.md#leaving-code-out)).
- ✅ `CFG-9` `crate-tiers-params-only`: a `[lints.X]` override with parameters but no level is valid when a `[[crate-tiers]]` entry's tiers enable `X`, not only when the project's own `extends` does.
- ✅ `CFG-11` `added-lists`: a parameter of type "list of strings, added to the tiers'" adds up across tiers, the project and exceptions; a shipped tier may set only a lint's parameters.
- ✅ `CFG-12` `commit-waivers`: `[[commit-waivers]]` lets one commit, by 12 or more hex digits, through one lint of the `commits` category; reported unused once the base has the commit ([commits](docs/commits.md#a-commit-already-pushed)).

## ENG - engine and output

- ✅ `ENG-1` Analyses behind one trait; needs (resolve, map, tool, nightly) reported as not run.
- ✅ `ENG-2` Source and TOML waivers with reason and optional expiry; `waiver-invalid`, `waiver-unused`.
- ✅ `ENG-3` Text and JSON reports; exit codes 0, 1, 2, 3.
- ✅ `ENG-4` Exact fixes applied with `--fix`.
- 📋 `ENG-5` SARIF output.
- ✅ `ENG-6` Baseline: `spirit_level.baseline.toml` records known findings by lint, crate and item; known ones warn, new ones keep their level; `spl baseline write`, `--add`, `prune`; `baseline-invalid`, `baseline-unused` ([baseline](docs/baseline.md)).
- ✅ `ENG-7` Grouped text output: by lint (an adapter rule is its own group), crate or file; deny first, by count; 5 places, `--all` for every one; JSON stays complete and ungrouped (`sl_report::text`).
- ✅ `ENG-8` Exact spans (`end_column`) and a source excerpt per group drawn with annotate-snippets, `--excerpts N` (`sl_report::excerpt`).
- ✅ `ENG-9` Stable lint codes (group letter and four digits) in `LintMeta`, the registry `crates/spirit_level/codes.toml`, `spl codes --check`; codes work wherever ids do; adapter findings carry the tool's rule (`X-clippy:needless_return`).
- ✅ `ENG-10` Commit checks: the branch's commits read once per base (`sl_model::git`), `Spirit-Level: allow(...)` trailers as commit waivers, `--landing` runs ([commits](docs/commits.md)).
- ✅ `ENG-11` `skip-without-firmware`: lints that read the linked ELF are skipped, never failed, when no firmware binary they are enabled on exists ([output](docs/output.md#skipped-lints)).
- ✅ `ENG-12` `commits-after`: a commit lint's `after` names a commit or tag; only the commits after it are checked ([commits](docs/commits.md#which-commits)).
- ✅ `ENG-13` A waiver on its own line covers the next item from its first doc comment or attribute, where findings are reported ([waivers](docs/waivers.md)).
- ✅ `ENG-14` Markdown waivers: `<!-- spirit-level: allow(lint) reason -->` covers its line, the block below or, as the first block, the page ([waivers](docs/waivers.md)).
- ✅ `ENG-16` `run-in-parts`: `--save` keeps what the lints of a run found, `--shard N/M` checks one share of the crates, and `--with` takes the files in, runs every other lint and judges all together; a missing share, another commit or another spl is refused ([output](docs/output.md#a-run-in-parts)).

## CLI - the command

- ✅ `CLI-1` check, explain, lints, tiers, config, init, book, dependents; dynamic completion; version with SHA.
- ✅ `CLI-2` Usage records: every run counts its command and flags in `~/.local/state/spl/usage` (vc_usage); `spl usage` lists them, `--unused` ([usage records](docs/usage.md)).
- ✅ `CLI-3` The binary is `spl`; crate and repo stay spirit_level.
- ✅ `CLI-4` The generic CLI parts from vhrd_cli: `--version` (vc_build), `--color`, error line, exit codes (vc_ui), completion (vc_complete).
- ✅ `CLI-5` Usage records are opt-in, off by default (`vc_usage` USAGE-2): `SPL_USAGE_DIR=DIR` or `SPL_USAGE=on` enables them; `spl usage` says so when off ([usage records](docs/usage.md)).
- ✅ `CLI-6` `cli-secret-flags`: an option whose long name looks like it holds a secret (token, password, secret, api-key) and takes a value is a candidate finding, unless it points at the secret (`--*-file`, `--*-env`).
- ✅ `CLI-7` spl's commands register themselves per module (inventory); the root command, completion and usage signals come from the registry.
- ✅ `CLI-8` `progress-display`: `spl check`, `pages` and `dependents` draw progress on stderr at a terminal (analyses done of planned, each running analysis with its tools and time) and clear it; `--progress auto|always|never`; the engine reports typed `sl_engine::Event`s ([output](docs/output.md#progress)).
- ✅ `CLI-9` Tier ladder: `spl tiers` marks the tiers a project extends; `spl check --next` and `--at TIER` check one rung away with the project's overrides, a per-lint summary first.
- ✅ `CLI-10` `spl badge`: a self-contained SVG README badge with the tier the project extends (`medium +2`) and a level vial whose bubble and colour show the share of lints turned on, between small and big; `readme-badges` asks for it linking the tier's book page and keeps the committed file current ([README badge](docs/badge.md)).
- ✅ `CLI-11` `spl commit-msg FILE`: the commit-message-only lints (`commit-subject-length`, `commit-body-lines`, `commit-tested-line`) on one message, before it is a commit; no cargo metadata, no git history, so a `commit-msg` hook can run it on every commit. Denies with the finding and its limit; passes a project with no `spirit_level.toml`. `commit-prose` and `fixes-tag` still need the branch's history and stay in `spl check`.
- ✅ `CLI-14` `spl features split` turns a single FEATURES.md into `features/<area>/<ID>-<slug>.md`, `features/areas.toml` and a generated index; `spl features index` writes the index (MAN-22).
- ✅ `CLI-15` `spl check --path PATH` reports the findings of the named files and folders only; every lint still reads the whole project ([output](docs/output.md#findings-of-some-files)).
- ✅ `CLI-16` `commit-msg-staged-files`: `spl commit-msg` judges the staged files with the message (`fix-without-test`, `commit-mixed-move`) and the waivers in it, against the parent git will give the commit ([commits](docs/commits.md#before-the-commit-exists)).
- ✅ `CLI-13` With stdout not a terminal, `spl check` with findings and `spl baseline write` that records some end with how to treat findings; JSON and terminals are unchanged ([output](docs/output.md#when-the-output-is-not-a-terminal)).

## DEP - dependents (crater-lite)

- ✅ `DEP-1` `spl dependents`: the repos that build on a library and the crates in them to retest when it changes, from their `Cargo.lock`; `[dependents]` in `spirit_level.toml` turns it on (`sl_dependents`).
- 📋 `DEP-2` `spl dependents --run`: run the listed tests against the changed library through a `[patch]` in a scratch copy of each dependent, never in its checkout; a failure fails the run.

## TIER - shipped tiers

- ✅ `TIER-1` small, small-workspace, medium, big.
- ✅ `TIER-2` embedded: every bedrock_lint check (port of embedded_bedrock's bedrock_lint): `sl_firmware`, `sl_lints_embedded`, `--elf`, migration page.
- ✅ `TIER-3` ai: agent files, terse output, AI-isms, stop-gap smells, agent-config hygiene; stands beside the size tiers.
- ✅ `TIER-4` Clippy set per tier (`[clippy]` in tier files, modelled on rerun's), checked by `tier-clippy-set` (M0025) in the project's `[lints.clippy]` and `clippy.toml`.
- ✅ `TIER-6` `elf-panic-inventory`: `spl panics --elf` lists every panic site of a release ELF (DWARF); `pan-1` holds each to `panics.toml` with a reason ([pan-1](docs/lints/F0110.md)).
- ✅ `TIER-8` `lint-sets`: the size tiers are built from sets by guard (`tiers/sets/`); a project extends a set without its tier; a set reached twice applies once.
- 📋 `TIER-7` `board-safe-state`: `board.toml` `safe` entries per output and `safe_state = "none"`; `flt-11` reads them instead of the function name alone.
- ✅ `TIER-5` `board-lints`: board descriptions (`board.toml`) in the embedded tier: `brd-1`..`brd-7` against the schema, chip data and PCB nets; `[board]` table; the schema and loader `sl_board_model`, moved from embedded_bedrock, published ([Board descriptions](docs/boards.md)).

## MAN - manifest and repo lints

- ✅ `MAN-1` 25 lints: metadata, inheritance, workspace lints and deps, default features, -sys, duplicates, pins, paths, profiles, toolchain, repo files, changelog, justfile, feature docs, naming.
- ✅ `MAN-2` Pin policy per project: `git-dependency-pins` checks branch, default-branch, dev-branch, tag, release or any, separately for own repos.
- ✅ `MAN-3` Survey gaps: `profile-no-lto`, `patch-outside-workspace`, `test-binaries`, `macro-compile-fail`; medium's Clippy set caps bool parameters at one.
- ✅ `MAN-4` `contract-snapshot` (M0030): a crate the map marks contract exports `VERSION` and keeps `schema/v<N>.json` in git; a snapshot the base has never changes.
- 📋 `MAN-5` `git-dependency-pins` also holds git `[patch]` overrides to the pin policy.
- 📋 `MAN-6` `default-members`: a workspace past a size parameter names its main binary in `default-members`.
- 📋 `MAN-7` `example-metadata`: every example carries name, description and category in the manifest; the examples index is generated.
- 📋 `MAN-8` Markdown check of READMEs and docs as a tool adapter.
- ✅ `MAN-9` `fuzz-corpus-test` (M0031): every `fuzz/fuzz_targets/*.rs` has a corpus tracked in git and a `#[test]` naming it.
- ✅ `MAN-10` `ci-workflow` (M0032): `.github/workflows/ci.yml` runs `just lint` and `just test`, or without those recipes Clippy and the tests.
- ✅ `MAN-11` `manifest-homepage` (M0033): `[workspace.package]` (or `[package]`) sets `repository`, and `homepage` equals the book's `site_url`, with an exact fix.
- ✅ `MAN-12` `readme-badges` (M0034): the README carries a badge for the book (`site_url`), the CI workflow (its `badge.svg`), and crates.io and docs.rs per published crate; `--fix` inserts them.
- ✅ `MAN-14` `duplicates-from-deny`: `duplicate-versions` judges cargo-deny's graph (`[graph] targets`) and reads deny.toml's `skip` and `skip-tree`, the one list of accepted duplicates.
- ✅ `MAN-15` `per-target-features`: with deny.toml's `[graph] targets`, a dependency declared for another target turns no feature on; cargo metadata unifies them across targets.
- ✅ `MAN-16` `per-member-graph`: the graph lints walk each checked crate's own feature resolution (default features, every target), not cargo metadata's workspace-unified features ([what each crate builds](docs/configuration.md#what-each-crate-builds)).
- ✅ `MAN-17` `binary-name-chars`: every explicit `[[bin]]` and implicit binary (`src/main.rs`, `src/bin/*.rs`, `src/bin/*/main.rs`) checked against a configurable character set, lowercase ASCII letters and digits by default; in no tier by default.
- ✅ `MAN-13` Pinned toolchain at the base tier: `toolchain-pinned` (M0019) holds every toolchain file to the shipped stable or nightly; `toolchain-overrides-pinned` (M0036) checks `cargo +X` and CI; `--fix` writes them.
- ✅ `MAN-18` `toolchain-overrides-pinned` reads justfiles and workflows with non-ASCII text (emoji, Cyrillic, CJK) without panicking.
- ✅ `MAN-19` `dev-debug-off` (M0037): `[profile.dev]` sets `debug = false` (or `0`/`"none"`), missing counted as cargo's full-debug default; `allow` takes another value with its reason; `--fix` writes it. `profile-defaults` stops demanding `split-debuginfo` once debug is off.
- ✅ `MAN-20` `duplicate-versions` drops a crate reached only through dev-dependency edges, as cargo-deny's own `multiple-versions-include-dev` (default off) does; `true` in deny.toml's `[bans]` adds it back on both sides.
- ✅ `MAN-21` `contract-snapshot-wireweaver`: `contract-snapshot` reads the version from the package (`version = "package"`) and fills `{crate}` `{major}` `{minor}` `{patch}` in the snapshot path, for WireWeaver API crates; `base` takes a tag glob (`v*`, `{crate}-v*`) whose newest tag reachable from HEAD is the base.
- ✅ `MAN-22` Feature tracker as a folder, one Markdown file per feature with YAML front matter (`sl_features`); group R lints: `feature-files` (R0001), `feature-summary-length` (R0002), `feature-index` (R0003, `--fix` writes FEATURES.md), `feature-paths` (R0004), `feature-refs` (R0005: ids in `related`, CHANGELOG entries and `TODO(ID)` exist; also on a single FEATURES.md). In the repo set (warn) and the ai tier (deny, `feature-refs` warn).
- ✅ `MAN-23` `agents-block`: a feature file's `agents` block says what an agent can do with it today, or `inside: REASON` (`sl_features`); `feature-agents` (R0006), `feature-agents-text` (R0007) and `feature-agents-reach` (R0008) check it, on by the set `agent-abilities` alone.

## GRAPH - crate graph and map

- ✅ `GRAPH-1` Map completeness, layer edges, forbidden closures, external form, third-party placement, `_core` rules, crate cycles, crate table, unsafe allow-list (`sl_lints_graph`).
- 📋 `GRAPH-3` `clippy-policy-bans`: clippy.toml bans unbounded channels and wall-clock timers in tests. Raw spawns, blocking calls and colours in UI crates are `UI-1`'s source lints.
- ✅ `GRAPH-4` `crate-folder-layer`: crates sit in `crates/<layer>/<crate>`, a large layer by discipline (map key `discipline`), at most two folders deep; a macro crate and its `_fail` crate may sit beside users that share one layer.
- ✅ `GRAPH-6` `nested-workspaces`: the map key `workspace` puts a crate in a nested workspace; map-complete and the map lints read every workspace the map names.
- ✅ `GRAPH-2` linkme elements and unsafe attributes count as unsafe; crates marked unsafe copy the workspace lints.
- ✅ `GRAPH-5` `licence-per-layer`: the map sets a licence per layer or crate; `map-licence` checks each manifest, `workspace-inheritance` accepts it.
- ✅ `GRAPH-7` `test-layers`: the map key `test` on a layer makes its crates test code for every lint that skips test code.

## SIZE - size and complexity

- ✅ `SIZE-1` Crate, test, module and function lines; cyclomatic complexity.
- ✅ `SIZE-2` `function-lines` ratchet: `target-lines` below the limit reports at most a warning (`Diagnostic::at_most`).
- ✅ `SIZE-3` `crate-folder-size`: crate folders per folder, `max-flat` for a flat `crates/`, `max-crates` for a layer or discipline folder.
- ✅ `SIZE-4` `near-limit-warnings`: every size lint warns past `warn-share` of its limit, naming the headroom; help and pages say when to split and when to ask for an exception.

## CODE - source lints

- ✅ `CODE-1` todo!/unimplemented!, panics and prints in libraries, allows without reason, float and hash determinism, CLI subprocesses (`sl_lints_code`); the unsafe allow-list is GRAPH-1's.
- ✅ `CODE-3` `allow-without-reason` looks inside `cfg_attr(predicate, allow(...))`.
- ✅ `CODE-2` Module-graph SCC share, dead pub items, error enum growth, pub surface (`sl_lints_modules`, `sl_lints_dead`, `sl_lints_errors`, `sl_lints_surface`).
- ✅ `CODE-4` `build-info-env` and `test-support-gated`: build info and test fakes stay out of library builds.
- ✅ `CODE-7` `orphan-source-file`: files under `src/` that no `mod` reaches, test modules and `#[path]` included.
- ✅ `CODE-8` Limits and units: `sized-ints-in-contracts` (map key `contract`), `unit-suffix`, `unbounded-read`.
- ✅ `CODE-10` Assertion policy: `panic-in-library` counts bare `unwrap` and message-less panics; `compound-assert`, `assert-message`, `float-partial-cmp-unwrap`; Clippy `missing_panics_doc`, `debug_assert_with_mut_call`; task classes `[embedded.classes]` with `cls-1`, `cls-2`, `flt-11`, `flt-12`.
- ✅ `CODE-11` exact_units lints (`sl_lints_units`): `exact-units-quantity` and `exact-units-bounds` from small, `exact-units-plain-number` in `units-strict`, `exact-units-in-bodies` in `units-paranoid`; `unit-suffix` only where the quantity lint is off.
- ✅ `CODE-12` `cli-no-abbreviations`: a CLI's unique-prefix abbreviation of a subcommand (clap's `infer_subcommands`) runs that subcommand.
- ✅ `CODE-14` `exact-units-quantity` reads names precisely: a byte buffer is no quantity, `X_per_Y` is a rate, `X_from_Y` a conversion factor, a point in time gets a point type of `exact_units::origins`, time help names `core::time::Duration` (only it in a published crate).
- ✅ `CODE-15` Time core at deny: `exact-units-quantity` parameter `core` caps other words at warn; every size tier denies time; names that repeat their type's unit are reported; the book page on units.
- ✅ `CODE-19` `exact-units-quantity` reach: numbers in wrappers and variants, units from `Duration::from_*` calls and from doc comments (at warn), more quantity and unit words.
- ✅ `CODE-13` `cls-3`: a `service` module holds no call that panics in release, `assert!` included; `panic-in-library` checks library code in every tier, firmware too.
- ✅ `CODE-16` `exact-units-in-bodies` takes locals whose value the syntax shows plain, typed closure parameters, factors by value (`1e-3`, `1e-6`); rounding to places is no conversion.
- ✅ `CODE-18` `unit-in-text`: a number printed beside a unit in a format string, or parsed beside one by hand, in `units-strict`.
- ✅ `CODE-6` `command-registry`: a CLI past a size parameter registers commands per module, not in one central Subcommand enum (estimate).
- ✅ `CODE-5` `build-script-clock`: build.rs reads no clock and finds git through the real git dir, so worktree builds stay clean.
- ✅ `CODE-9` CLI lints (`sl_lints_cli`): spl builds each CLI and checks its help, examples, completion, colour, version line and exit codes; the map key `cli` and the `[cli]` table.
- ✅ `CODE-21` `cli-vc-ui-parse`: a crate that depends on vhrd_cli's `vc_ui` parses its command line through `vc_ui`, whose errors list the choices (vhrd_cli UI-3), not through clap's `parse()` or `get_matches()`.
- ✅ `CODE-22` `duration-is-a-unit`: `exact-units-plain-number` takes `Duration` for a unit type; the parameter `durations` reports it again.
- ✅ `CODE-23` `own-tests-need-pub`: `dead-pub` counts the uses in a package's own tests, benches and examples: they are other crates and need `pub`.

## STATE - shared state (fewer-locks)

- ✅ `STATE-1` Statics with interior mutability, static mut, thread_local state, lock().unwrap() counts, guards across await or I/O, nested locks.
- ✅ `STATE-2` `helper-guard-types`: a lock helper counts only when its return type is a guard (or `Result`/`Option` of one), a method helper only on a call through a type; `self.read()` of a type with its own value-returning `read` is no lock; a channel `send` is not I/O.
- ✅ `STATE-3` `helper-by-path`: a call takes a lock helper's guard only when the called path can name that helper: its module, crate, imports and visibility are followed.

## PROSE - prose and agent text

- ✅ `PROSE-1` Terse-output limits: CHANGELOG entries, commit subjects and bodies, AGENTS.md length, sentences, paragraphs (`sl_lints_prose`).
- ✅ `PROSE-2` AI-isms and agent files: filler, narration, stream-of-thought, emoji, restating comments, diff descriptions; CLAUDE.md pointer, links, stated limits match the lints.
- ✅ `PROSE-3` Fix commits: `fixes-tag` checks `Fixes:` hash and subject, `fix-without-test` wants a test in a fix.
- ✅ `PROSE-4` Commit hygiene: `commit-tested-line` wants a `Tested:` line, `commit-mixed-move` a move without edits.
- ✅ `PROSE-5` url-tracking-params: a link in docs or a comment carries no tracking query parameter (`utm_`, `?si=`, and similar).
- ✅ `PROSE-7` `test-for-trailer`: a later commit on the branch carries the test of a fix and names it in a `Test-For:` trailer ([fix-without-test](docs/lints/P0018.md)).
- ✅ `PROSE-8` `skill-folders`: `skill-front-matter`, `skill-name`, `skill-description`, `skill-body-lines`, `skill-references` and `skill-blocks` (P0022 to P0027) check every `SKILL.md`, hidden folders included; on by the set `skills` alone.

## DOCS - docs as the reader meets them

- ✅ `DOCS-1` Reading metrics per page (`spl pages`, text and JSON) and lints: prose runs, reading time, heading length, sections, code walls, image text, code languages; the `[docs]` table (`sl_docs`, `sl_lints_docs`).
- ✅ `DOCS-2` Zensical book lints: navigation entries that exist, orphan pages, one title per page, admonition syntax, the configuration naming only keys Zensical reads; `zensical.toml` or, the same way, `mkdocs.yml`.
- ✅ `DOCS-3` Readable words: abbreviations spelled out at first use, terms defined before use, one name per concept (a project word list), passive share and Flesch reading ease per page, in `spl pages` and as lints.
- ✅ `DOCS-4` book-build-stamp: a Zensical book's footer carries a build stamp (version, commit, UTC time) and a script showing its age from the reader's own clock.
- ✅ `DOCS-5` readme-index-clash: no docs folder holds both `README.md` and `index.md`, since Zensical does not say which one it builds.
- ✅ `DOCS-7` theme-feature-conflicts: theme features Zensical does not support together, and features that need `project.site_url` set.
- ✅ `DOCS-6` page-links: a link between pages is a relative path to a Markdown file that exists, never `.html` or an absolute site path; checked on every page `[docs]` selects, book or not.
- ✅ `DOCS-8` built-site-pages: `[docs.site]` reads a built site's HTML (zola, Zensical) in place of its Markdown sources for `spl pages` and the reading and word lints; content element, skipped classes, calls to action and terminal captures as keys.
- ✅ `DOCS-9` `book-deploy` (D0022): a book with a `site_url` has one workflow that builds it strict (`zensical build --strict`, `mkdocs build --strict`, or a just recipe running it) and publishes it with `actions/deploy-pages`.
- ✅ `DOCS-10` `[docs.book]`: pages another repo's book takes; `page-links` resolves their links from their place in that book and looks its other pages up in its checkout.
- ✅ `DOCS-11` book-lint-search: the book's search finds a lint by code, id or Clippy name first; each Clippy lint, group and `clippy.toml` setting of the tiers has a generated page (level per tier, reason, Clippy's docs), and tool lints link the tool's docs of the check.
- ✅ `DOCS-12` figures-and-paragraph-runs: `page-figures` (D0023) wants a figure per so many words of a guide; `paragraph-run-words` (D0024) limits paragraphs in a row under headings; `prose-per-element` (D0025) limits a page's prose per list, figure, table or code block; diagram blocks and inline SVG are figures; `spl pages` shows both.
- ✅ `DOCS-13` docs-records: changelogs, feature trackers and agent files are records (`[docs] records`), no longer skipped; lints that assume a page read from its start leave them out.
- ✅ `DOCS-14` glossary-terms: a book that marks glossary terms marks each once in every section that uses it (`glossary-terms`, D0026).
- ✅ `DOCS-15` abbreviations-on-hover: `abbreviation-first-use` takes two lists, `known` (plain) and the book's `docs/abbreviations.toml` (shown on hover by the book kit); it flags an abbreviation in neither and prose that spells one out.
- ✅ `DOCS-16` code-card-links: a code or file card's head links its lines on GitHub at the book's commit, the card links the whole file too and, for a crate listed in `[book] on-crates-io`, to docs.rs; no card opens while the reader selects text. Moved to vhrd_zensical (REFS-2).
- ✅ `DOCS-17` book-kit-settings: `glossary-terms` and `abbreviation-first-use` read the book kit's `vhrd_zensical.*` settings and files through `vz_core`, from `zensical.toml` or `mkdocs.yml`; `book-build-stamp` finds `vz stamp`, `vz prep` and `vz build`.
- ✅ `DOCS-18` link-text-marks: the page model marks link text, and `glossary-terms` does not read it, as it does not read inline code.
- ✅ `DOCS-19` glossary-ignore-phrases: an `ignore` entry of `glossary-terms` that names no term is a phrase, matched as whole words before the terms, so its words are no use of one.
- ✅ `DOCS-20` page-kinds: a page's kind comes from its front matter (`kind`), the `records` patterns, the navigation of its book (`reference-sections`, also of the book `[docs.book] repo` names), then the `reference` patterns; `page-kind` hints at a page laid out to be looked up.
- ✅ `DOCS-21` `known-terms`: `abbreviation-first-use` knows common software terms, the `embedded` tier adds hardware terms, `also-known` adds a repo's, and pages of `[docs.book]` take the long forms of the book in its `repo`.
- ✅ `DOCS-22` book-sources: `page-links` looks a page the book takes from a third repo up in that repo, by the book's `book_sources.toml`: a package through `cargo metadata`, a git repo in its checkout.
- ✅ `DOCS-23` `language-books`: `abbreviation-first-use` reads the abbreviations of a book with a configuration per language (`zensical.en.toml`).

## AI - code written with agents

- ✅ `AI-1` Stop-gap comments, commented-out code, lint-table allows without reason, near-duplicate fns and modules, dead features, leftover files, agent-config secrets, permissions and transcripts (`sl_lints_ai`).
- ✅ `AI-2` `fixme-before-land`: a FIXME is a candidate on the branch and a finding in a landing run; `stop-gap-comments` leaves FIXME to it.
- ✅ `AI-3` `large-blobs`: a git-tracked file over `max-bytes` that matches no glob in `allow`.
- ✅ `AI-4` `due-comments`: `spirit-level: due(2027-01-06) what to do` warns from its day on, or at once when written wrong; `spl check --show-due` lists all with the days left; `stop-gap-comments` accepts it.
- ✅ `AI-5` `near-duplicate-index`: `near-duplicate-fns` compares only functions that share one of their rarest shingles, and finds the same pairs as a comparison of all.

## UI - user interface lints

- ✅ `UI-1` `ui-practice-lints`: UI practices as lints: `ui` tier (toolkit-neutral, calls as parameters), `egui` tier (egui calls, ids, repaints, theme, glyphs); map keys `ui` and `theme` ([UI practices](docs/ui.md)).
- ✅ `UI-2` `ui-unwrap-external-data`: `unwrap`/`expect` on a file, parse or connection call in a UI crate; `panic-in-library` covers only library crates.
- ✅ `UI-6` `egui-panel-api`: `SidePanel`/`TopBottomPanel`, a panel's `.show` on a `Context`, and `App::update`, named as parameters so they follow egui releases.
- ✅ `UI-7` `egui-checklist-menu`: a `menu_button` closure with several checkboxes closes on each click; the shared checklist widget keeps it open.
- ✅ `UI-3` `ui-tooltip-repeats-label`: a tooltip whose text exactly repeats the label of the control it is attached to.
- ✅ `UI-4` `ui-locale-strings`, opt-in: a string literal with a letter, passed to a text call, needs a translation catalogue entry.
- ✅ `UI-5` `ui-hover-text`, candidate: an icon-only or glyph button with no tooltip; glyph detection reuses `egui-status-glyph`'s `glyphs`.

## TOOL - external tools

- ✅ `TOOL-1` Adapters for clippy, cargo-deny, machete, shear, typos, taplo, semver-checks, hakari and geiger (linked), udeps, rustfmt, cargo-audit; cargo checks (MSRV, no_std, wasm, doc) ([tools](docs/tools.md)).
- ✅ `TOOL-2` `tools-needed`: tools found on PATH with their version checked against a tested range (`tool-version`); `spl tools needed` lists what a project needs, as a table, `crate@version` specs or JSON; any enabled lint that cannot run fails the run (`--allow-warn-not-run` lets warn-level ones through) ([tools](docs/tools.md#installing-the-tools)).
- ✅ `TOOL-3` `deny-licenses` without `deny.toml`: one finding asking for the file, not one per crate (cargo-deny's own default policy allows no licence).
- ✅ `TOOL-4` full-by-default: hakari and geiger are always linked into `spl`, no cargo feature to build them in ([tools](docs/tools.md)).
- ✅ `TOOL-5` `tool-shadowed`: an out-of-range tool with an in-range one further down PATH is named by both path and version, in the table's `shadowed by` column, the JSON `shadow` field and the lint's help; `--spec`/`--components` skip it ([tools](docs/tools.md#a-tool-shadowed-on-path)).
- ✅ `TOOL-6` tested ranges widened for cargo-deny 0.21 and cargo-machete 0.10: both parse unchanged, so only `tools.toml` and its tests move.
- ✅ `TOOL-7` cargo-udeps runs on the pinned nightly: `toolchain-pinned`'s `nightly` (`Config::pinned_nightly`), never the plain `nightly` alias.
- ✅ `TOOL-8` cargo-deny 0.22 in the tested range; `patched` and `yanked` advisory findings get the right help.
- ✅ `TOOL-9` `cargo-doc-retry`: `cargo-doc` retries once in a new folder when a shared file of `target/doc` is broken, and says so; a failed build quotes the errors that name no place in the project ([tools](docs/tools.md)).
- ✅ `TOOL-10` `windows-tool-lookup`: a tool is looked up on PATH under the file name of the system, `typos.exe` on Windows.
- ✅ `TOOL-11` `taplo-command-line`: `taplo-fmt` passes the files in runs that fit the command line of Windows, however many a project has.
- ✅ `TOOL-12` `rustfmt-verbatim-paths`: `rustfmt-unformatted` names a file relative to the project on Windows too, where rustfmt prints `\\?\C:\...`.
- ✅ `TOOL-13` `msrv-shared-build`: `cargo-msrv` builds in the normal target directory when the `rust-version` is the project's own compiler, so `cargo-doc` and it share one build ([tools](docs/tools.md#cargo-checks)).

## BOOK - the book

- ✅ `BOOK-1` Lint and tier pages generated from metadata; `book --check` fails when stale.
- ✅ `BOOK-2` Logo and brand assets from a Typst source (`assets/`); book favicon, header logo, README header.
- ✅ `BOOK-3` book-stamp: a book's footer build stamp (crate version, git commit, build time) and the reader-clock age script, serving `book-build-stamp` (D0017). Moved to vhrd_zensical (STAMP-1).
- ✅ `BOOK-4` `spl book sample`: a sample project's coloured `spl check` report as an SVG picture for the README; `book sample --check` fails when stale.
- ✅ `BOOK-5` The book is published at spl.vhrd.tech from GitHub Actions; CI runs `just lint` and `just test`.
- ✅ `BOOK-6` Coloured check output in the book: `<!-- spirit-level:check PATH ... -->` blocks of hand-written pages, written by `spl book docs` as HTML from the CLI's own colours; `book docs --check` fails when stale.
- ✅ `BOOK-7` book-refs: glossary terms `[[term]]`, code links `` [`Item`] `` and file links `` [`file.rs:section`] `` in any Zensical book, each with a card; an unknown name fails the build. Moved to vhrd_zensical (REFS-1).
- ✅ `BOOK-8` console-lexer: `console` blocks colour each command, subcommand and flag; `rust` blocks mark every macro call; the book's code takes a colour per token kind. Moved to vhrd_zensical (LEX-1).
- ✅ `BOOK-9` book-build-stamp: the book's footer shows the version, commit and build time with the build's age. Moved to vhrd_zensical (STAMP-1).
- ✅ `BOOK-10` firmware-page: the Firmware page says which crates count as firmware and what the embedded lints need; it replaces the bedrock-lint migration guide.

## TESTKIT - the golden fixture harness

- ✅ `TESTKIT-1` `BLESS=1` rewrites only the fixture cases whose findings changed; an untouched case, including a `[params]` table, round-trips byte for byte (`sl_testkit::bless`).
- ✅ `TESTKIT-2` `finding-end-line`: `to = N` in a fixture's `[[finding]]` checks the last line of its primary span.
- ✅ `TESTKIT-3` `contains` in a fixture's `[[finding]]` matches the help as well as the message.
