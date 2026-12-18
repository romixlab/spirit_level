## Why

A source file of thousands of lines holds several subjects; reviews, merges and readers suffer first. tpm_cli's `main.rs` of 8,700 lines changed in 67% of all landings because it held every command's clap types.

## Near the limit

A source file past `warn-share` of its limit (0.9 by default) gets a warning before the limit itself, naming what is left: `src/parse.rs has 912 of 1000 code lines, 88 left`. The warning never fails the run, and a [baseline](../baseline.md) never records it. `warn-share = 1` turns it off; [crate-lines](S0001.md#near-the-limit) explains it in full.

## Split or exception

A split helps when it follows a real seam: parts of the file that are about different things, such as a type and its impls, a command, or a parser. Each part then moves into a file of its own.

A file that is one cohesive thing, such as one lookup table or one generated mapping, would only scatter if split. Ask its owner for an exception instead, with a reason and an expiry. The exception names the file and lowers the level, so the file stays reported as a warning until the expiry brings the decision back:

```toml
[[exceptions]]
lint = "module-lines"
paths = ["crates/foo/src/opcodes.rs"]
level = "warn"
reason = "one table of the instruction set, in the manual's order"
expires = "2027-06-30"
```

Never split a file only to pass the lint.

## How to fix

Split the module by subject: a type and its impls, a command, a parser each in a file of its own.
