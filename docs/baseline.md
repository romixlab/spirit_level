# The baseline

A baseline is a committed file of known findings. It lets a project turn a lint on at its full level today and fix the findings that were already there over time. The check reports each known finding as a warning, so it stays visible. A new finding keeps its lint's level, so a denied lint fails the run as soon as new code breaks it.

The file is `spirit_level.baseline.toml`, at the project root, next to `spirit_level.toml`. Commit it with the code.

## When to use it

Use the baseline when a lint finds many places at once, and fixing them all takes weeks. A typical case is raising a lint from `warn` to `deny` across a whole repository.

An [exception](configuration.md) in `spirit_level.toml` does a different job. It covers whole crates or paths, so it also lets new findings in those crates through. A [waiver](waivers.md) allows one finding where it is, because the code is right as it is. The baseline records findings that are wrong and that nobody has fixed yet.

## The file

```toml
reason = "untyped time from before the time core went to deny"

findings = [
  { lint = "exact-units-quantity", crate = "a", item = "a:crates/a/src/lib.rs:Config::delay_ms", expires = "2027-06-30" },
  { lint = "exact-units-quantity", crate = "a", item = "a:crates/a/src/lib.rs:Config::timeout_ms", expires = "2027-06-30" },
  { lint = "exact-units-quantity", crate = "a", item = "a:crates/a/src/lib.rs:poll::interval_ms", expires = "2027-03-31", reason = "the poll API keeps milliseconds until 0.2" },
]
```

- `reason` says why the project records the findings instead of fixing them. It is required.
- Each line of `findings` is one entry: one known finding. The lines are sorted, so two branches that fix different findings rarely touch the same line.
- `lint` is the lint's id. The check also reads a code such as `C0033`, and `spl baseline` writes the id.
- `crate` is the workspace crate the finding is about, when it names one.
- `item` is the finding's item: the path of what it is about, as the JSON report gives it. The check matches entries by lint, crate, and item, never by line, so code that moves within its file stays known. A few lints still put a line number in the item (`print-in-library`, `panic-in-library`, `emoji`); a line added above such a finding makes it new, and `prune` drops its old entry.
- `expires` is a date (`2027-06-30`) or a release of the project (`v0.14.0`). From that day, or once the project's version reaches that release, the entry knows nothing.
- `reason`, on an entry, says why someone added that entry after the file was written. `spl baseline write --add` sets it.

An entry matches one finding. When two findings share a lint, a crate, and an item, the file has two equal lines.

## Making it

`spl baseline write` runs the check and records every finding that no waiver or exception allows:

```sh
spl baseline write --reason "untyped time from before the time core went to deny" --expires 2027-06-30
```

- `--only LINT` records the findings of one lint or category; repeat it for more. Use it to record only what the next change makes fail.
- The command skips findings that a waiver or an exception allows. It also skips candidates, since a candidate never fails the run.
- When stdout is not a terminal, it ends with [how to treat findings](output.md#when-the-output-is-not-a-terminal).
- It records warnings too. A lint that warns today and fails tomorrow then fails only on its new findings.

## How a check reads it

With a baseline, `spl check` matches each finding against the entries:

```mermaid
flowchart LR
    F[finding] --> M{an entry with its lint, crate and item?}
    M -- no --> N[its lint's level]
    M -- yes --> E{has the entry expired?}
    E -- no --> K[known: warn at most]
    E -- yes --> X[its lint's level, and baseline-invalid names the entry]
```

The JSON report gives a known finding the entry's reason in `known`. The text report shows known findings as their own groups, after the warnings, and counts them in the summary line:

```text
known C0033 exact-units-quantity ×2
  crates/a/src/lib.rs:6:21  field `timeout_ms` holds a quantity in a plain u32 (the unit `ms`)
  crates/a/src/lib.rs:8:19  field `delay_ms` holds a quantity in a plain u32 (the unit `ms`)
```

Two lints check the file itself:

- [baseline-unused](lints/C0042.md) reports an entry that no finding matches. Its finding is fixed, and the entry would let a new finding with the same item through unseen. An entry counts as unused only when its lint ran, so `--only` or a lint that could not run never makes an entry look unused.
- [baseline-invalid](lints/C0041.md) reports a line the check cannot read, an entry that names no lint, and an entry that has expired.

## The file only shrinks

The baseline is a list of debts, and it only gets shorter:

1. Fix a finding. Its entry is now unused, and [baseline-unused](lints/C0042.md) reports it.
2. Run `spl baseline prune`. It drops every entry that no finding matches. An entry stays while its finding is there, expired or not, and while its lint is not enabled or cannot run.
3. Commit the shorter file with the fix.

A second `spl baseline write` refuses to overwrite the file. To record a new finding anyway, add it on purpose, with its own reason:

```sh
spl baseline write --add --reason "the poll API keeps milliseconds until 0.2" --expires 2027-03-31
```

`--add` records only the findings that no entry matches, and gives each new entry the reason. It does not add a finding whose entry has expired: renew that entry by hand, with a new `expires`, or fix the finding.

## Expiry

Every entry has an expiry, as an exception does. When it passes, the check reports the finding at its lint's level again, and [baseline-invalid](lints/C0041.md) says which entry ran out. Pick the date by which you can fix the findings, or the release that should not ship with them.
