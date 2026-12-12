## Why

An entry of the baseline that no finding matches is left over from a fix. It still reads as if the code had the finding, and it would let a new finding with the same lint, crate and item through at `warn`, unseen.

An entry counts as unused only when its lint ran in this check, so `--only` or a lint that could not run never makes an entry look unused.

## How to fix

Run `spl baseline prune`: it drops every entry no finding matches.
