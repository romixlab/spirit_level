//! Text helpers: masking what is quoted, code or markup, matching phrases on word boundaries, emoji. Words and
//! sentences come from `sl_docs::text`.

use sl_docs::dialect::Snippets;

/// The line with inline code (`` `x` ``), quoted text ("x", “x”) and link targets (`](x)`) replaced by spaces:
/// a phrase there is mentioned, not used. Byte offsets and so columns stay where they were
pub fn mask(line: &str) -> String {
    mask_inner(line, true)
}

/// Like [`mask`], but a link target (`](x)`) is left as is: a lint over URLs needs to see it
pub fn mask_keep_links(line: &str) -> String {
    mask_inner(line, false)
}

fn mask_inner(line: &str, mask_links: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut close: Option<&str> = None;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let w = c.len_utf8();
        match close {
            Some(end) if rest.starts_with(end) => {
                push_blank(&mut out, end);
                rest = &rest[end.len()..];
                close = None;
                continue;
            }
            Some(_) => push_blank(&mut out, &rest[..w]),
            None => {
                let open = match c {
                    '`' => Some("`"),
                    '"' => Some("\""),
                    '“' => Some("”"),
                    ']' if mask_links && rest[1..].starts_with('(') => Some(")"),
                    _ => None,
                };
                match open {
                    // a quote only opens when it closes on the same line
                    Some(end) if rest[w..].contains(end) => {
                        push_blank(&mut out, &rest[..w]);
                        close = Some(end);
                    }
                    _ => out.push(c),
                }
            }
        }
        rest = &rest[w..];
    }
    out
}

fn push_blank(out: &mut String, s: &str) {
    out.extend(std::iter::repeat_n(' ', s.len()));
}

/// The character and run length of the fence a line opens: a run of at least 3 backticks or tildes
fn fence_open(t: &str) -> Option<(char, usize)> {
    let ch = t.chars().next().filter(|&c| c == '`' || c == '~')?;
    let n = t.chars().take_while(|&c| c == ch).count();
    (n >= 3).then_some((ch, n))
}

/// Whether the line closes a fence of `ch` opened with `len` backticks or tildes: a run of at least `len`,
/// with nothing but whitespace after it (`CommonMark`: a fence closes only on as long a run as opened it)
fn fence_close(t: &str, ch: char, len: usize) -> bool {
    let n = t.chars().take_while(|&c| c == ch).count();
    n >= len && t[n..].chars().all(char::is_whitespace)
}

/// A Markdown text with the lines of its fenced code blocks and snippet includes emptied
pub fn prose_source(text: &str) -> String {
    let mut fence: Option<(char, usize)> = None;
    let mut snippets = Snippets::default();
    let mut out = String::with_capacity(text.len());
    for l in text.lines() {
        let t = l.trim_start();
        let hidden = match fence {
            Some((ch, len)) if fence_close(t, ch, len) => {
                fence = None;
                true
            }
            Some(_) => true,
            None => match fence_open(t) {
                Some(f) => {
                    fence = Some(f);
                    true
                }
                None => snippets.includes(l),
            },
        };
        if !hidden {
            out.push_str(l);
        }
        out.push('\n');
    }
    out
}

/// The lines of a Markdown text as [`prose_source`] gives them, code spans blanked, [`mask`]ed and numbered from 1
pub fn markdown_lines(text: &str) -> Vec<(u32, String)> {
    let read = blank_code(&prose_source(text));
    (1..).zip(read.lines().map(mask)).collect()
}

/// The text up to its first blank line
fn paragraph(text: &str) -> &str {
    let end = text
        .split_inclusive('\n')
        .enumerate()
        .take_while(|(i, l)| *i == 0 || !l.trim().is_empty())
        .map(|(_, l)| l.len())
        .sum();
    &text[..end]
}

/// Whether a trimmed line of Markdown starts a list item
pub fn starts_item(t: &str) -> bool {
    t.starts_with("- ")
        || t.starts_with("* ")
        || t.split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The text up to the first blank line, list item, heading or table row below its first line: where inline markup
/// that opens in `text` has to close
fn inline_block(text: &str) -> &str {
    let text = paragraph(text);
    let mut end = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        let t = l.trim();
        if i > 0 && (starts_item(t) || t.starts_with(['#', '|'])) {
            break;
        }
        end += l.len();
    }
    &text[..end]
}

/// The bytes of the code span that starts `text`, or of its backticks when nothing closes them
fn code_span_len(text: &str) -> usize {
    let ticks = |s: &str| s.len() - s.trim_start_matches('`').len();
    let open = ticks(text);
    let body = inline_block(text);
    let mut at = open;
    while let Some(i) = body[at..].find('`') {
        let run = ticks(&body[at + i..]);
        at += i + run;
        if run == open {
            return at;
        }
    }
    open
}

/// The bytes of the HTML comment or tag that starts `text`; None when the `<` there is text
fn html_len(text: &str) -> Option<usize> {
    if text.starts_with("<!--") {
        return text[2..].find("-->").map(|i| i + 5);
    }
    let tag = paragraph(text);
    let closing = tag.starts_with("</");
    let mut rest = &tag[if closing { 2 } else { 1 }..];
    if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    rest = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '-');
    loop {
        let after = rest.trim_start();
        let spaced = after.len() < rest.len();
        if let Some(end) = after
            .strip_prefix('>')
            .or_else(|| after.strip_prefix("/>").filter(|_| !closing))
        {
            return Some(tag.len() - end.len());
        }
        let name = |c: char| c.is_ascii_alphabetic() || c == '_' || c == ':';
        if closing || !spaced || !after.starts_with(name) {
            return None;
        }
        rest = after.trim_start_matches(|c: char| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')
        });
        if let Some(value) = rest.trim_start().strip_prefix('=') {
            rest = after_value(value.trim_start())?;
        }
    }
}

/// What follows the attribute value that starts `text`, quoted or not
fn after_value(text: &str) -> Option<&str> {
    if let Some(q) = text.chars().next().filter(|c| matches!(c, '"' | '\'')) {
        return text[1..].split_once(q).map(|(_, rest)| rest);
    }
    let rest = text.trim_start_matches(|c: char| {
        !c.is_whitespace() && !matches!(c, '"' | '\'' | '=' | '<' | '>' | '`')
    });
    (rest.len() < text.len()).then_some(rest)
}

/// A Markdown text with its HTML tags, attributes included, and comments replaced by spaces: the text between tags
/// stays, as do code spans. Line ends and byte offsets stay where they were
pub fn blank_html(text: &str) -> String {
    blank(text, Markup::Html)
}

/// A Markdown text with its code spans replaced by spaces, those that go on over a line end too. Line ends and byte
/// offsets stay where they were
pub fn blank_code(text: &str) -> String {
    blank(text, Markup::Code)
}

/// What [`blank`] replaces
#[derive(Clone, Copy, PartialEq, Eq)]
enum Markup {
    /// Tags and comments
    Html,
    /// Code spans
    Code,
}

fn blank(text: &str, what: Markup) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['<', '`', '\\']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let (len, hide) = match rest.as_bytes()[0] {
            b'<' => html_len(rest).map_or((1, false), |n| (n, what == Markup::Html)),
            b'`' => {
                let n = code_span_len(rest);
                // backticks nothing closes are text
                (
                    n,
                    what == Markup::Code && !rest[..n].bytes().all(|b| b == b'`'),
                )
            }
            _ => (
                1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                false,
            ),
        };
        let (piece, after) = rest.split_at(len);
        if hide {
            for (n, line) in piece.split('\n').enumerate() {
                if n > 0 {
                    out.push('\n');
                }
                push_blank(&mut out, line);
            }
        } else {
            out.push_str(piece);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Byte offsets of every occurrence of `phrase` in `text`, case-insensitive (ASCII), standing as whole words:
/// no letter or digit right before or after it
pub fn find_phrase(text: &str, phrase: &str) -> Vec<usize> {
    find_occurrences(text, phrase, boundary)
}

/// Byte offsets of every occurrence of `needle` in `text`, case-insensitive (ASCII); unlike [`find_phrase`], it
/// may land inside a word, for a needle (`utm_`, `?si=`) that is never a word on its own
pub fn find_substring(text: &str, needle: &str) -> Vec<usize> {
    find_occurrences(text, needle, |_, _, _, _| true)
}

fn find_occurrences(
    text: &str,
    needle: &str,
    at_boundary: impl Fn(&str, usize, usize, &str) -> bool,
) -> Vec<usize> {
    let hay = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(i) = hay[from..].find(&needle) {
        let at = from + i;
        if at_boundary(&hay, at, at + needle.len(), &needle) {
            out.push(at);
        }
        from = at + needle.len();
    }
    out
}

fn boundary(hay: &str, at: usize, end: usize, needle: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let before_ok = !needle.starts_with(word) || !hay[..at].chars().next_back().is_some_and(word);
    let after_ok = !needle.ends_with(word) || !hay[end..].chars().next().is_some_and(word);
    before_ok && after_ok
}

/// Whether a character is an emoji (pictographs, symbols and dingbats; not arrows, math or box drawing)
pub fn is_emoji(c: char) -> bool {
    matches!(c as u32,
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x3030 | 0x303D)
}

/// The emoji of a text with their byte offsets, skipping those in `allow`
pub fn emoji<'a>(text: &'a str, allow: &[String]) -> Vec<(usize, &'a str)> {
    text.char_indices()
        .filter(|(_, c)| is_emoji(*c))
        .map(|(i, c)| (i, &text[i..i + c.len_utf8()]))
        .filter(|(_, e)| !allow.iter().any(|a| a.trim_end_matches('\u{FE0F}') == *e))
        .collect()
}

/// 1-based column of a byte offset
pub fn column(text: &str, offset: usize) -> u32 {
    text[..offset.min(text.len())].chars().count() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masking() {
        assert_eq!(
            mask("say `let me` and \"note that\" ok"),
            "say          and             ok"
        );
        assert_eq!(
            mask("[a](http://x/let-me) b"),
            format!("[a{} b", " ".repeat(18))
        );
        assert_eq!(mask("an \"open quote"), "an \"open quote");
        let md = markdown_lines("text\n```\nlet me\n```\nmore\n");
        assert_eq!(md[2], (3, String::new()));
        assert_eq!(md[4], (5, "more".into()));
        let md = markdown_lines("a\n    --8<-- \"b.md\"\nc\n");
        assert_eq!(md[1], (2, String::new()));
        assert_eq!(
            mask_keep_links("[docs](https://x/?utm_source=y) \"note that\""),
            format!("[docs](https://x/?utm_source=y) {}", " ".repeat(11))
        );
    }

    #[test]
    fn a_longer_fence_holds_a_shorter_one() {
        let text = "````text\n```bits\nnot prose, even after the inner fence\n```\nstill not prose\n````\n\nAfter.\n";
        let md = markdown_lines(text);
        for (line, t) in &md[..6] {
            assert_eq!(t, "", "line {line}");
        }
        assert_eq!(md[7], (8, "After.".into()));
    }

    #[test]
    fn html_is_no_text() {
        let shown = |s: &str| {
            blank_html(s)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let badge = "- <span class=\"b\"><svg viewBox=\"0 0 1 1\" aria-hidden=true><rect x=\"0\"/></svg><span>Basic</span></span>";
        assert_eq!(shown(badge), "- Basic");
        assert_eq!(blank_html(badge).len(), badge.len());
        assert_eq!(
            shown("a <a\n  title='x > y'>b</a > c <!-- d\n\ne --> f<br />g"),
            "a b c f g"
        );
        assert_eq!(blank_html("<i\n>x").lines().count(), 2);
        for text in [
            "a < b and c > d",
            "see <https://example.org/a> or <me@example.org>",
            "`<b>` and ``a ` <i>`` stay",
            "\\<b> is escaped",
            "<b\n\n> spans no blank line",
            "<!-- never closed",
            "<a href=>",
        ] {
            assert_eq!(blank_html(text), text);
        }
    }

    #[test]
    fn a_code_span_goes_on_over_a_line_end() {
        let text = "Run `just\nsave`; then\n- an open ` tick\n- and `one` more\n\n``a ` b`` \\`x <i t='`'> `c`\n";
        let got = blank_code(text);
        assert_eq!(got.len(), text.len());
        let lines: Vec<&str> = got.lines().map(str::trim_end).collect();
        assert_eq!(
            lines,
            [
                "Run",
                "     ; then",
                "- an open ` tick",
                "- and       more",
                "",
                "          \\`x <i t='`'>"
            ]
        );
        let md = markdown_lines("say `let\nme` see\n");
        assert_eq!(md[1].1.trim(), "see");
    }

    #[test]
    fn phrases() {
        assert_eq!(find_phrase("Let me see; outlet media", "let me"), vec![0]);
        assert_eq!(find_phrase("hackathon", "hack"), [] as [usize; 0]);
        assert_eq!(find_phrase("wait, what", "wait,"), vec![0]);
        assert_eq!(find_phrase("ÄÖ note that", "note that"), vec![5]);
    }

    #[test]
    fn substrings() {
        assert_eq!(
            find_substring("see ?utm_source=newsletter here", "utm_"),
            vec![5]
        );
        assert_eq!(find_substring("see ?si=abc here", "?si="), vec![4]);
        assert_eq!(find_substring("no tracking here", "utm_"), [] as [usize; 0]);
    }

    #[test]
    fn emojis() {
        let allow = vec!["✅".to_owned()];
        let e: Vec<&str> = emoji("ok ✅ 🚀 → ✨", &allow)
            .into_iter()
            .map(|e| e.1)
            .collect();
        assert_eq!(e, vec!["🚀", "✨"]);
        // ❌ is an emoji: the default allow list lets it pass as the mark of a dropped item
        assert_eq!(emoji("❌ dropped", &[]).len(), 1);
    }
}
