## Why

The whole text of a skill enters the agent's context once it loads and stays there. A long one costs that room in each session, also for the jobs that need two lines of it. The advice of the format is at most 500 lines; short texts were measured to help more than complete ones.

## How to fix

Keep in `SKILL.md` the rules and the table of what to do when. Move what only some jobs need into files of `references/`, and say beside each link when to read it. What a tool prints with `--help` needs no copy.

The lint is in no tier. The set `skills` turns on all six lints of skill folders: `extends = ["big", "skills"]`.
