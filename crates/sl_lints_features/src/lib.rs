//! Lints for a repo's feature tracker: the `features/` folder of one Markdown file per feature, its summaries,
//! the paths it names, the `FEATURES.md` generated from it, and the ids that related features, CHANGELOG entries
//! and to-do comments name (`TODO(DEV-3)`). A repo that still keeps one `FEATURES.md` gets only the id checks.

mod folder;
mod refs;

use sl_analysis::{Analysis, Context, lint};
use sl_core::LintMeta;

lint!(FEATURE_FILES, "R0001", "feature-files", "features", "every file under features/ reads and sits where its id says",
    params: [], needs: [], fix: None);
lint!(FEATURE_SUMMARY_LENGTH, "R0002", "feature-summary-length", "features", "a feature's summary is one short sentence",
    params: [("max-words", Int, "25", "the most words a summary may have")],
    needs: [], fix: None);
lint!(FEATURE_INDEX, "R0003", "feature-index", "features", "FEATURES.md is the index generated from features/",
    params: [], needs: [], fix: Exact);
lint!(FEATURE_PATHS, "R0004", "feature-paths", "features", "the code, tests and media a feature names exist",
    params: [], needs: [], fix: None);
lint!(FEATURE_REFS, "R0005", "feature-refs", "features", "the feature ids that features, CHANGELOG entries and TODO(ID) comments name exist",
    params: [("changelog", Str, "\"CHANGELOG.md\"", "the changelog whose entries' trailing ids are checked; empty: none")],
    needs: [], fix: None);

/// The feature tracker analysis
pub struct Features;

/// The registered instance
pub static FEATURES: Features = Features;

static LINTS: &[&LintMeta] = &[
    &FEATURE_FILES,
    &FEATURE_SUMMARY_LENGTH,
    &FEATURE_INDEX,
    &FEATURE_PATHS,
    &FEATURE_REFS,
];

impl Analysis for Features {
    fn name(&self) -> &'static str {
        "features"
    }

    fn lints(&self) -> &'static [&'static LintMeta] {
        LINTS
    }

    fn run(&self, cx: &Context<'_>) {
        let root = &cx.project.root;
        if sl_features::Tracker::present(root) {
            let t = sl_features::Tracker::load(root);
            folder::run(cx, &t);
            refs::run(cx, &refs::Known::folder(&t));
        } else if let Some(text) = cx.project.read(sl_features::INDEX_FILE) {
            refs::run(cx, &refs::Known::legacy(&text));
        }
    }
}
