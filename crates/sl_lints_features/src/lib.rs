//! Lints for a repo's feature tracker: the `features/` folder of one Markdown file per feature, its summaries,
//! the paths it names, the `FEATURES.md` generated from it, and the ids that related features, CHANGELOG entries
//! and to-do comments name (`TODO(DEV-3)`). The lints of the `agents` block are in no tier. A repo that still keeps one `FEATURES.md` gets only the id checks.

mod agents;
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
lint!(FEATURE_AGENTS, "R0006", "feature-agents", "features", "a feature that works has an agents block, and one that does not work has none",
    params: [], needs: [], fix: None);
lint!(FEATURE_AGENTS_TEXT, "R0007", "feature-agents-text", "features", "an ability is one short sentence that starts with a verb",
    params: [("max-words", Int, "20", "the most words `can` may have"),
             ("not-verbs", StrList, "[\"a\", \"an\", \"the\", \"it\", \"its\", \"this\", \"that\", \"these\", \"those\", \"there\", \"you\", \"your\", \"we\", \"agents\", \"users\", \"can\", \"is\", \"are\", \"has\", \"for\", \"with\", \"when\", \"in\", \"on\", \"by\", \"all\", \"each\", \"every\", \"any\", \"some\", \"now\", \"also\"]", "first words that show the sentence does not start with a verb, case-insensitive")],
    needs: [], fix: None);
lint!(FEATURE_AGENTS_REACH, "R0008", "feature-agents-reach", "features", "an ability names its area and commands in a form an agent can look up",
    params: [("areas", StrList, "[]", "the areas an ability may be listed under; empty: any lower-case word")],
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
    &FEATURE_AGENTS,
    &FEATURE_AGENTS_TEXT,
    &FEATURE_AGENTS_REACH,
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
            agents::run(cx, &t);
            refs::run(cx, &refs::Known::folder(&t));
        } else if let Some(text) = cx.project.read(sl_features::INDEX_FILE) {
            refs::run(cx, &refs::Known::legacy(&text));
        }
    }
}
