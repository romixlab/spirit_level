## Why

Test code builds too: a crate with a huge `tests/` folder relinks its library into every test binary and slows the edit-test loop as much as a big `src/`. Counted apart from `src/` so a well-tested crate is not pushed to split its library. Every line of a crate of a test layer (`test = true` in the [crate map](../map.md#test-layers)) counts here, not in [crate-lines](S0001.md).

A crate with no code but its tests is not measured: it has no library of its own to relink, and it is where the fix below puts them. What it costs is its number of binaries, each of which links the crates under test, so [test-binaries](M0028.md) judges it.

## How to fix

Move integration tests into a test-only crate (a `tests` layer), or split the crate under test.
