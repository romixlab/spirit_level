## Why

A broken intra-doc link, an unclosed HTML tag or a bare URL in a doc comment renders wrong on docs.rs and in the IDE. `cargo doc` warns about them; this lint reports every warning, as `RUSTDOCFLAGS="-D warnings"` in CI would.

Every crate's rustdoc run extends the same few files of `target/doc` (`src-files.js`, `crates.js`). A run that was stopped can leave one of them cut short, and each later run then fails on sound code. The lint retries such a failure once in a folder of its own under `target/spirit-level`. When the retry passes, the finding quotes rustdoc's error and never fails the run.

## How to fix

Fix the doc comment the warning points at: link with the path rustdoc can resolve (`` [`crate::Foo`] ``), escape brackets that are not links.

For a finding that says a retry in a new folder passed, remove `target/doc`: the next `cargo doc` writes it anew.
