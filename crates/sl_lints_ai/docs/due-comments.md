## Why

Some code is right today and wrong after a known day: a reader of an old format kept for two weeks, a flag for one release of a client. A plain comment that says so is forgotten. A dated comment is not: from its day on, the check reports it.

```rust
// spirit-level: due(2027-01-06) remove the 16-bit bundle; every file is rewritten by then
mod bundle16;
```

```toml
# spirit-level: due(2027-03-31) drop the old feature name
old-name = ["new-name"]
```

- **Before the day** there is no finding. `spl check --only due-comments --show-due` lists every dated comment with the days left.
- **From the day on** the comment is a finding with its text and how many days late it is.
- **Written wrong**, it is a finding at once: another form, a day that is not in the calendar, no text.

Every shipped tier has the lint at `warn`, and a warning does not fail `spl check`. So a passing day never turns a build red by itself. A project that sets the lint to `deny` chooses that.

The date is written `YYYY-MM-DD`; today is the UTC date, or `--today`. The comment is read where a [waiver](../waivers.md) is: a plain `//` comment in Rust, a `#` comment in a `Cargo.toml`, `<!-- spirit-level: due(2027-01-06) ... -->` in Markdown. It starts the comment and fits on one line, on its own or after code. Doc comments, strings and code blocks only show examples.

[stop-gap-comments](A0010.md) accepts a valid dated comment whatever words it uses. It does not accept a `todo!()` beside one: that still panics today.

## How to fix

Do what the comment says, and remove it. If the work has to wait, set a new date and say why in the text.
