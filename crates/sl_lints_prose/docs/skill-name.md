## Why

A skill is found by its folder and called by its name. When the two differ, a person who types one gets nothing, and a link made from the folder's name hides the skill. The [specification](https://agentskills.io/specification) wants them equal: at most 64 characters, `a-z`, `0-9` and single hyphens.

A `SKILL.md` at the project's root is not compared: its folder is the checkout, which anyone names as they like.

## How to fix

Rename the folder or the skill, and the links that lead to it. A name that says the job (`can-logs`) helps more than a general one (`tools`): some agents list names without descriptions.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
