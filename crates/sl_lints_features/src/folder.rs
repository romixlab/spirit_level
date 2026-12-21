//! The folder's own lints: files that do not read, long summaries, missing paths, a stale index.

use sl_analysis::Context;
use sl_core::{Diagnostic, Edit, Fix, Span};
use sl_features::{INDEX_FILE, Tracker, index};

pub(crate) fn run(cx: &Context<'_>, t: &Tracker) {
    if cx.enabled("feature-files") {
        for p in &t.problems {
            cx.emit(
                Diagnostic::new("feature-files", format!("file:{}", p.path), format!("{}: {}", p.path, p.message))
                    .span(Span::new(p.path.clone(), p.line))
                    .help("a feature is features/<area>/<ID>-<slug>.md with front matter `id`, `title`, `status` and `summary`; its area is in features/areas.toml"),
            );
        }
    }
    if cx.enabled("feature-summary-length") {
        summaries(cx, t);
    }
    if cx.enabled("feature-paths") {
        paths(cx, t);
    }
    if cx.enabled("feature-index") {
        stale_index(cx, t);
    }
}

fn summaries(cx: &Context<'_>, t: &Tracker) {
    let max = cx.params("feature-summary-length").count("max-words");
    for e in &t.features {
        let words = e.feature.summary.split_whitespace().count();
        if words > max {
            cx.emit(
                Diagnostic::new(
                    "feature-summary-length",
                    format!("feature:{}", e.feature.id),
                    format!("{}'s summary has {words} words, over {max}", e.feature.id),
                )
                .span(Span::new(e.path.clone(), front_line(&e.path, "summary", cx)))
                .help("keep one sentence that says what the feature does; the rest goes into the body"),
            );
        }
    }
}

fn paths(cx: &Context<'_>, t: &Tracker) {
    for e in &t.features {
        let f = &e.feature;
        let lists = [("code", &f.code), ("tests", &f.tests), ("media", &f.media)];
        for (key, list) in lists {
            for path in list.iter().filter(|p| !cx.project.exists(p)) {
                cx.emit(
                    Diagnostic::new(
                        "feature-paths",
                        format!("feature:{}:{path}", f.id),
                        format!("{} names {key} `{path}`, which does not exist", f.id),
                    )
                    .span(Span::new(e.path.clone(), front_line(&e.path, key, cx)))
                    .help("paths are relative to the repo's root; fix the path or drop it from the list"),
                );
            }
        }
    }
}

fn stale_index(cx: &Context<'_>, t: &Tracker) {
    let want = index::render(t);
    let have = cx.project.read(INDEX_FILE);
    if have.as_deref() == Some(want.as_str()) {
        return;
    }
    let mut d = Diagnostic::new(
        "feature-index",
        format!("file:{INDEX_FILE}"),
        format!("{INDEX_FILE} is not the index generated from features/"),
    )
    .span(Span::new(INDEX_FILE, 0))
    .help("edit the feature files, then --fix or `spl features index` writes the index");
    if let Some(have) = have {
        d = d.fix(Fix {
            description: format!("regenerate {INDEX_FILE}"),
            edits: vec![Edit {
                file: INDEX_FILE.to_owned(),
                start: 0,
                end: have.len(),
                replacement: want,
            }],
        });
    }
    cx.emit(d);
}

/// The line of a front matter key in a feature file, 0 when it is not found
fn front_line(path: &str, key: &str, cx: &Context<'_>) -> u32 {
    let prefix = format!("{key}:");
    cx.project
        .read(path)
        .and_then(|text| text.lines().position(|l| l.starts_with(&prefix)))
        .map_or(0, |i| i as u32 + 1)
}
