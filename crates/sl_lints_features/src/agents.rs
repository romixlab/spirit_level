//! The lints of the `agents` block: which features have one, its sentences, its area and commands.
//!
//! A block that does not read at all is a feature file that does not read: `feature-files` reports it.

use sl_analysis::Context;
use sl_core::{Diagnostic, Span};
use sl_docs::text::{sentences, words};
use sl_features::tracker::Entry;
use sl_features::{Ability, Agents, Placing, Reach, Tracker, front};

pub(crate) fn run(cx: &Context<'_>, t: &Tracker) {
    if cx.enabled("feature-agents") {
        for e in &t.features {
            placed(cx, e);
        }
    }
    let abilities = || {
        t.features.iter().filter_map(|e| match &e.feature.agents {
            Some(Agents::Can(a)) => Some((e, a)),
            _ => None,
        })
    };
    if cx.enabled("feature-agents-text") {
        for (e, a) in abilities() {
            text(cx, e, a);
        }
    }
    if cx.enabled("feature-agents-reach") {
        for (e, a) in abilities() {
            reach(cx, e, a);
        }
    }
}

fn placed(cx: &Context<'_>, e: &Entry) {
    let f = &e.feature;
    let (key, message, help) = match (f.status.agents(), &f.agents) {
        (Placing::Needed, None) => (
            "status",
            format!("{} is `{}` and has no `agents` block", f.id, f.status),
            "say what an agent can do with it today (`area`, `can`, `reach`), or `inside: REASON` when that is nothing or another feature tells it",
        ),
        (Placing::Refused, Some(_)) => (
            "agents",
            format!("{} is `{}` and has an `agents` block", f.id, f.status),
            "drop the block: it tells what works today; write it when a part works and the status says so",
        ),
        _ => return,
    };
    cx.emit(
        Diagnostic::new("feature-agents", format!("feature:{}", f.id), message)
            .span(Span::new(
                e.path.clone(),
                line(cx, e, |t| front::line_of(t, key)),
            ))
            .help(help),
    );
}

fn text(cx: &Context<'_>, e: &Entry, a: &Ability) {
    let id = "feature-agents-text";
    let p = cx.params(id);
    let fault = |key: &str, what: &str, message: String, help: &str| {
        let d = Diagnostic::new(
            id,
            format!("feature:{}:{key}:{what}", e.feature.id),
            message,
        );
        d.span(key_span(cx, e, key)).help(help)
    };
    let (max, n) = (p.count("max-words"), a.can.split_whitespace().count());
    if n > max {
        cx.emit(
            fault(
                "can",
                "words",
                format!("{}'s `can` has {n} words, over {max}", e.feature.id),
                "keep what an agent needs to choose it; the topic or the command's own text has the rest",
            )
            .metric("words", n as f64, Some(max as f64)),
        );
    }
    let first = words(&a.can).first().map_or("", |w| *w);
    if p.list("not-verbs")
        .iter()
        .any(|v| v.eq_ignore_ascii_case(first))
    {
        cx.emit(fault(
            "can",
            "verb",
            format!(
                "{}'s `can` starts with \"{first}\", not with a verb",
                e.feature.id
            ),
            "start with what one does: \"Turn frames into signals by a DBC file.\"",
        ));
    }
    let lacks = a.lacks.as_deref().map(|l| ("lacks", l));
    for (key, s) in std::iter::once(("can", a.can.as_str())).chain(lacks) {
        let n = sentences(s).len();
        if n != 1 {
            cx.emit(fault(
                key,
                "sentences",
                format!("{}'s `{key}` has {n} sentences, not one", e.feature.id),
                "keep one sentence: the list of abilities shows each on one line",
            ));
        }
    }
}

fn reach(cx: &Context<'_>, e: &Entry, a: &Ability) {
    let id = "feature-agents-reach";
    let areas = cx.params(id).list("areas");
    let word = a.area.starts_with(|c: char| c.is_ascii_lowercase())
        && a.area
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let known = areas.is_empty() || areas.contains(&a.area);
    if !word || !known {
        let want = if areas.is_empty() {
            "one lower-case word, such as `can`".to_owned()
        } else {
            format!("one of {}", areas.join(", "))
        };
        cx.emit(
            Diagnostic::new(
                id,
                format!("feature:{}:area", e.feature.id),
                format!("{}'s area `{}` is not {want}", e.feature.id, a.area),
            )
            .span(key_span(cx, e, "area"))
            .help("name the area of the guide it is listed under; a new area goes into this lint's `areas`"),
        );
    }
    for r in a.reach.iter().filter(|r| Reach::parse(r).is_none()) {
        cx.emit(
            Diagnostic::new(
                id,
                format!("feature:{}:reach:{r}", e.feature.id),
                format!("{}'s reach `{r}` is no command an agent can look up", e.feature.id),
            )
            .span(key_span(cx, e, "reach"))
            .help("write a command or a prefix of two levels (`session.can`), with `#Variant` where one variant does it, a call of the command line (`tool export`), or `window`"),
        );
    }
}

/// The span of a key in the block
fn key_span(cx: &Context<'_>, e: &Entry, key: &str) -> Span {
    let n = line(cx, e, |t| front::line_in(t, "agents", key));
    Span::new(e.path.clone(), n)
}

/// A line of the feature's file, 0 when `find` does not find it
fn line(cx: &Context<'_>, e: &Entry, find: impl Fn(&str) -> Option<u32>) -> u32 {
    cx.project.read(&e.path).and_then(|t| find(&t)).unwrap_or(0)
}
