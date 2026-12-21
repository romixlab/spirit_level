## Why

`FEATURES.md` stays the one file to read first: one line per feature with its status, its summary and a link to its file. Generated from `features/`, it never drifts from the files, and the status emoji appear only there:

```markdown
## Platform (`PLAT`)

- ✅ [PLAT-57 Demo deep zoom](features/plat/PLAT-57-demo-deep-zoom.md): The loop zooms into one lit pixel down to single samples.
```

Areas follow `features/areas.toml`, features their number; dropped features close the index.

## How to fix

`spl check --fix` or `spl features index` writes the index. To change a line, edit the feature's file or `features/areas.toml`.
