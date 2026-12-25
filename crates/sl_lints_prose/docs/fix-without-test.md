## Why

A bug is fixed only when a test that fails without the fix is in the suite: the suite then remembers the mistake, and the fix stays fixed. Writing the failing test first also shows that the fix repairs the bug that was seen.

A commit counts as a fix when it has a `Fixes:` trailer ([fixes-tag](P0017.md)) or its subject opens with a fix word (`Fix`, `Fixes`, `Fixed`). It needs a test when it changes code (`**/*.rs` outside test paths). It has one when it changes a file under a test path (`tests/`, `benches/`, `fuzz/`) or adds a line with a test marker (`#[test]`, `#[tokio::test]`, `proptest!`). The judgement from the subject is an estimate, so the finding says which rule made the commit a fix.

A test that comes later counts too. A commit after the fix, on the same branch, adds the test and names the fix in a trailer: `Test-For: <12+ hex> ("subject")`. It may hold one such trailer for each fix it tests. A `Test-For:` trailer that names no commit here, a commit that is not earlier on the branch, or that sits on a commit without a test, is reported.

`spl commit-msg` applies the lint in git's commit-msg hook, to the staged files and the message, before the commit exists: see [Commits and landing](../commits.md#before-the-commit-exists).

## How to fix

| The fix | What to do |
|---|---|
| not pushed yet | Add the test to the same commit: write it first, see it fail, then fix. |
| of the build alone: a `cfg`, a feature, a manifest | No test file can hold it, the repo's own check is its test. Name that check in a trailer: `Spirit-Level: allow(fix-without-test) just check builds it without alloc`. |
| no test can reach: hardware, a race | Say so in the same trailer: `Spirit-Level: allow(fix-without-test) needs the board on the bench`. |
| already pushed, a test can be written | Add the test in a later commit with `Test-For: <hash of the fix>`. |
| already pushed, no test can be written | Waive that one commit in `spirit_level.toml`, with a reason: |

```toml
[[commit-waivers]]
lint = "fix-without-test"
commit = "b4596aaf7163"
reason = "a cfg fix of the build without alloc: just check is its test"
```
