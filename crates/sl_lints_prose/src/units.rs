//! The prose of a project: the lines of its Markdown files and the comments of its Rust sources, masked so that
//! code and quoted text never match.

use crate::text::{blank_code, blank_html, mask, mask_keep_links, prose_source};
use sl_analysis::Context;
use sl_analysis::comments::{CommentKind, comments};
use sl_core::Params;

/// Where a line of prose comes from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// A Markdown file
    Doc,
    /// A Rust comment of this kind
    Comment(CommentKind),
}

/// One line of prose, masked
pub struct Line {
    /// The file, relative to the root
    pub file: String,
    /// Its line (1-based)
    pub line: u32,
    /// The masked text
    pub text: String,
    /// Where it comes from
    pub from: From,
    /// The crate of a comment
    pub krate: Option<String>,
    /// The byte offset of `text` in its source line (a comment's text starts after the marker)
    pub base: usize,
    /// The source line, for columns; empty for a line of fenced code or of a snippet include
    pub raw: String,
}

impl Line {
    /// The 1-based column in the source line of a byte offset in `text`
    pub fn column(&self, at: usize) -> u32 {
        crate::text::column(&self.raw, self.base + at)
    }
}

/// Every file of the project matching one of `files` and none of `skip` ([`sl_docs::walk::files`])
pub fn files(cx: &Context<'_>, include: &[String], skip: &[String]) -> Vec<String> {
    let p = cx.project;
    let members: Vec<&str> = p.packages.iter().map(|k| k.dir.as_str()).collect();
    sl_docs::walk::files(&p.root, &members, include, skip)
}

/// The masked lines of the Markdown files a lint's `files` and `skip` parameters select
pub fn doc_lines(cx: &Context<'_>, params: &Params) -> Vec<Line> {
    doc_lines_with(cx, params, false, mask)
}

/// Like [`doc_lines`], but HTML tags and comments are blanked too: for a lint that counts words
pub fn doc_word_lines(cx: &Context<'_>, params: &Params) -> Vec<Line> {
    doc_lines_with(cx, params, true, mask)
}

/// Like [`doc_lines`], but a link target (`](x)`) is left as is: a lint over URLs needs to see it
pub fn doc_lines_keep_links(cx: &Context<'_>, params: &Params) -> Vec<Line> {
    doc_lines_with(cx, params, false, mask_keep_links)
}

fn doc_lines_with(
    cx: &Context<'_>,
    params: &Params,
    words_only: bool,
    mask_line: fn(&str) -> String,
) -> Vec<Line> {
    let mut out = Vec::new();
    for f in files(cx, params.list("files"), params.list("skip")) {
        let Some(text) = cx.project.read(&f) else {
            continue;
        };
        let source = prose_source(&text);
        let read = if words_only {
            blank_code(&blank_html(&source))
        } else {
            blank_code(&source)
        };
        for (line, (raw, read)) in (1..).zip(source.lines().zip(read.lines())) {
            out.push(Line {
                file: f.clone(),
                line,
                raw: raw.to_owned(),
                text: mask_line(read),
                from: From::Doc,
                krate: None,
                base: 0,
            });
        }
    }
    out
}

/// The masked comment lines of every Rust source of the workspace members; code blocks inside doc comments are
/// left out
pub fn comment_lines(cx: &Context<'_>) -> Vec<Line> {
    comment_lines_with(cx, mask)
}

/// Like [`comment_lines`], but a link target (`](x)`) is left as is: a lint over URLs needs to see it
pub fn comment_lines_keep_links(cx: &Context<'_>) -> Vec<Line> {
    comment_lines_with(cx, mask_keep_links)
}

fn comment_lines_with(cx: &Context<'_>, mask_line: impl Fn(&str) -> String) -> Vec<Line> {
    let mut out = Vec::new();
    for pkg in &cx.project.packages {
        for src in cx.project.sources(pkg) {
            let mut fence = false;
            // lines that read as one text: adjacent, of one kind, with no code before the later ones
            let mut block = out.len();
            let raw: Vec<&str> = src.text.lines().collect();
            for c in comments(&src.text) {
                for (i, l) in c.text.lines().enumerate() {
                    if l.trim_start().starts_with("```") {
                        fence = !fence;
                        continue;
                    }
                    if fence && c.kind.is_doc() {
                        continue;
                    }
                    let n = c.line + i as u32;
                    let raw = raw.get(n as usize - 1).copied().unwrap_or("");
                    let goes_on = out.last().is_some_and(|p: &Line| {
                        p.line + 1 == n
                            && p.from == From::Comment(c.kind)
                            && !(c.trailing && i == 0)
                    });
                    if !goes_on {
                        mask_block(&mut out[block..], &mask_line);
                        block = out.len();
                    }
                    out.push(Line {
                        file: src.rel.clone(),
                        line: n,
                        text: l.to_owned(),
                        from: From::Comment(c.kind),
                        krate: Some(pkg.name.clone()),
                        base: raw.find(l).unwrap_or(0),
                        raw: raw.to_owned(),
                    });
                }
                if !c.kind.is_doc() {
                    fence = false;
                }
            }
            mask_block(&mut out[block..], &mask_line);
        }
    }
    out
}

/// Masks the lines of one text: code spans across its line ends first, then each line
fn mask_block(lines: &mut [Line], mask_line: impl Fn(&str) -> String) {
    let text: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    let read = blank_code(&text.join("\n"));
    for (l, read) in lines.iter_mut().zip(read.split('\n')) {
        l.text = mask_line(read);
    }
}

/// The lines a text lint checks: the documents its parameters select, and comments when its `comments`
/// parameter is on
pub fn lines(cx: &Context<'_>, id: &str) -> Vec<Line> {
    let params = cx.params(id);
    let mut out = doc_lines(cx, params);
    if params.bool("comments") {
        out.extend(comment_lines(cx));
    }
    out
}

/// Like [`lines`], but with [`doc_lines_keep_links`] and [`comment_lines_keep_links`]: a link target is left
/// as is, for a lint over URLs
pub fn lines_keep_links(cx: &Context<'_>, id: &str) -> Vec<Line> {
    let params = cx.params(id);
    let mut out = doc_lines_keep_links(cx, params);
    if params.bool("comments") {
        out.extend(comment_lines_keep_links(cx));
    }
    out
}
