# sl_lints_features

spirit_level's lints for a repo's feature tracker: one Markdown file per feature under `features/`, read by
`sl_features`. They check that every file reads and sits where its id says, that summaries stay short, that the
paths a feature names exist, that `FEATURES.md` is the index generated from the folder, and that the ids related
features, CHANGELOG entries and `TODO(ID)` comments name exist. Three more, in no tier, check the `agents` block that
says what an agent can do with a feature.

One analysis, `FEATURES`. Each lint's page is in `docs/<id>.md`; fixtures in `tests/fixtures/<id>/`.
