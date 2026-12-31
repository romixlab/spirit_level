## Why

An agent opens a reference only when `SKILL.md` names it. A file nothing names is never read. One in a folder below `references/` is often read in part, as agents look into a deep file with a preview. A link that leads nowhere costs a failed call and leaves the job without its rules.

The lint reports three faults:

- a file of `references/` whose path `SKILL.md` does not hold, in a link or as text;
- a file more than one level below `SKILL.md`;
- a relative link of `SKILL.md` to a file that does not exist.

## How to fix

Link each reference from `SKILL.md` with the reason to open it: `[CAN frames](references/can.md): the fields, when you filter`. Move deeper files up, and delete what no job needs.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
