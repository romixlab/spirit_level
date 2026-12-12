//! Numbers inside a wrapper a declaration names: a `Result`, an atomic, a `NonZero`, a tuple of one storage or a
//! range; and how the written type changes when the number takes its unit.

use crate::items::{numeric, tidy};
use crate::names::storage_range;

/// How the type around a number changes when the number gets its unit
pub(crate) enum Swap {
    /// The storage word, once: `Option<u32>`, `Result<u32, Error>`
    Storage,
    /// Every storage word: `(u32, u32)`, `Range<u32>`
    Every,
    /// The wrapper, written as this text: `NonZeroU32`, `NonZero<u32>`
    NonZero(String),
    /// An atomic, written as this text: no unit type is atomic, so the type stays
    Atomic(String),
}

/// A plain number in a declared type
pub(crate) struct Num {
    pub storage: String,
    pub swap: Swap,
    /// The number sits in a wrapper the message names
    pub wrapped: bool,
}

impl Num {
    /// The plain number in a declared type, alone or in a wrapper
    pub fn of(ty: &syn::Type) -> Option<Self> {
        if let Some(storage) = numeric(ty) {
            return Some(Self {
                storage,
                swap: Swap::Storage,
                wrapped: false,
            });
        }
        wrapped(ty).map(|(storage, swap)| Self {
            storage,
            swap,
            wrapped: true,
        })
    }

    /// The written type `shown` with the number given the type `ty`
    pub fn swapped(&self, shown: &str, ty: &str) -> String {
        match &self.swap {
            Swap::Storage => replace_words(shown, &self.storage, ty, 1),
            Swap::Every => replace_words(shown, &self.storage, ty, usize::MAX),
            Swap::NonZero(text) => shown.replacen(text.as_str(), ty, 1),
            Swap::Atomic(_) => ty.to_owned(),
        }
    }

    /// The range a `NonZero` of an unsigned storage holds: no zero
    pub fn nonzero_range(&self) -> Option<(i128, i128)> {
        let Swap::NonZero(_) = self.swap else {
            return None;
        };
        storage_range(&self.storage)
            .filter(|r| r.0 == 0)
            .map(|r| (1, r.1))
    }

    /// The atomic the number sits in
    pub fn atomic(&self) -> Option<&str> {
        match &self.swap {
            Swap::Atomic(t) => Some(t),
            _ => None,
        }
    }
}

/// The numeric type a wrapper's name holds: `u32` of `AtomicU32` and `NonZeroU32`
fn named_storage(rest: &str) -> Option<String> {
    let s = rest.to_ascii_lowercase();
    numeric(&syn::parse_str(&s).ok()?)
}

/// The number inside a wrapper, also inside an `Option`, a `Vec`, an array, a slice or a reference
fn wrapped(ty: &syn::Type) -> Option<(String, Swap)> {
    match ty {
        syn::Type::Path(p) if p.qself.is_none() => {
            let seg = p.path.segments.last()?;
            let args: Vec<&syn::Type> = match &seg.arguments {
                syn::PathArguments::AngleBracketed(a) => a
                    .args
                    .iter()
                    .filter_map(|g| match g {
                        syn::GenericArgument::Type(t) => Some(t),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let head = seg.ident.to_string();
            match (head.as_str(), args.as_slice()) {
                ("Option" | "Vec", [inner]) => wrapped(inner),
                ("Result", [ok, ..]) => numeric(ok)
                    .map(|s| (s, Swap::Storage))
                    .or_else(|| wrapped(ok)),
                ("Range" | "RangeInclusive", [inner]) => numeric(inner).map(|s| (s, Swap::Every)),
                ("NonZero", [inner]) => numeric(inner).map(|s| (s, Swap::NonZero(tidy(ty)))),
                (h, []) => {
                    if let Some(s) = h.strip_prefix("NonZero").and_then(named_storage) {
                        Some((s, Swap::NonZero(tidy(ty))))
                    } else {
                        let s = h.strip_prefix("Atomic").and_then(named_storage)?;
                        Some((s, Swap::Atomic(tidy(ty))))
                    }
                }
                _ => None,
            }
        }
        syn::Type::Tuple(t) if t.elems.len() >= 2 => {
            let all: Vec<String> = t.elems.iter().map(numeric).collect::<Option<_>>()?;
            let first = all.first()?.clone();
            all.iter()
                .all(|s| *s == first)
                .then_some((first, Swap::Every))
        }
        syn::Type::Array(a) => wrapped(&a.elem),
        syn::Type::Slice(s) => wrapped(&s.elem),
        syn::Type::Reference(r) => wrapped(&r.elem),
        syn::Type::Paren(p) => wrapped(&p.elem),
        _ => None,
    }
}

/// The text with up to `n` whole-word `word`s replaced
pub(crate) fn replace_words(text: &str, word: &str, with: &str, n: usize) -> String {
    let b = text.as_bytes();
    let w = |j: usize| {
        b.get(j)
            .is_some_and(|x| x.is_ascii_alphanumeric() || *x == b'_')
    };
    let mut out = String::with_capacity(text.len());
    let (mut from, mut done) = (0, 0);
    while done < n
        && let Some(i) = text[from..].find(word).map(|i| i + from)
    {
        let end = i + word.len();
        if (i == 0 || !w(i - 1)) && !w(end) {
            out.push_str(&text[from..i]);
            out.push_str(with);
            done += 1;
        } else {
            out.push_str(&text[from..end]);
        }
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// A `CamelCase` name as `snake_case`: `ReadTimeoutMs` to `read_timeout_ms`, `RTCDelay` to `rtc_delay`
pub(crate) fn snake(name: &str) -> String {
    let cs: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in cs.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            let prev = cs[i - 1];
            let next_lower = cs.get(i + 1).is_some_and(char::is_ascii_lowercase);
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_lower)
            {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// A `snake_case` name as `CamelCase`
pub(crate) fn camel(name: &str) -> String {
    name.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_ascii_uppercase().to_string() + &c.as_str().to_ascii_lowercase()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(ty: &str) -> Option<(String, String, bool)> {
        let t: syn::Type = syn::parse_str(ty).expect("test type parses");
        Num::of(&t).map(|n| {
            let shown = tidy(&t);
            (n.storage.clone(), n.swapped(&shown, "X"), n.wrapped)
        })
    }

    #[test]
    fn numbers_inside_wrappers() {
        let some = |s: &str, t: &str| Some((s.to_owned(), t.to_owned(), true));
        assert_eq!(num("Result<u32, Error>"), some("u32", "Result<X, Error>"));
        assert_eq!(num("Option<NonZeroU16>"), some("u16", "Option<X>"));
        assert_eq!(num("core::num::NonZero<u64>"), some("u64", "X"));
        assert_eq!(num("AtomicU32"), some("u32", "X"));
        assert_eq!(num("(f32, f32)"), some("f32", "(X, X)"));
        assert_eq!(num("Range<u32>"), some("u32", "Range<X>"));
        assert_eq!(
            num("Option<u32>"),
            Some(("u32".to_owned(), "Option<X>".to_owned(), false))
        );
    }

    #[test]
    fn no_number_in_bytes_flags_or_mixed_tuples() {
        assert_eq!(num("Result<Vec<u8>, Error>"), None);
        assert_eq!(num("AtomicBool"), None);
        assert_eq!(num("(u32, f32)"), None);
        assert_eq!(num("Result<(), Error>"), None);
    }

    #[test]
    fn a_nonzero_unsigned_starts_at_one() {
        let t: syn::Type = syn::parse_str("NonZeroU8").expect("test type parses");
        assert_eq!(Num::of(&t).and_then(|n| n.nonzero_range()), Some((1, 255)));
        let t: syn::Type = syn::parse_str("NonZeroI8").expect("test type parses");
        assert_eq!(Num::of(&t).and_then(|n| n.nonzero_range()), None);
    }

    #[test]
    fn camel_and_snake() {
        assert_eq!(snake("ReadTimeoutMs"), "read_timeout_ms");
        assert_eq!(snake("RTCDelay"), "rtc_delay");
        assert_eq!(snake("Timeout"), "timeout");
        assert_eq!(camel("read_timeout"), "ReadTimeout");
    }

    #[test]
    fn replaces_whole_words() {
        assert_eq!(
            replace_words("(u32, u32)", "u32", "X", usize::MAX),
            "(X, X)"
        );
        assert_eq!(replace_words("Foo<u32, u32>", "u32", "X", 1), "Foo<X, u32>");
        assert_eq!(replace_words("u320", "u32", "X", 1), "u320");
    }
}
