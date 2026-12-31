## Why

The description decides whether an agent opens the skill. It is read in every session, beside those of all other skills. One that tells only what the skill is leaves the agent to guess when it applies. One over 1,024 characters is refused or cut.

```yaml
# fails: does not say when
description: "Everything about CAN logs."
# passes
description: "Reads and filters CAN logs. Use when asked to open a candump or Vector ASC file."
```

## How to fix

Say in one sentence what the skill does, then `Use when` and the requests that need it, in the words people use. `phrases` takes other wordings, for a project in another language too.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
