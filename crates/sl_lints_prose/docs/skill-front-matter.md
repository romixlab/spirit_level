## Why

An agent sees only the name and the description of a skill until it loads it. Both stand in the YAML front matter of `SKILL.md`. When that does not read, some agents leave the skill out without a word, and others guess.

```yaml
# fails: a colon and a space inside a value that has no quotes is not YAML
description: Read a multimeter with the CLI: scan, read, log. Use when a value is wanted.
# passes
description: "Read a multimeter with the CLI: scan, read, log. Use when a value is wanted."
```

The lints read every `SKILL.md` of the project, those in hidden folders such as `.claude/skills` too. They follow no links, so a skill linked into a second folder counts once. Another checkout inside the project, `node_modules`, `target` and cargo projects that are no members are left out.

## How to fix

Put `---`, `name`, `description` and `---` at the top of the file. Quote a value that holds a colon and a space, or write it as a block with `description: >`.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
