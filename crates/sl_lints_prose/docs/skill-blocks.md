## Why

A generator may write parts of a skill from the code, between two marker lines:

```markdown
<!-- text:from commands net part -->
- `net`: where a net goes.
<!-- text:end -->
```

A block without an end has no border: the next run writes over the text a person put below it, or stops. The lint pairs the markers of any generator: `NAME:from ...` with `NAME:end` or `NAME:from-end`, each alone in a comment on its line. It reports a block without an end, a block that starts inside another, and an end without a start. Markers in a fenced code block are examples and do not count.

The Markdown files of `references/` are checked with `SKILL.md`.

## How to fix

Put the missing marker back, then run the generator.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
