# Changelog

## [Unreleased]

### Added

- `spl check --save` keeps what its lints found; `--with` takes such files in and runs only the other lints (ENG-16).
- `spl check --shard N/M` checks one share of the crates, for `cargo-no-std` and `cargo-wasm` (ENG-16).

### Changed

- `cargo-msrv` shares the build of `cargo-doc` when the `rust-version` is the project's own compiler (TOOL-13).
- `near-duplicate-fns` no longer compares every pair of functions; it finds the same pairs sooner in large workspaces (AI-5).

### Fixed

- `ui-label-punctuation` (U0008) no longer takes the tooltip of a button built inside the call for its label (UI-1).

## [0.22.2] - 2026-12-31

### Added

- Feature files may hold an `agents` block that says what an agent can do with the feature today (MAN-23).
- `feature-agents`, `feature-agents-text` and `feature-agents-reach` check that block; the set `agent-abilities` turns them on (MAN-23).
- Six `skill-*` lints check the front matter, name, description, length, references and generated blocks of skills (PROSE-8).
- The set `skills` turns on the lints of skill folders; no tier holds it (PROSE-8).

## [0.22.1] - 2026-12-26

### Changed

- `crate-folder-layer` (G0011) accepts a macro crate and its `_fail` crate beside users that share one layer (GRAPH-4).

## [0.22.0] - 2026-12-25

### Added

- `[[commit-waivers]]` in `spirit_level.toml` lets one pushed commit through one commit lint, with a reason (CFG-12).
- `Test-For: <hash>` on a later commit that adds a test satisfies `fix-without-test` for the fix it names (PROSE-7).

### Changed

- `spl commit-msg` judges the staged files too: `fix-without-test` and `commit-mixed-move` refuse a commit before it exists (CLI-16).
- `spl commit-msg` accepts `Spirit-Level: allow(...)` trailers, and reports invalid and unused ones (CLI-16).

### Fixed

- `spl commit-msg` leaves out the diff that `git commit -v` puts below the message (CLI-16).
- `spl commit-msg` reads the project's version, so a release in `expires` is no error (CLI-11).

## [0.21.1] - 2026-12-24

### Fixed

- `git`, `cargo` and the external tools are found on Windows, where executables end in `.exe` (TOOL-10).
- `taplo-fmt` runs on Windows in projects with many TOML files (TOOL-11).
- `rustfmt-unformatted` reports paths relative to the project on Windows (TOOL-12).

## [0.21.0] - 2026-12-23

### Added

- `due-comments` (A0013): a comment `spirit-level: due(2027-01-06) text` becomes a warning on that day (AI-4).
- `spl check --show-due` lists every dated comment with the days left; the JSON report has them under `due` (AI-4).
- `spl check --path PATH` reports only the findings of the named files and folders (CLI-15).

### Changed

- `stop-gap-comments` accepts a valid dated comment (AI-4).

### Fixed

- A waiver after a string that holds `//` or `#` on its line is read (ENG-2).
- A date with a sign in it, `2027-+1-06`, is no longer read as a date (CFG-2).
- `cargo-doc` (X0005) retries once in a new folder when `target/doc` holds a broken shared file, and says so (TOOL-9).
- A failed cargo build quotes the errors that name no place in the project, such as rustdoc's own (TOOL-9).
- `lock-held-across` no longer takes a call for a private or unrelated lock helper of the same name (STATE-3).
- `exact-units-plain-number` no longer reports `Duration`; the parameter `durations = ["Duration"]` turns that on (CODE-22).
- `dead-pub` counts uses in the package's own `tests/`, `benches/` and `examples/`, which need `pub` (CODE-23).
- `abbreviation-first-use` reads the abbreviations of books with a file per language, `zensical.en.toml` (DOCS-23).

## [0.20.0] - 2026-12-21

### Added

- `spl features split` turns FEATURES.md into one file per feature; `spl features index` writes the index (CLI-14).
- Lints R0001 to R0005 check the features/ folder, its summaries, paths, index and the ids others name (MAN-22).

## [0.19.0] - 2026-12-18

### Added

- Every size lint warns past `warn-share` (default 0.9) of its limit and names the headroom left (SIZE-4).

### Changed

- A baseline never records a finding capped at warn; such an entry hid the deny past a limit (SIZE-4).
- Size lints' help and pages weigh a split along a real seam against an owner-approved exception (SIZE-4).

## [0.18.0] - 2026-12-13

### Added

- `cli-vc-ui-parse` (C0044): a crate on `vc_ui` parses through `vc_ui::parse` or `vc_ui::matches`, not clap (CODE-21).

### Changed

- A usage error for a missing argument or subcommand lists the choices with their help texts (CLI-4).

## [0.17.1] - 2026-12-13

### Changed

- X0034 tests cargo-deny up to 0.22; `spl tools needed` installs 0.22.3 (TOOL-8).

### Fixed

- `deny-advisories` names the advisory of `patched` findings and stops giving source help for `yanked` (TOOL-8).

## [0.17.0] - 2026-12-13

### Added

- A piped `spl check` or `baseline write` with findings ends with how to treat them (CLI-13).

### Fixed

- `exact_units` lints suggest only storages that compile: `usize` maps to a fixed width (CODE-11).

## [0.16.0] - 2026-12-13

### Changed

- spirit_level types its own quantities with exact_units; the baseline is gone and `rust-version` is 1.99.
- `Date::from_days` and `Date::days` become `Date::from_epoch` and `Date::since_epoch`, typed in days.

## [0.15.0] - 2026-12-12

### Added

- `exact-units-quantity` reads numbers inside `Result`, `Range`, tuples, `NonZero` and atomics, and enum variants (CODE-19).
- `exact-units-quantity` takes a unit from `Duration::from_*` calls, and from doc comments at warn (CODE-19).
- `exact-units-quantity` knows `duration`, `uptime`, `bitrate`, `torque`, `humidity`, `dbm`, `mah`, `mps2` and more words (CODE-19).
- `exact-units-in-bodies` reports unit-named locals of casts, `Duration` lengths and other plain values (CODE-16).
- `exact-units-in-bodies` reports unit-named closure parameters of a number type (CODE-16).
- `exact-units-in-bodies` factors `1e-3` and `1e-6`; factors and ignored literals match by value (CODE-16).
- `unit-in-text` (C0043): a number printed or parsed beside a unit, in the set `units-strict` at warn (CODE-18).

### Fixed

- `exact-units-in-bodies` no longer reports rounding to places, `(x * 1e3).round() / 1e3`, as a conversion (CODE-16).

## [0.14.0] - 2026-12-12

### Added

- `exact-units-quantity` parameter `core`: findings on other words report at warn at most (CODE-15).
- `exact-units-quantity` knows the unit `usec` (CODE-15).
- `exact-units-quantity` reports a typed value whose name repeats its unit, `timeout_ms: Millis<u32>` (CODE-15).

### Changed

- Size tiers: `exact-units-quantity` denies time units and words; other quantities still warn (CODE-15).

## [0.13.0] - 2026-12-12

### Added

- `page-links`: pages a book takes from third repos are looked up there, by its `book_sources.toml` (DOCS-22).
- `[docs.book] checkouts`: where the git sources of the book's `book_sources.toml` are checked out (DOCS-22).
- Baseline `spirit_level.baseline.toml`: known findings report at warn, new ones at their lint's level (ENG-6).
- `spl baseline write` records findings, `--add` adds new ones with a reason; `spl baseline prune` drops fixed ones (ENG-6).
- `baseline-invalid` (C0041) and `baseline-unused` (C0042) check the baseline's entries (ENG-6).

### Changed

- `exact-units-quantity`: byte buffers pass; `X_per_Y` is a rate, `X_from_Y` a conversion factor (CODE-14).
- `exact-units-quantity`: points in time get `UnixMillis` and its siblings; time help names `core::time::Duration` (CODE-14).
- Fixtures: `contains` in a `[[finding]]` matches the help too (TESTKIT-3).

## [0.12.0] - 2026-12-12

### Added

- Docs lints: a page's kind comes from front matter (`kind`), `records` patterns, the book's nav, then `reference` patterns (DOCS-20).
- `page-kind` (D0027): hint at unmarked reference pages, unknown `kind` values, and a book nav that was not read (DOCS-20).
- `spl pages`: `kind_from` in JSON and the one-page detail names what said the kind (DOCS-20).
- Map key `test` on a layer: its crates count as test code for every lint that skips test code (GRAPH-7).
- Fixtures: `to = N` in a `[[finding]]` checks the last line of the finding's primary span (TESTKIT-2).
- Parameters of type "list of strings, added to the tiers'" add up across tiers, the project and exceptions (CFG-11).
- `abbreviation-first-use`: `also-known` adds a repo's terms; the `embedded` tier adds hardware and firmware terms (DOCS-21).
- `abbreviation-first-use`: pages of `[docs.book]` take long forms from the book in its `repo` checkout (DOCS-21).
- Markdown waivers: `<!-- spirit-level: allow(lint) reason -->` covers a line, a block or the page (ENG-14).

### Changed

- `dead-pub`: uses in crates of a test layer count only with `count-tests` (GRAPH-7).
- A shipped tier may set only a lint's parameters, for when another tier enables it (CFG-11).
- `abbreviation-first-use`: `known` holds common software and networking terms by default (DOCS-21).
- `abbreviation-first-use`: an abbreviation in `known` and in the book's file is judged by its long form (DOCS-21).

### Fixed

- `error-enum-growth` leaves out the files of `#[cfg(test)]` modules, as other code lints do (CODE-2).
- `sentence-words`, `paragraph-sentences`: the span covers every line of the sentence or paragraph (PROSE-1).
- `panic-in-library` skips crates of fuzz target bodies (`fuzz-crates`, `*_fuzz` by default) (CODE-10).
- `static-interior-mutability`, `thread-local-state` skip the state `pthread_atfork` handlers reach (STATE-1).
- `unit-suffix` takes a plural after the quantity word as the unit of a count: `latency_seals`, `batch_size_rows_max` (CODE-8).
- `hakari-generate`, `hakari-manage-deps` check only a workspace with a workspace-hack (`.config/hakari.toml`) (TOOL-1).
- `nested-locks` counts no `RefCell` borrow and no `with` of a `thread_local!` static as a lock (STATE-2).
- Commit lints leave out the commits `base`'s upstream or `origin/<base>` has, when the local base is behind (ENG-10).
- `commit-tested-line` accepts a `Tested:` line anywhere in the body, not only among the trailers (PROSE-4).
- `print-in-library` skips a `println!` of a build script's directive (`cargo:KEY=..`, `cargo::KEY=..`) (CODE-1).
- Text lints skip a code span that goes on over a line end, in docs and comments (PROSE-1).
- `paragraph-sentences` counts no sentence made only of inline code (PROSE-1).
- `test-lines` skips a crate with no code but tests; `test-binaries` judges it by its binaries (SIZE-1).

## [0.11.0] - 2026-12-12

### Added

- `contract-snapshot`: `version = "package"` and snapshot placeholders `{crate}` `{major}` `{minor}` `{patch}`, for WireWeaver crates (MAN-21).
- `contract-snapshot`: `base` takes a tag glob (`v*`, `{crate}-v*`); the newest matching release tag is the base (MAN-21).

### Changed

- `just install` puts spl on PATH through binkeep when it is installed (`deploy/binkeep.toml`), else `cargo install`.

## [0.10.2] - 2026-11-30

### Fixed

- `sentence-words`, `paragraph-sentences`: only a capitalised "No." before a number is the abbreviation (PROSE-1).
- A fence closes only on as long a run as it opened; a nested fence is no prose (PROSE-1).
- `abbreviation-first-use` does not read link text, as `glossary-terms` does not (DOCS-18).

## [0.10.1] - 2026-11-30

### Fixed

- `sentence-words`, `paragraph-sentences`: a number or unit ends a sentence before a capital letter (PROSE-1).
- A `--8<--` snippet include line is no text for docs lints, at any indentation (DOCS-14).
- Lints that count words skip HTML tags, attributes and comments (PROSE-1).

## [0.10.0] - 2026-11-30

### Added

- `glossary-terms`: `ignore` takes phrases (`points into`) whose words are no use of a term (DOCS-19).

### Fixed

- `glossary-terms` no longer reads link text, so a term in a chapter title link is no use (DOCS-18).

## [0.9.1] - 2026-11-25

### Changed

- `commit-subject-length` (P0007): `max-chars` default raised 60 to 72; messages show the new limit (CLI-11).
- spl's own book pins vhrd-zensical 0.2.1 from PyPI, not the git tag (DOCS-17).
- Book settings read through vhrd_zensical 0.3.0: code_refs accepts `sources`, for pages copied from other repositories (DOCS-17).

## [0.9.0] - 2026-11-24

### Changed

- **Breaking:** `glossary-terms` reads the book kit's `vhrd_zensical.glossary` settings, not `spl_book_ext.glossary` (DOCS-17).
- **Breaking:** `abbreviation-first-use` reads long forms from the file `vhrd_zensical.abbreviations` names, `docs/abbreviations.toml` (DOCS-17).
- **Breaking:** `book-build-stamp` finds `vz stamp`, `vz prep` or `vz build` instead of `spl book stamp` (DOCS-17).
- spl's own book takes its lexers, code colours and stamp from vhrd-zensical 0.1.0 (DOCS-17).

### Removed

- **Breaking:** `spl book refs`, the code index and card assets; vhrd_zensical's `vz refs` replaces them (BOOK-7).
- **Breaking:** `spl book stamp`; vhrd_zensical's `vz stamp` replaces it (BOOK-3).
- **Breaking:** Python package `spl_book_ext`; vhrd_zensical's extensions and `vz-console`, `vz-rust` lexers replace it (BOOK-8).
- **Breaking:** `abbreviation-first-use`'s `long-forms` parameter; long forms go into `docs/abbreviations.toml` (DOCS-15).
- **Breaking:** `spirit_level.toml`'s `[book]` table; `on-crates-io` goes into `on_crates_io` of the kit's code link settings (DOCS-16).

## [0.8.1] - 2026-11-24

### Added

- Book cards: the head links the lines on GitHub; code and file cards link the whole file too (DOCS-16).

## [0.8.0] - 2026-11-24

### Added

- `spl commit-msg FILE` checks one commit message's lints fast, for a commit-msg hook (CLI-11).
- Book `console` blocks colour commands, subcommands and flags (`spl_book_ext.shell`) (BOOK-8).
- Book `rust` blocks mark every macro call, such as `lint!`, not only std's (`spl_book_ext.rust`) (BOOK-8).
- Book footer shows the version, commit and build time, with the build's age (BOOK-9).
- Book page Firmware: which crates are firmware, the `--elf` run, what each embedded lint needs (BOOK-10).

### Fixed

- `waiver-unused` no longer flags a landed commit's trailer that `after..HEAD` still reads (ENG-10).
- `spl tools needed --toolchains` names the pinned nightly a nightly tool needs, also with `--all` (TOOL-2).

### Removed

- Book page "Migrating from bedrock-lint" (BOOK-10).

## [0.7.15] - 2026-11-23

### Fixed

- A params-only `[lints.X]` no longer fails when only a `[[crate-tiers]]` entry's tiers enable `X` (CFG-9).

## [0.7.14] - 2026-11-23

### Added

- `spl badge` writes a self-contained SVG README badge: the tier, and a vial showing how strict the configuration is (CLI-10).
- `readme-badges` asks for the spirit_level badge linking the tier's book page and reports an SVG showing another tier (CLI-10).

## [0.7.13] - 2026-11-23

### Fixed

- Lock helpers count only when they return a guard, or a `Result`/`Option` of one (STATE-2).
- A method lock helper no longer matches a free function's call of the same name (STATE-2).
- `lock-held-across` no longer counts a channel `send` as I/O; `send_to` stays (STATE-2).
- `self.lock()` or `self.read()` is no lock where the type's own method of that name returns a value (STATE-2).

## [0.7.12] - 2026-11-23

### Fixed

- Files of a module inside an inline `#[cfg(test)] mod tests { .. }` count as test code (STATE-1).
- `nested-locks` and `lock-held-across` skip a decoder's `read()?` and `read::<T>()`: not a lock (STATE-1).
- `nested-locks` and `lock-held-across` follow guards taken through a workspace's lock helpers (STATE-1).

## [0.7.11] - 2026-11-23

### Fixed

- `lock-unwrap` skips a crate's one lock helper that returns the guard or hands it to a closure (STATE-1).
- `book-build-stamp` counts the stamp and age script that `spl book stamp` writes from a recipe or workflow (DOCS-4).
- `unit-suffix` passes names in its new `exempt` list, by default the protocol fields `ttl` and `hop_limit` (CODE-8).

## [0.7.10] - 2026-11-23

### Added

- Lint sets by guard (`panics`, `deps`, `msrv`, `clippy-pedantic`...): size tiers are their union; extend one alone (TIER-8).

### Changed

- `units-strict` and `units-paranoid` are sets; `extends` applies a tier or set reached twice only once (TIER-8).

### Fixed

- `duplicate-versions` drops a crate reached only through dev-dependency edges, cargo-deny's own default (MAN-20).

## [0.7.9] - 2026-11-21

### Fixed

- `spl book stamp --name` in a virtual workspace takes the version of the member with that name.

## [0.7.8] - 2026-11-21

### Added

- Code cards in the book link to the source on GitHub and, for crates named in `[book] on-crates-io`, to docs.rs (DOCS-16).

### Fixed

- Book cards stay closed while the reader selects text (DOCS-16).
- `dev-debug-off --fix` writes a new `[profile.dev]` when only `[profile.dev.package]` exists, not into that table (MAN-19).

## [0.7.7] - 2026-11-21

### Changed

- Embedded lint docs and messages name the repo `portwright` where a finding was seen (was `typec_dongle`, renamed).

### Fixed

- `agent-session-files`: matches transcripts by format and location, not a source file named `transcript.rs` (AI-1).

## [0.7.6] - 2026-11-21

### Added

- `spl_book_ext.abbreviations`: a tabled abbreviation's long form shows on hover in the book (DOCS-15).
- Lint parameters may be a table of strings (DOCS-15).

### Changed

- `abbreviation-first-use`: an abbreviation is `known` or in `long-forms`; spelling one out is flagged (DOCS-15).

## [0.7.5] - 2026-11-21

### Added

- `spl book refs`: a book's code index of public items, its glossary checked, and the cards' stylesheet and script (BOOK-7).
- `spl_book_ext`: Markdown extensions for `[[term]]` glossary cards and `` [`Item`] `` code cards in any Zensical book (BOOK-7).
- `spl_book_ext`: file and section references `` [`file.rs:section`] `` with code cards; `fn@` and `cfg(...)@` pick an item (BOOK-7).
- `glossary-terms`: a book's glossary term is marked once in every section that uses it, warn from `small` (DOCS-14).

### Changed

- `emoji` allows ❌ by default, the FEATURES.md mark of a dropped item (PROSE-2).

### Fixed

- `page-figures`: a raw `<a href>` around an image follows its target across blank lines too (DOCS-12).

## [0.7.4] - 2026-11-21

### Fixed

- `just dist` builds for a user without the musl target: `rust-toolchain.toml` names it, so rustup adds it.

## [0.7.3] - 2026-11-20

### Added

- `just dist OUT`: a static-musl `spl` bundle, for `tpm dist build`.

## [0.7.2] - 2026-11-20

### Added

- `dev-debug-off`: `[profile.dev]` must set `debug = false`, warn by default (MAN-19).

### Changed

- `profile-defaults` no longer demands `split-debuginfo` when `profile.dev.debug` is off (MAN-19).

## [0.7.1] - 2026-11-20

### Added

- `page-figures` takes `badges` and `figures`: URL parts that make an image a badge, or a figure regardless (DOCS-12).

### Changed

- A badge is an image from a badge service or linked to a page; one linked to an image file is a figure (DOCS-12).

### Fixed

- `toolchain-overrides-pinned` no longer panics on non-ASCII text in a justfile (MAN-18).
- Figures: an `<a>` anchor, a one-line `<details>` drawing and an HTML heading image count right (DOCS-12).

## [0.7.0] - 2026-11-20

### Added

- `page-figures`: a guide has a figure per 600 words of prose beyond the first 500 (DOCS-12).
- `paragraph-run-words`: at most 350 words of paragraphs in a row, headings not counted as breaks (DOCS-12).
- `prose-per-element`: a guide has at most 120 prose words per list, figure, table or code block (DOCS-12).
- `spl pages` shows the longest paragraph run, prose words per figure and per element (DOCS-12).

### Changed

- **Breaking:** `prose-run-words` allows 400 words by default, up from 250 (DOCS-1).
- **Breaking:** `paragraph-sentences` allows 5 sentences by default, up from 2 (PROSE-2).
- **Breaking:** `[docs]` stops skipping changelogs, feature trackers and agent files; they are records now (DOCS-13).
- `emoji` allows four more tracker status marks by default: idea, blocked, to verify, in test (PROSE-2).
- Diagram blocks (`mermaid`, `dot`, `d2` ...) and inline SVG count as figures, not code (DOCS-12).
- Figures: a multi-line `<figure>` counts once, badges and commented-out markup none; captioned, table and object images count (DOCS-12).

### Fixed

- Sentences end at a period after a code span or a bracket: `[`x`]. Next` is two (PROSE-1).

## [0.6.0] - 2026-11-20

### Added

- `toolchain-overrides-pinned` (M0036): justfiles and CI name the pinned toolchain, never `+nightly` or `+stable` (MAN-13).
- `spl check --next` and `--at TIER`: check one ladder tier away, keeping the project's overrides; summary per lint first (CLI-9).

### Changed

- `toolchain-pinned` (M0019) on in every tier: every toolchain file pins 1.100.0 or nightly-2026-11-19; `--fix` (MAN-13).
- `spl tiers` shows the ladder, then the add-ons, marking the tiers the project extends (CLI-9).

### Removed

- **Breaking:** `rust-toolchain-nightly.toml` is no longer read; udeps runs on `toolchain-pinned`'s `nightly`, no plain-`nightly` fallback (TOOL-7).

## [0.5.9] - 2026-11-20

### Added

- `binary-name-chars`: every explicit and implicit binary name uses only an allowed character set, off by default (MAN-17).

## [0.5.8] - 2026-11-19

### Fixed

- A waiver above an item's docs or attributes covers the item (ENG-13).

## [0.5.7] - 2026-11-19

### Fixed

- `no-sys-crates`, `duplicate-versions`, `forbidden-closure`, `geiger-unsafe-deps` resolve features per checked crate, not workspace-unified (MAN-16).
- `duplicate-versions` with deny.toml targets: declarations for other targets turn no feature on (MAN-15).

## [0.5.6] - 2026-11-19

### Changed

- `duplicate-versions` judges cargo-deny's graph: deny.toml's `[graph] targets`, `skip` and `skip-tree` (MAN-14).

### Removed

- `duplicate-versions`'s `allow` parameter: accepted duplicates go in deny.toml's `[bans] skip` (MAN-14).

### Fixed

- `deny-*`: a deny.toml entry only excluded crates use no longer fails as not encountered (CFG-8).
- `default-features-off`: a member's `default-features = true` is reported at its line; excluded members' uses count nowhere (CFG-8).
- `crate-folder-layer`: excluded crates in nested folders no longer make a flat workspace count as layered (CFG-8).
- Workspace-level lints compute on checked crates: inheritance, badges, folder sizes, near-duplicates, audit, CLI, semver, firmware, rustfmt (CFG-8).
- The resolved graph leaves out optional dependencies that only a weak feature (`dep?/feat`) names (MAN-14).

## [0.5.5] - 2026-11-19

### Added

- `[[exclude]]` leaves crates or paths out of every lint, with a reason and a required expiry (CFG-8).
- Commit lints take `after`, a commit or tag: only later commits are checked (ENG-12).

## [0.5.4] - 2026-11-19

### Changed

- X0034 tested ranges widened to cargo-deny `>=0.20, <0.22` and cargo-machete `>=0.9, <0.11` (TOOL-6).
- cargo-udeps's nightly channel comes from `rust-toolchain-nightly.toml`, not the plain `nightly` alias (TOOL-7).

## [0.5.3] - 2026-11-18

### Added

- Progress on stderr at a terminal for `check`, `pages`, `dependents`, cleared at the end; `--progress auto|always|never` (CLI-8).

## [0.5.2] - 2026-11-18

### Added

- Book: a page per Clippy lint, group and setting of the tiers; search finds it first by name (DOCS-11).
- Book: a tool lint's page links the tool's own documentation of the check (DOCS-11).

## [0.5.1] - 2026-11-18

### Added

- `[docs.book]`: `page-links` resolves links of pages another repo's book takes from their place in that book (DOCS-10).

## [0.5.0] - 2026-11-18

### Added

- `cls-3` (F0111, deny in `embedded`): a `service` module holds no `unwrap`, `expect`, `panic!` or `assert!` (CODE-13).

### Changed

- **Breaking:** `panic-in-library` has no `classes` parameter: delete it from a config. The `embedded` tier no longer narrows the lint (CODE-13).

### Fixed

- Comment lints report the right line after a string continued with `\` at a line end (AI-1).

## [0.4.39] - 2026-11-17

### Added

- `spl book docs` writes coloured check output into marked blocks of hand-written pages (BOOK-6).

## [0.4.38] - 2026-11-17

### Changed

- `ci-workflow` also accepts steps that run each command of the `lint` or `test` recipe (MAN-10).

## [0.4.37] - 2026-11-17

### Added

- `ci-workflow`: the repo has a CI workflow that runs `just lint` and `just test`, or Clippy and tests (MAN-10).
- `manifest-homepage`: the manifest sets `repository`, and `homepage` is the book's `site_url`; `--fix` writes it (MAN-11).
- `readme-badges`: the README has badges for the book, CI and each published crate, linking to them (MAN-12).
- `book-deploy`: a book with a `site_url` is built strict and published by one workflow with `actions/deploy-pages` (DOCS-9).

## [0.4.36] - 2026-11-17

### Added

- The book is published at https://spl.vhrd.tech; CI runs `just lint` and `just test` (BOOK-5).

## [0.4.35] - 2026-11-17

### Added

- `spl book sample`: a project's coloured check report as an SVG picture for a README (BOOK-4).

## [0.4.34] - 2026-11-15

### Changed

- Book lints (nav-entries, orphan-pages, page-title, admonition-syntax, zensical-keys) also read `mkdocs.yml` (DOCS-2).

## [0.4.33] - 2026-11-15

### Added

- `[docs.site]`: `spl pages` and the reading lints read a built zola or Zensical site's HTML (DOCS-8).

## [0.4.32] - 2026-11-15

### Fixed

- `BLESS=1` rewrote every fixture's expect.toml and could corrupt `[params]` tables (TESTKIT-1).

## [0.4.31] - 2026-11-15

### Changed

- spl's commands register themselves per module, so `command-registry` passes on spl itself (CLI-7).

## [0.4.30] - 2026-11-15

### Added

- `ui-tooltip-repeats-label`: a tooltip that only repeats its control's label (UI-3).
- `ui-locale-strings`, opt-in: a literal string passed to a UI text call (UI-4).
- `ui-hover-text`, candidate: an icon-only or glyph button with no tooltip (UI-5).

## [0.4.29] - 2026-11-15

### Added

- `ui-unwrap-external-data` (U0014): `unwrap`/`expect` on a file, parse or connection in a UI crate (UI-2).
- `egui-panel-api` (U0015): egui panel and App API the version in use replaced (UI-6).
- `egui-checklist-menu` (U0016): a `menu_button` with several checkboxes closes on each click (UI-7).

## [0.4.28] - 2026-11-15

### Added

- `build-script-clock` (C0040): build.rs reads no clock and resolves git through the real git dir (CODE-5).

## [0.4.27] - 2026-11-15

### Added

- `fuzz-corpus-test` (M0031): every fuzz target has a corpus tracked in git and a test naming it (MAN-9).

## [0.4.26] - 2026-11-15

### Added

- `command-registry` (C0039): a CLI past `size` subcommands registers them per module with inventory or linkme, estimate (CODE-6).

## [0.4.25] - 2026-11-15

### Added

- `cli-no-abbreviations` (C0038): a CLI runs no subcommand from its unique prefix (CODE-12).

## [0.4.24] - 2026-11-15

### Added

- `spl book stamp`: a book's footer build stamp and reader-clock age script, for any project (BOOK-3).

## [0.4.23] - 2026-11-15

### Added

- `cli-secret-flags`: a flag whose long name looks like it takes a secret as its value, candidate confidence (CLI-6).

## [0.4.22] - 2026-11-15

### Added

- `url-tracking-params`: a link in docs or a comment carries no tracking query parameter (PROSE-5).

## [0.4.21] - 2026-11-15

### Added

- `tool-shadowed`: an out-of-range tool shadowing an in-range one on PATH is named, not told to reinstall (TOOL-5).

## [0.4.20] - 2026-11-15

### Added

- `large-blobs`: a git-tracked file over a size limit outside an allow list (AI-3).

## [0.4.19] - 2026-11-15

### Added

- `page-links`: a link between pages resolves to a relative `.md` path, never `.html` or absolute, book or not (DOCS-6).

## [0.4.18] - 2026-11-15

### Added

- `zensical-keys` (D0018): zensical.toml names only keys Zensical reads (DOCS-2).

## [0.4.17] - 2026-11-15

### Added

- `theme-feature-conflicts` (D0018): a Zensical book's theme features do not conflict, and `navigation.instant` has a `site_url` (DOCS-7).

## [0.4.16] - 2026-11-15

### Added

- `readme-index-clash` (D0018): a docs folder holding both `README.md` and `index.md` denies (DOCS-5).

## [0.4.15] - 2026-11-15

### Added

- `book-build-stamp`: a Zensical book's footer shows version, commit and build age (DOCS-4).

## [0.4.14] - 2026-11-15

### Added

- `abbreviation-first-use` (D0012), `term-before-definition` (D0013), `term-synonyms` (D0014): candidates on the words a page uses (DOCS-3).
- `passive-voice` (D0015) and `reading-ease` (D0016): a guide's passive share and Flesch score against a limit (DOCS-3).
- `spl pages` shows each page's passive share, unspelled abbreviations, early terms and synonyms (DOCS-3).

## [0.4.13] - 2026-11-15

### Added

- Pass fixtures for Bevy's dylib-feature pattern, so unused-deps and feature lints stay silent on it (TOOL-1).

## [0.4.12] - 2026-11-15

### Added

- Map key `licence` per layer or crate; `map-licence` checks it, `workspace-inheritance` accepts it (GRAPH-5).

## [0.4.11] - 2026-11-15

### Added

- Map key `workspace`: `map-complete` and the map lints also check nested workspaces the map names, like `tools/` (GRAPH-6).

## [0.4.10] - 2026-11-15

### Changed

- hakari and geiger are always linked into `spl`; the `hakari`/`geiger` cargo features are gone (TOOL-4).
- `rust-version` moves to 1.91: hakari and guppy need it.

## [0.4.9] - 2026-11-15

### Fixed

- `deny-licenses` without `deny.toml` reports one finding, not one per crate (TOOL-3).

## [0.4.8] - 2026-11-15

### Added

- `crate-folder-layer` (G0011): a crate's folder is its map layer, then its new `discipline` key; never deeper (GRAPH-4).
- `crate-folder-size` (S0006): a folder past its limit of crate folders is reported, flat or per layer (SIZE-3).

### Changed

- `crate-dir-name` documents and tests crates in layer and discipline folders (MAN-1).

## [0.4.7] - 2026-11-15

### Changed

- `core-crate-deps` lets `vocabulary` name workspace crates too, and exempts the workspace-hack package (GRAPH-1).

## [0.4.6] - 2026-11-15

### Changed

- ELF lints are skipped, not failed, in a workspace without a firmware binary they are enabled on (ENG-11).

## [0.4.5] - 2026-11-15

### Fixed

- `layer-edges` exempts edges to the workspace-hack package that `.config/hakari.toml` names (GRAPH-1).

## [0.4.4] - 2026-11-15

### Changed

- Usage records become opt-in, off by default: `SPL_USAGE_DIR=DIR` or `SPL_USAGE=on` enables them (CLI-5).

## [0.4.3] - 2026-11-15

### Added

- Usage records: every run counts its command and flags locally; `spl usage` shows them, `--unused` the never-used (CLI-2).

### Changed

- Building spl needs Rust 1.89 (`rust-version`), for the usage records' file lock (CLI-2).

## [0.4.2] - 2026-11-15

### Added

- `[map-file] foreign`: map keys another tool owns are left to it; unknown keys suggest the nearest spl key (CFG-6).
- `[[crate-tiers]]` and map key `tiers`: tiers such as embedded or egui on chosen crates only (CFG-7).
- Lint `contract-snapshot` (M0030): contract crates export VERSION and keep unchanged schema snapshots in git (MAN-4).

### Fixed

- `taplo-fmt` no longer reads "did not run" when taplo loses its log lines under load (TOOL-1).

## [0.4.1] - 2026-11-15

### Fixed

- `spl tools needed` exits 1 when a tool is outside its tested range, not only when one is missing (TOOL-2).

## [0.4.0] - 2026-11-15

### Added

- `spl tools needed`: the tools, toolchains and targets a project needs; table, `--spec`, `--components`, `--json`, `--missing`, `--all` (TOOL-2).
- `tool-version` (X0034, deny from small): a tool outside its tested version range runs, its results reported untested (TOOL-2).
- `spl check --allow-warn-not-run`: warn-level lints that cannot run are listed but do not fail the run (TOOL-2).

### Changed

- Tools are found on PATH only, their version read; a missing tool's reason names the `crate@version` to install (TOOL-2).
- **Breaking:** warn-level lints that cannot run now fail the run with exit 3, like deny-level ones (TOOL-2).

### Removed

- **Breaking:** `spl tools install` and the tool cache; install with `spl tools needed --spec | xargs cargo binstall -y` (TOOL-2).
- `spl tools list`: `spl tools needed --all` lists every tool (TOOL-2).

## [0.3.1] - 2026-11-14

### Added

- `exact-units-quantity` (C0033, warn from small): unit- and quantity-named plain numbers get their exact_units type (CODE-11).
- `exact-units-bounds` (C0035, warn from small): exact_units values without bounds whose range the crate states (CODE-11).
- `exact-units-plain-number` (C0034): indices, counts, sequence numbers and `Duration` as exact_units types; tier `units-strict` (CODE-11).
- `exact-units-in-bodies` (C0036): unit-named locals, literals, casts, float maths, comparisons, conversions; tier `units-paranoid` (CODE-11).

### Changed

- `unit-suffix` runs only where `exact-units-quantity` is turned off: the unit goes into the type (CODE-11).

## [0.3.0] - 2026-11-14

### Added

- `spl panics --elf`: each panic site of a release ELF with function, kind, place and class; JSON, `--ack` (TIER-6).
- `pan-1` (F0110, off): every panic site of the release ELF acknowledged with a reason in `panics.toml` (TIER-6).
- `compound-assert` (C0030): `assert!(a && b)` outside tests; warn in big and embedded (CODE-10).
- `assert-message` (C0031): `assert!` or `debug_assert!` without a message; warn in big and embedded (CODE-10).
- `float-partial-cmp-unwrap` (C0032): `partial_cmp(..).unwrap()` panics on NaN; warn from small (CODE-10).
- `cls-1` (F0106, warn) and `cls-2` (F0107, deny): task files have a class; `service` modules deny Clippy's panic lints (CODE-10).
- `flt-11` (F0108, warn): panic and HardFault handlers call `safe_state()` first (CODE-10).
- `flt-12` (F0109, warn): the crash record's `boots_since` is read before the first output is enabled (CODE-10).
- `panic-in-library` in the embedded tier: deny on `service` modules, `expect`, `unreachable!` and `assert!` included (CODE-10).
- Clippy sets: `debug_assert_with_mut_call` from small, `missing_panics_doc` warn from medium (CODE-10).
- `[embedded.classes]` table: task classes `control`, `service`, `protocol`, `boot` per module glob (CODE-10).

### Changed

- **Breaking:** `panic-in-library` counts bare `unwrap`, `panic!`, `todo!`, `unimplemented!`, message-less `unreachable!`; `expect` and `*_tests.rs` no longer (CODE-10).

## [0.2.8] - 2026-11-14

### Added

- Board lints `brd-1`..`brd-7` (F0099-F0105) check `board.toml` against chip data and PCB nets, in the embedded tier (TIER-5).
- `[board]` table: where descriptions and stm32-data chip JSON are (TIER-5).
- `sl_board_model`, the `board.toml` schema and loader, moved from embedded_bedrock; published (TIER-5).

## [0.2.7] - 2026-11-14

### Added

- Tiers `ui` and `egui`: 13 UI lints (U0001-U0013) and the "UI practices" catalogue page (UI-1).
- Crate map keys `ui` and `theme` mark UI crates and the theme crate (UI-1).

## [0.2.6] - 2026-11-14

### Added

- CLI lints C0020-C0029: spl builds each CLI and checks help, examples, completion, colour, version and exit codes (CODE-9).
- Crate map key `cli` and the `[cli]` table: which crates are CLIs and how they are probed (CODE-9).

### Fixed

- `spl --help` opens with spl's own description, not vc_ui ColorFlag's rustdoc (CLI-4).

## [0.2.5] - 2026-11-14

### Added

- Reading lints D0001-D0007: prose runs, reading time, heading length, sections, code walls, image text, code languages (DOCS-1).
- `[docs]` table: which Markdown files are pages, and which are reference pages (DOCS-1).
- `spl pages`: words, reading time, longest prose run, headings, figures, links per page; JSON to diff runs (DOCS-1).
- Zensical book lints D0008-D0011: navigation entries, orphan pages, page titles, admonition syntax (DOCS-2).

## [0.2.4] - 2026-11-14

### Added

- `spl check --landing` (`SPIRIT_LEVEL_LANDING`) and `Spirit-Level: allow(...)` commit trailers as waivers (ENG-10).
- fixme-before-land (A0011): FIXME is a candidate on the branch, a finding when the branch lands (AI-2).
- fixes-tag (P0017): a `Fixes:` trailer names a resolving hash of 12+ digits and the culprit's subject (PROSE-3).
- fix-without-test (P0018): a commit that fixes code adds a test, or says why not (PROSE-3).
- sized-ints-in-contracts (C0017): serde types of a crate the map marks `contract` use sized integers (CODE-8).
- unit-suffix (C0018): numeric fields and constants named for a time or size carry a unit (CODE-8).
- unbounded-read (C0019): `read_to_end` and `read_to_string` are bounded with `take()`; candidates (CODE-8).
- commit-tested-line (P0019): each branch commit carries a `Tested:` trailer (PROSE-4).
- commit-mixed-move (P0020): a commit that moves a Rust file edits only its paths (PROSE-4).
- orphan-source-file (C0016): every `.rs` file under `src/` is reached by a `mod` declaration (CODE-7).

### Changed

- The small tier's Clippy set adds `ignore_without_reason`: an `#[ignore]` says why (CODE-8).
- function-lines (S0003) takes `target-lines`: functions between target and limit are warnings, so the limit can tighten (SIZE-2).
- stop-gap-comments (A0010) no longer reports FIXME; fixme-before-land does (AI-2).

### Fixed

- Module trees resolve `#[path]` in a non-mod.rs file from that file's directory, as rustc does (CODE-7).

## [0.2.3] - 2026-11-14

### Added

- `spl dependents`: dependent repos and the crates in them to retest; `[dependents]` turns it on (DEP-1).

### Changed

- cognitive-complexity-threshold 25 -> 20; module-lines (S0004) 2000 -> 1000.

## [0.2.2] - 2026-11-14

### Added

- Choice parameters: a value outside the listed strings is a configuration error (MAN-2).
- profile-no-lto (M0026): dev, test and deploy profiles build without LTO, inherited settings included (MAN-3).
- patch-outside-workspace (M0027): no committed `[patch]` or `[replace]` takes a path outside the workspace (MAN-3).
- test-binaries (M0028): one integration-test binary per crate, `tests/it/main.rs` (MAN-3).
- macro-compile-fail (M0029): every proc-macro crate has a trybuild or ui_test crate (MAN-3).
- build-info-env (C0014): library code reads git SHA and build time at run time, not through `env!` (CODE-4).
- test-support-gated (C0015): fakes and testing modules compile only for tests or behind `test-support` (CODE-4).

### Changed

- git-dependency-pins (M0003) checks a per-project pin policy, separately for own repos (MAN-2).
- external-form (G0005) leaves rev and tag to git-dependency-pins (MAN-2).
- The medium tier's Clippy set sets `max-fn-params-bools = 1` (MAN-3).
- spirit_level_cli's integration tests run as one binary, `tests/it` (MAN-3).
- workspace-lints (M0024) accepts a copied lint table in crates the map marks unsafe (GRAPH-2).

### Fixed

- unsafe-allow-list (G0010) sees linkme elements and no_mangle, export_name, link_section (GRAPH-2).

## [0.2.1] - 2026-11-14

### Added

- Each tier declares its Clippy set; `tier-clippy-set` (M0025) checks `[lints.clippy]` and `clippy.toml` (TIER-4).

### Changed

- spirit_level runs the big tier's Clippy set itself (TIER-4).
- Multi-line help is indented in text output (TIER-4).
- function-complexity (S0002) limit 25 -> 15.
- Theme overrides folder renamed `docs-overrides/`.
- Tier TOMLs moved to `tiers/` at the repo root.

### Fixed

- Hakari fixtures resolve again (workspace-hack 0.1).
- Tool fixtures of two checkouts no longer share a temp copy.

## [0.2.0] - 2026-11-14

### Added

- `--color auto|always|never`; colour, error line, exit codes and completion from vhrd_cli (CLI-4).
- Stable lint codes (`S0001`) beside ids, in output, JSON, config, waivers and `explain` (ENG-9).
- `spl codes`: every code ever given; `--check` guards the registry `codes.toml` (ENG-9).
- Source excerpts per group with the range marked; `--excerpts N` (ENG-8).
- `--all` lists every place; `--group-by crate|file` (ENG-7).

### Changed

- **Breaking:** the binary is `spl`; `spirit-level` is gone (CLI-3).
- Book lint pages are named after codes (`lints/S0001.md`), with the id as anchor (ENG-9).
- Spans carry an end column; source and manifest lints report exact ranges (ENG-8).
- Text output groups findings by lint: deny first, by count, 5 places each, summary last (ENG-7).

### Fixed

- `allow-without-reason` finds `allow` and `expect` inside `cfg_attr` (CODE-3).

## [0.1.5] - 2026-11-13

### Added

- Logo, icons and social card from `assets/logo/logo.typ`; in the book and README (BOOK-2).

## [0.1.4] - 2026-11-13

### Added

- Tier `embedded`: bedrock_lint's 97 firmware checks, `--elf`, migration page (TIER-2).

### Fixed

- `stop-gap-comments` takes `markers` and `phrases` from crate-scoped exceptions (AI-1).

## [0.1.3] - 2026-11-13

### Added

- Tool adapters: clippy, deny, machete, shear, rustfmt, typos, taplo, semver-checks, audit, udeps, hakari, geiger (TOOL-1).
- Cargo checks: MSRV build, no_std and wasm builds of map crates, cargo doc warnings (TOOL-1).
- `spirit-level tools list|install`: pinned tool versions built into a cache keyed on rustc (TOOL-1).
- `spirit-level tools install --needed`: tools, toolchains and targets the enabled lints need (TOOL-1).
- Tool fixtures run offline against vendored crates; advisory-database cases run with `SPIRIT_LEVEL_NETWORK=1` (TOOL-1).
- Book page External tools: library or executable per tool, link cost, commands and lint mapping (TOOL-1).

## [0.1.2] - 2026-11-13

### Added

- `module-graph-scc`: share of a crate's code in its biggest module cycle, and the cheapest cut (CODE-2).
- `dead-pub`: pub items of workspace libraries no other crate names (CODE-2).
- `error-enum-growth`: big error enums that wrap no other error (CODE-2).
- `pub-surface`: public items per 1000 code lines of each library (CODE-2).

## [0.1.1] - 2026-11-13

### Added

- Licence files (MIT, Apache-2.0), `CONTRIBUTING.md` with dependency policy.
- Prose lints: CHANGELOG, commit and AGENTS.md limits, sentence and paragraph length (PROSE-1).
- Prose lints: filler, narration, emoji, restating comments; agent files link and match the lints (PROSE-2).
- Stop-gap and agent-hygiene lints: markers, commented-out code, near-duplicates, secrets, transcripts (AI-1).
- Tier `ai` beside the size tiers: `extends = ["medium", "ai"]` (TIER-3).

## [0.1.0] - 2026-11-13

### Added

- Lint format: `LintMeta`, tiers that extend, overrides with reason and expiry, scoped exceptions (CFG-1..4).
- Engine: needs, levels, waivers, exact fixes, text and JSON reports, exit codes (ENG-1..5).
- `spirit-level` CLI: check, explain, lints, tiers, config, init, book (CLI-1).
- Manifest lints: 24 lints on metadata, workspace conformity, dependencies, profiles, repo files (MAN-1).
- Size lints: crate, test, module and function lines; cyclomatic complexity (SIZE-1).
- Shared-state lints: interior-mutable statics, static mut, thread-locals, lock().unwrap(), guards across await or I/O (STATE-1).
- Graph lints against the crate map: layers, forbid, external form, _core, cycles, crate table, unsafe list (GRAPH-1).
- Source lints: todo macros, panics and prints in libraries, allow reasons, determinism, CLI subprocesses (CODE-1).
- Tiers `small`, `small-workspace`, `medium`, `big` (TIER-1).
- Book generated from lint metadata (BOOK-1).
