## Why

Test code builds too: a crate with a huge `tests/` folder relinks its library into every test binary and slows the edit-test loop as much as a big `src/`. Counted apart from `src/` so a well-tested crate is not pushed to split its library. Every line of a crate of a test layer (`test = true` in the [crate map](../map.md#test-layers)) counts here, not in [crate-lines](S0001.md).

A crate with no code but its tests is not measured: it has no library of its own to relink, and it is where the fix below puts them. What it costs is its number of binaries, each of which links the crates under test, so [test-binaries](M0028.md) judges it.

## Near the limit

A crate whose test code is past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself, naming what is left: `fx has 18200 of 20000 code lines in tests, benches and examples, 1800 left`. The warning never fails the run, and a [baseline](../baseline.md) never records it. `warn-share = 1` turns it off; [crate-lines](S0001.md#near-the-limit) explains it in full.

## Split or exception

A split helps when it follows a real seam. For test code there are two:

- The integration tests move into a test-only crate (a `tests` layer of the crate map), which [test-binaries](M0028.md) then judges.
- The crate under test splits along its own seam, as [crate-lines](S0001.md#split-or-exception) describes, and its tests follow the parts.

A suite that is one cohesive thing, such as one conformance suite over one interface, would only scatter if split. Ask the crate's owner for an exception instead, with a limit of its own, a reason, and an expiry. Never split tests only to pass the lint.

```toml
[[exceptions]]
lint = "test-lines"
crates = ["foo_codec"]
max-lines = 30000
reason = "one conformance suite over the codec's single interface"
expires = "2027-06-30"
```

## How to fix

Move integration tests into a test-only crate (a `tests` layer), or split the crate under test.
