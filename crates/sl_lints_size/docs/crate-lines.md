## Why

rustc's front end runs one crate on one thread, so a big crate is one long serial step of every build, and every change in it rebuilds all of it. Past about 20,000 lines a crate also stops having one subject: tpm_cli's root crate reached 316,000 lines with 85% of them in one tangle. Split before it grows on.

Code lines are lines that are not blank and not only a comment, in `src/` (tests apart, see [test-lines](S0005.md)). Crates the [crate map](../map.md) marks `generated` are not counted.

## Near the limit

A crate past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself. The warning names the code lines left, so the split is planned before a change crosses the limit:

```text
warn[crate-lines] sw_commands has 7991 of 8000 code lines in src/, 9 left
```

The warning never fails the run, whatever the lint's level, and a [baseline](../baseline.md) never records it. Past the limit the finding has the lint's level. `warn-share = 1` turns the warning off.

## Split or exception

A split helps when it follows a real seam: a line between parts that have subjects of their own and few references across. Look for the seam in this order:

1. Where [module-graph-scc](C0011.md) reports a module cycle in the crate, the references it lists are spl's cheapest cut. Once they are cut, the cycle falls apart into modules that can become crates.
2. Otherwise, the usual seams: types into a `_core` crate, a heavy dependency into a crate of its own, and parts that change at their own pace apart.

Some crates are one cohesive thing, where any split would scatter what belongs together across crates that change as one. Such a crate gets an exception instead. Ask its owner for it, with a limit of its own, a reason, and an expiry. Never split a crate only to pass the lint: a split along no seam costs more than the size it removes.

```toml
[[exceptions]]
lint = "crate-lines"
crates = ["foo_editor"]
max-lines = 45000
level = "deny"
reason = "one document model; the split into foo_editor_core and foo_editor_ui is FEATURES SPLIT-3"
expires = "2027-03-31"
```

The expiry brings the decision back, so every exception stays visible and temporary. `spl config` lists every exception with its reason and expiry.

## How to fix

Split along the seam the section above finds, and move each part into a crate of its own.
