## Why

A repo's features live in `features/`, one Markdown file per feature, so each can carry a longer text, screenshots and clips without the whole tracker turning into one pile of text. Tools read the folder whole: the index, id checks, a website. A file they cannot read, or one in the wrong place, drops a feature from all of them.

```text
features/
  areas.toml                         # the index's title and intro, the areas in order
  plat/PLAT-57-demo-deep-zoom.md     # one feature
  media/                             # screenshots and clips
```

A feature file starts with YAML front matter; the body after it is the longer text:

```markdown
---
id: PLAT-57
title: Demo deep zoom
status: done
summary: The loop zooms into one lit pixel down to single samples.
code:
  - crates/domain/sw_demo/src/zoom.rs
related: [PLAT-56]
---

The column it dives into is marked as scene 1 ends.
```

`status` is one of `done`, `testing`, `wip`, `bug`, `planned`, `idea`, `blocked`, `stub`, `check`, `dropped`. Optional keys: `later`, `code`, `tests`, `media`, `related`, `superseded_by`, and `agents`, the block that [feature-agents](R0006.md) explains. The rule reports a file that does not parse, an unknown key or status, an `agents` block that does not read, a file name that does not start with its id, a file in another area's folder, a folder `features/areas.toml` does not list, and an id two files take.

## How to fix

Fix the file as the message says. A new feature takes the next free number of its area. The slug after the id is free: a title change may rename the file. `spl features split` turns a single FEATURES.md into the folder.
