//! Dated comments (`spirit-level: due(2027-01-31) what to do`): a finding from their day on, or at once when written
//! wrong.

use sl_analysis::{Context, due};
use sl_core::{Diagnostic, Span};

pub(crate) fn run(cx: &Context<'_>) {
    let id = "due-comments";
    if !cx.enabled(id) {
        return;
    }
    let (dated, invalid) = due::collect(cx.project);
    for d in dated {
        let when = match -d.days_left(cx.today).get() {
            0 => format!("due today ({})", d.date),
            1 => format!("due since {} (1 day late)", d.date),
            late @ 2.. => format!("due since {} ({late} days late)", d.date),
            _ => continue,
        };
        // the item leaves the days late out: it stays the same from one day to the next
        emit(
            cx,
            Diagnostic::new(
                id,
                format!("{}:{}:{}", d.file, d.date, d.text),
                format!("{when}: {}", d.text),
            )
            .span(Span::new(d.file, d.line))
            .help("do what it says and remove the comment; if it has to wait, set a new date and say why"),
            d.krate,
        );
    }
    for p in invalid {
        emit(
            cx,
            Diagnostic::new(id, format!("{}:invalid:{}", p.file, p.message), p.message)
                .span(Span::new(p.file, p.line))
                .help("write `spirit-level: due(YYYY-MM-DD) what to do`"),
            p.krate,
        );
    }
}

fn emit(cx: &Context<'_>, d: Diagnostic, krate: Option<String>) {
    cx.emit(match krate {
        Some(k) => d.krate(k),
        None => d,
    });
}
