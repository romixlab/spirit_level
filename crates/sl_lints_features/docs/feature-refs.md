## Why

Feature ids tie a repo's records together: a feature's `related` and `superseded_by`, the id at the end of a CHANGELOG entry, a `TODO(ID)` comment. An id that names no feature, a typo or a feature never added, breaks that link silently.

```markdown
- Add the demo's deep zoom (PLAT-57).
```

```rust
// TODO(DEV-3): read the serial number
```

Only ids of the repo's own areas are checked, so a text may name another project's feature. A CHANGELOG entry counts only the ids in the parentheses at its end. A repo with a single `FEATURES.md` instead of `features/` gets the same checks against the ids that file defines.

## How to fix

Name an existing feature, or add the feature under a new id first.
