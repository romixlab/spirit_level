## Why

An agent that works in an app asks what the app can do. The answer is a list made from the feature files, one line for each ability. A feature's status alone cannot carry that list: a feature in progress often works in large parts, and a finished one may be nothing an agent could use. So a feature file says it in a block of its own, at the end of its front matter:

```yaml
status: wip
summary: A DBC file of the project turns the frames of a bus into messages and signals.
agents:
  area: can
  can: Turn frames into messages and signals by a DBC file, chosen signals as lanes.
  reach: [session.can.dbc, session.can.attach_dbc]
  lacks: It reads no ARXML file.
  words: [J1939, signal, dbc]
```

| Key | |
|---|---|
| `area` | the area of the guide the line is listed under |
| `can` | one sentence that is true today, for who uses the app |
| `reach` | how it is reached: see [feature-agents-reach](R0008.md) |
| `lacks` | optional: one sentence on a part an agent would otherwise take for granted |
| `words` | optional: other words a person may use for it |

A feature no agent could use, or that another feature tells, gives the reason in place of all of these:

```yaml
agents:
  inside: how long names are cut
```

| Status | Block |
|---|---|
| `done`, `testing`, `wip`, `bug` | needed, either form |
| `planned`, `idea`, `dropped` | refused: an agent would be told of something that is not there |
| `blocked`, `stub`, `check` | free: the status does not say whether a part works |

The lint cannot tell whether a sentence is true. A block that does not read, by an unknown or a missing key, is reported by [feature-files](R0001.md), whether this lint is on or not.

## How to fix

Read the feature's text and try the command, then write what works today. Do not copy the summary: it may tell what is only planned.

The lint is in no tier, since every feature file needs a block once it is on. The set `agent-abilities` turns it on with its two neighbours. To fill the blocks area by area, leave the other areas out until theirs are written:

```toml
extends = ["big", "agent-abilities"]

[[exceptions]]
lint = "feature-agents"
paths = ["features/plat/**", "features/dev/**"]
level = "allow"
reason = "the blocks of these areas are not written yet"
expires = "2027-06-30"
```
