# Commits and landing

Most lints read the files of the working tree. The lints of the `commits` category read the branch's commits instead, and a few lints judge a run that lands a branch more strictly than one in the middle of the work.

## Which commits

A commit lint checks the commits in `base..HEAD`, merges left out: the work of the branch, as `just test --changed` sees it. `base` is a parameter of each commit lint, `main` by default; a project whose work merges into another branch sets it:

```toml
[lints.fixes-tag]
base = "origin/main"
```

Where `base` is a local branch, the commits its upstream (else `origin/<base>`) already has are left out too: a checkout whose local `main` is behind the remote does not get the pushed history as its branch's work.

History that cannot be rewritten stays out with `after`, a commit or tag: only the commits after it are checked. A repo that adopts a commit lint, or tightens its limit, on a branch whose earlier commits are already pushed names the last of them:

```toml
[lints.commit-subject-length]
after = "v0.5.0"
```

On the base branch itself the range is empty and the commit lints find nothing. When `base` or `after` is not a commit in the repository, the lint reports one candidate finding that names it and fails nothing.

A finding about a commit is placed at `commit:<12 hex>`, with the line of its message: the subject is line 1.

## Where they run

`spl check` runs the commit lints with every other enabled lint, so the same run checks a branch while it is in work and at its landing. The landing gate runs `spl check` on the branch before it merges it, with the base it merges into.

## Before the commit exists

Nobody rewrites a pushed commit, so a finding that shows only after the push comes too late. `spl commit-msg` in git's commit-msg hook judges a commit before it exists:

```sh
#!/bin/sh
exec spl commit-msg "$1"
```

- **The message:** [commit-subject-length](lints/P0007.md), [commit-body-lines](lints/P0005.md) and [commit-tested-line](lints/P0019.md).
- **The staged files with it:** [fix-without-test](lints/P0018.md) and [commit-mixed-move](lints/P0020.md).
- **The waivers in the message,** by [waiver-invalid](lints/C0012.md) and [waiver-unused](lints/C0013.md).

Each lint has the level and settings of `spirit_level.toml`: a denied finding refuses the commit, a warning lets it through. The other commit lints need the history and stay in `spl check`.

| The commit | What is judged |
|---|---|
| `git commit`, `-a`, or with paths | the files that go into it, whatever else is staged or changed |
| `git commit --amend`, a reword or an edit in a rebase | the whole amended commit, against its own parent |
| a merge | its message alone: `spl check` leaves merges out |
| a revert | as any commit: `Revert "..."` is no fix word, a `Fixes:` trailer makes it a fix |
| a cherry-pick, revert or rebase that stops, ended with `git commit` | as any commit |
| a cherry-pick, revert or rebase step that git makes itself | nothing: git runs no commit-msg hook for it, `spl check` judges it |

## Waiving a commit

A commit cannot hold a comment, so its waiver is a trailer in its message, written like a [source waiver](waivers.md):

```text
Fix the frame length check

Spirit-Level: allow(fix-without-test) the reproducer needs the board on the bench
```

The trailer covers the whole commit. [waiver-invalid](lints/C0012.md) and [waiver-unused](lints/C0013.md) check it as they check a comment. A commit already on the base branch is never checked again, so its waiver is needed, and judged, only while the commit is on the branch. The trailers are the last paragraph of the message, and every line of that paragraph is a trailer.

## A commit already pushed

A pushed commit takes no trailer any more. Two ways out leave every other commit checked.

**A later commit carries the test.** For [fix-without-test](lints/P0018.md), a later commit on the same branch that adds a test names the fix, once for each fix it tests:

```text
test(reader): cover the empty frame

Test-For: 4be1c09d7f21 ("fix(reader): accept an empty frame")
```

The trailer names a hash, so a rebase of the fix makes it stale. A fix still on this machine takes its test with `git commit --amend` instead.

**A waiver in `spirit_level.toml`** lets one commit through one lint of the `commits` category:

```toml
[[commit-waivers]]
lint = "fix-without-test"
commit = "b4596aaf7163"              # the full hash, or at least its first 12 digits
reason = "a cfg fix of the build without alloc: just check is its test"
```

An entry needs all three keys. Every other lint still judges the commit, and the lint still judges every other commit. An unknown lint, or one of another category, is an error. Once the commit is on the base branch, or when the hash names no commit, [waiver-unused](lints/C0013.md) warns that the entry can go.

Use `after` only when a repo adopts a lint: it leaves out every commit up to the one it names.

## A landing run

`spl check --landing`, or `SPIRIT_LEVEL_LANDING=1` in the environment, marks a run as the landing of a branch. spirit_level does not know the tool that lands: the gate passes the flag.

Lints that allow something while a branch is in work report it as a candidate in an ordinary run, and as a finding at its level in a landing run. [fixme-before-land](lints/A0011.md) is one: a `FIXME` is a note to oneself on the branch, and must be gone before the branch lands.
