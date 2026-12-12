//! What a doc comment says about the unit of the number it documents: "in ms", "Buffer size, bytes",
//! "Timeout (ms)", "Seconds since boot". A unit named anywhere else in the text is no evidence.

use crate::names::Tables;

/// A unit a doc comment gives
pub(crate) struct DocUnit {
    /// The words that name it, as the doc writes them: `in ms`
    pub phrase: String,
    /// The word of the units table it stands for
    pub unit: String,
    /// The doc counts it from a moment: "since", "epoch", "unix", "timestamp"
    pub since: bool,
}

/// The lines of the doc comments among the attributes
pub(crate) fn doc_lines(attrs: &[syn::Attribute]) -> impl Iterator<Item = String> + '_ {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .filter_map(|a| match &a.meta {
            syn::Meta::NameValue(nv) => match &nv.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) => Some(s.value()),
                _ => None,
            },
            _ => None,
        })
}

/// The first unit the doc comment gives in one of the forms it is read in
pub(crate) fn doc_unit(attrs: &[syn::Attribute], tables: &Tables) -> Option<DocUnit> {
    let lines: Vec<String> = doc_lines(attrs).collect();
    let words: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
    let since = words.iter().any(|w| {
        matches!(
            bare(w).to_lowercase().as_str(),
            "since" | "epoch" | "unix" | "timestamp"
        )
    });
    let (phrase, unit) = lines
        .iter()
        .find_map(|l| line_unit(l, tables))
        .or_else(|| leading(&words, tables))?;
    Some(DocUnit {
        phrase,
        unit,
        since,
    })
}

/// The word without the punctuation around it
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '`' | '*' | '_'))
}

/// The unit a word names, when nothing but punctuation that ends a phrase follows it
fn unit_word(word: &str, tables: &Tables) -> Option<String> {
    let w = word.trim_end_matches(['.', ',', ';', ':']);
    tables.doc_unit(&w.to_lowercase())
}

/// Whether the word makes the unit before it part of a rate: `in bytes per second`
fn rate_after(word: Option<&&str>) -> bool {
    word.is_some_and(|w| {
        let w = w.to_lowercase();
        w == "per" || w.starts_with('/')
    })
}

/// `in UNIT`, `, UNIT` at the end of the line, or `(UNIT)` and `[UNIT]` on their own
fn line_unit(line: &str, tables: &Tables) -> Option<(String, String)> {
    let ws: Vec<&str> = line.split_whitespace().collect();
    for (i, w) in ws.iter().enumerate() {
        let next = ws.get(i + 1);
        if w.eq_ignore_ascii_case("in")
            && let Some(n) = next
            && let Some(u) = unit_word(n, tables)
            && (n.ends_with(['.', ',', ';', ':']) || !rate_after(ws.get(i + 2)))
        {
            return Some((
                format!("in {}", n.trim_end_matches(['.', ',', ';', ':'])),
                u,
            ));
        }
        if w.ends_with(',')
            && i + 2 == ws.len()
            && let Some(n) = next
            && let Some(u) = unit_word(n, tables)
        {
            return Some((format!(", {}", n.trim_end_matches('.')), u));
        }
        let inner = w
            .trim_end_matches(['.', ',', ';', ':'])
            .strip_prefix(['(', '['])
            .and_then(|x| x.strip_suffix([')', ']']));
        if i > 0
            && let Some(x) = inner
            && let Some(u) = tables.doc_unit(&x.to_lowercase())
        {
            return Some((w.trim_end_matches(['.', ',', ';', ':']).to_owned(), u));
        }
    }
    None
}

/// A doc that starts with a unit in words: "Seconds since boot", "Bytes left in the buffer"
fn leading(words: &[&str], tables: &Tables) -> Option<(String, String)> {
    let first = words.first()?;
    if first.len() < 4 || rate_after(words.get(1)) || first.ends_with(['.', ',', ';', ':']) {
        return None;
    }
    let u = tables.doc_unit(&first.to_lowercase())?;
    let phrase = words
        .get(1)
        .map(|n| bare(n))
        .filter(|n| n.chars().all(char::is_alphabetic))
        .map_or_else(|| (*first).to_owned(), |n| format!("{first} {n}"));
    Some((phrase, u))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::tables_with_docs;

    fn read(doc: &str) -> Option<(String, String, bool)> {
        let attrs: Vec<syn::Attribute> = doc
            .lines()
            .map(|l| syn::parse_quote!(#[doc = #l]))
            .collect();
        doc_unit(&attrs, &tables_with_docs()).map(|d| (d.phrase, d.unit, d.since))
    }

    fn unit(doc: &str) -> Option<String> {
        read(doc).map(|(_, u, _)| u)
    }

    #[test]
    fn in_a_unit() {
        assert_eq!(
            read(" Poll period in ms."),
            Some(("in ms".to_owned(), "ms".to_owned(), false))
        );
        assert_eq!(
            unit(" How long to wait, in milliseconds"),
            Some("ms".to_owned())
        );
        assert_eq!(unit(" Throughput in bytes per second"), None);
        assert_eq!(
            unit(" Stored in bytes, little endian"),
            Some("bytes".to_owned())
        );
    }

    #[test]
    fn a_unit_after_a_comma_or_in_brackets() {
        assert_eq!(unit(" Buffer size, bytes."), Some("bytes".to_owned()));
        assert_eq!(unit(" Timeout (ms)"), Some("ms".to_owned()));
        assert_eq!(unit(" Rail [mV] of the core"), Some("mv".to_owned()));
        assert_eq!(unit(" Number of retry(s)"), None);
        assert_eq!(unit(" Bytes, then the checksum"), None);
    }

    #[test]
    fn a_doc_that_starts_with_a_unit() {
        assert_eq!(
            read(" Seconds since boot"),
            Some(("Seconds since".to_owned(), "s".to_owned(), true))
        );
        assert_eq!(unit(" Bytes per frame"), None);
        assert_eq!(
            read(" Bytes [`scan`] reads at a time"),
            Some(("Bytes".to_owned(), "bytes".to_owned(), false))
        );
    }

    #[test]
    fn a_unit_named_elsewhere_is_no_evidence() {
        assert_eq!(unit(" Waits up to 10 ms for the bus"), None);
        assert_eq!(unit(" The ms field of the header"), None);
    }
}
