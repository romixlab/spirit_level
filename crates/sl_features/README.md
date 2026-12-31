# sl_features

A repo's feature tracker (layer model): one Markdown file per feature under `features/<area>/`, read and written here.

- `feature`: a feature file, its YAML front matter (id, title, status, summary, code, tests, media, related) and body.
- `agents`: the block that says what an agent can do with a feature today, or why it is nothing for one.
- `front`: the front matter of a Markdown file, split from its body.
- `areas`: `features/areas.toml`, the index's title, intro and the areas in order.
- `tracker`: the folder read whole, with what could not be read.
- `index`: the generated `FEATURES.md`.
- `legacy`: a single FEATURES.md read as items, and `convert`, which turns it into the folder (`spl features split`).
