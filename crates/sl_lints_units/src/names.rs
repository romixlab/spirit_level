//! Names and the tables that map their words to `exact_units` types.

use sl_core::Params;

/// The tables of the lints' parameters, parsed once per crate
pub(crate) struct Tables {
    units: Vec<(String, String)>,
    words: Vec<(String, String)>,
    qualifiers: Vec<String>,
    untyped: Vec<String>,
    points: Vec<String>,
    core: Vec<String>,
    doc_units: Vec<(String, String)>,
    plain: Vec<(String, String)>,
    pub durations: Vec<String>,
    ranges: Vec<(String, (i128, i128))>,
    pub unbounded: Vec<String>,
}

/// `word=value` entries; an entry without `=` is skipped, as the config check can't see inside strings
fn pairs(list: &[String]) -> Vec<(String, String)> {
    list.iter()
        .filter_map(|e| e.split_once('='))
        .map(|(w, t)| (w.trim().to_ascii_lowercase(), t.trim().to_owned()))
        .collect()
}

impl Tables {
    pub fn new(quantity: &Params, plain: &Params, bounds: &Params) -> Self {
        Self {
            units: pairs(quantity.list("units")),
            words: pairs(quantity.list("words")),
            qualifiers: quantity.list("qualifiers").to_vec(),
            untyped: quantity.list("untyped-units").to_vec(),
            points: quantity.list("points").to_vec(),
            core: quantity.list("core").to_vec(),
            doc_units: pairs(quantity.list("doc-units")),
            plain: pairs(plain.list("words")),
            durations: plain.list("durations").to_vec(),
            ranges: pairs(bounds.list("ranges"))
                .into_iter()
                .filter_map(|(w, r)| parse_range(&r).map(|r| (w, r)))
                .collect(),
            unbounded: bounds.list("unbounded").to_vec(),
        }
    }

    /// The words of the name without qualifiers
    fn unqualified(&self, name: &str) -> Vec<String> {
        words(name)
            .into_iter()
            .filter(|w| !self.qualifiers.contains(w))
            .collect()
    }

    /// The word that ends the name, before any qualifiers; a one-letter word only after another word
    /// (`temp_c`, never a bare `c`)
    fn last(&self, name: &str) -> Option<String> {
        let ws = self.unqualified(name);
        let last = ws.last()?;
        (last.len() > 1 || ws.len() > 1).then(|| last.clone())
    }

    /// The unit that ends the name and its type: a word of the units table (`timeout_ms`), or a rate `X_per_Y`
    /// whose `Y` is one (`tx_bytes_per_s`), over `X` when it is one too and over what is counted (`Of`) when not
    pub fn unit(&self, name: &str) -> Option<(String, String)> {
        let last = self.last(name)?;
        let ty = lookup(&self.units, &last)?;
        let ws = self.unqualified(name);
        let n = ws.len();
        if n < 2 || ws[n - 2] != "per" {
            return Some((last, ty.to_owned()));
        }
        let (yu, ys) = fixed_parts(ty)?;
        let x = n.checked_sub(3).map(|i| ws[i].as_str());
        let (xu, xs) = x
            .and_then(|x| lookup(&self.units, x))
            .and_then(fixed_parts)
            .unwrap_or(("Of", "One"));
        let word = x.map_or_else(|| format!("per_{last}"), |x| format!("{x}_per_{last}"));
        let scale = quotient(xs, ys).unwrap_or("P");
        Some((word, format!("Fixed<Per<{xu}, {yu}>, {scale}, T>")))
    }

    /// Whether a finding on the word keeps the lint's level: the word is in `core`, or `core` holds `*`
    pub fn in_core(&self, word: &str) -> bool {
        self.core
            .iter()
            .any(|c| c == "*" || c.eq_ignore_ascii_case(word))
    }

    /// The word of the units table a doc comment's word stands for (`milliseconds` for `ms`), when that word has
    /// a type there
    pub fn doc_unit(&self, word: &str) -> Option<String> {
        let unit = lookup(&self.doc_units, word)?;
        lookup(&self.units, unit).map(|_| unit.to_owned())
    }

    /// The type of a word of the units table
    pub fn unit_type(&self, unit: &str) -> Option<&str> {
        lookup(&self.units, unit)
    }

    /// Whether the name is a conversion factor between two units, `MS_FROM_S`: no quantity of its own
    pub fn factor(&self, name: &str) -> bool {
        let ws = self.unqualified(name);
        let unit =
            |w: &str| lookup(&self.units, w).is_some() || self.untyped.iter().any(|u| u == w);
        ws.len() >= 3
            && ws[ws.len() - 2] == "from"
            && unit(&ws[ws.len() - 1])
            && unit(&ws[ws.len() - 3])
    }

    /// The word that makes a time in the name a point in time (`now_ms`, `expires_s`), when no word of a time span
    /// is in it too (`last_latency_ms`)
    pub fn point(&self, name: &str) -> Option<String> {
        let ws = words(name);
        let point = ws.iter().find(|w| self.points.contains(w))?;
        let span = ws
            .iter()
            .any(|w| !self.points.contains(w) && lookup(&self.words, w).is_some_and(is_time));
        (!span).then(|| point.clone())
    }

    /// Whether the name ends in a unit word that has no type in the table (`frame_size_px`), or counts things: it
    /// ends in the plural of a qualifier (`MAX_RATE_LIMITS`, a count of rate limits) that is no unit word
    pub fn untyped(&self, name: &str) -> bool {
        self.last(name).is_some_and(|l| self.untyped.contains(&l)) || self.counts(name)
    }

    /// Whether the name's last word is the plural of a qualifier and no unit word
    fn counts(&self, name: &str) -> bool {
        words(name).last().is_some_and(|w| {
            lookup(&self.units, w).is_none()
                && w.strip_suffix('s')
                    .is_some_and(|one| self.qualifiers.iter().any(|q| q == one))
        })
    }

    /// A quantity word anywhere in the name and its type
    pub fn quantity(&self, name: &str) -> Option<(String, &str)> {
        words(name)
            .into_iter()
            .find_map(|w| lookup(&self.words, &w).map(|t| (w, t)))
    }

    /// A word of a position or a count anywhere in the name and its type
    pub fn plain(&self, name: &str) -> Option<(String, &str)> {
        words(name)
            .into_iter()
            .find_map(|w| lookup(&self.plain, &w).map(|t| (w, t)))
    }

    /// The range a word of the name gives the stored value
    pub fn range(&self, name: &str) -> Option<(String, (i128, i128))> {
        words(name).into_iter().find_map(|w| {
            self.ranges
                .iter()
                .find(|(k, _)| *k == w)
                .map(|(_, r)| (w, *r))
        })
    }
}

/// The unit and the scale of a `Fixed<U, S, T>` in a template, the innermost one of a `Point`; of the first type
/// where the template offers two (`A or B`)
pub(crate) fn fixed_parts(template: &str) -> Option<(&str, &str)> {
    let template = alternatives(template).next()?;
    let inner = &template[template.find("Fixed<")? + "Fixed<".len()..];
    let inner = inner.trim_end_matches('>').strip_suffix(", T")?;
    let mut depth = 0;
    let comma = inner.char_indices().rev().find(|&(_, c)| {
        match c {
            '>' => depth += 1,
            '<' => depth -= 1,
            _ => {}
        }
        c == ',' && depth == 0
    })?;
    Some((&inner[..comma.0], inner[comma.0 + 1..].trim()))
}

/// The types a template offers: one, or two for an ambiguous word (`Fixed<Meter, Nano, T> or Fixed<Torque, One, T>`)
pub(crate) fn alternatives(template: &str) -> impl Iterator<Item = &str> {
    template.split(" or ").map(str::trim)
}

/// Whether a template holds a time span: a `Fixed` of seconds, minutes, hours or days
pub(crate) fn is_time(template: &str) -> bool {
    template.starts_with("Fixed<")
        && fixed_parts(template)
            .is_some_and(|(u, _)| matches!(u, "Second" | "Minute" | "Hour" | "Day"))
}

/// `exact_units`' decimal prefixes with their powers of ten
const PREFIXES: &[(&str, i32)] = &[
    ("Pico", -12),
    ("Nano", -9),
    ("Micro", -6),
    ("Milli", -3),
    ("Centi", -2),
    ("Deci", -1),
    ("One", 0),
    ("Deca", 1),
    ("Hecto", 2),
    ("Kilo", 3),
    ("Mega", 6),
    ("Giga", 9),
    ("Tera", 12),
];

/// The prefix of a quotient's scale, `One` over `Milli` is `Kilo`; `None` when no prefix names it
fn quotient<'s>(a: &'s str, b: &str) -> Option<&'s str> {
    if b == "One" {
        return Some(a);
    }
    let pow = |p: &str| PREFIXES.iter().find(|(n, _)| *n == p).map(|(_, e)| *e);
    let e = pow(a)? - pow(b)?;
    PREFIXES.iter().find(|(_, x)| *x == e).map(|(n, _)| *n)
}

fn lookup<'t>(table: &'t [(String, String)], word: &str) -> Option<&'t str> {
    table
        .iter()
        .find(|(w, _)| w == word)
        .map(|(_, t)| t.as_str())
}

/// The words of a `snake_case` or `SCREAMING_CASE` name, lowercase
pub(crate) fn words(name: &str) -> Vec<String> {
    name.trim_start_matches("r#")
        .split('_')
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// `0..=100` or `0..100`
pub(crate) fn parse_range(text: &str) -> Option<(i128, i128)> {
    let (lo, hi, incl) = if let Some((a, b)) = text.split_once("..=") {
        (a, b, true)
    } else {
        let (a, b) = text.split_once("..")?;
        (a, b, false)
    };
    let lo = parse_int(lo.trim())?;
    let hi = parse_int(hi.trim())?;
    let hi = if incl { hi } else { hi - 1 };
    (lo <= hi).then_some((lo, hi))
}

/// An integer as Rust or prose writes it: `-40`, `4_095`, `0x0FFF`
pub(crate) fn parse_int(text: &str) -> Option<i128> {
    let (neg, t) = text.strip_prefix('-').map_or((false, text), |t| (true, t));
    let t = t.replace('_', "");
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i128::from_str_radix(h, 16).ok()?
    } else {
        t.parse().ok()?
    };
    Some(if neg { -v } else { v })
}

/// The storage a suggested type takes for a plain number
pub(crate) struct Stored {
    pub storage: &'static str,
    /// Why it differs from the number's own type, as the tail of a help; empty when it does not
    pub note: String,
}

/// The storages `exact_units` implements, unsigned and then signed, narrowest first
const UNSIGNED: [&str; 4] = ["u8", "u16", "u32", "u64"];
const SIGNED: [&str; 4] = ["i8", "i16", "i32", "i64"];

/// The storage for a number of type `plain` in the type `template`, when `plain` itself is none: `exact_units` has no
/// `usize`, `isize`, `u128` or `i128`, and its `Index` and `Seq` are unsigned. A pointer-sized number in a known
/// `range` takes the narrowest storage that holds it.
pub(crate) fn stored(plain: &str, template: &str, range: Option<(i128, i128)>) -> Option<Stored> {
    let unsigned = template.starts_with("Index") || template.starts_with("Seq<");
    let pointer = matches!(plain, "usize" | "isize");
    let signed = matches!(plain, "i8" | "i16" | "i32" | "i64" | "i128" | "isize");
    let storages = if signed && !unsigned {
        SIGNED
    } else {
        UNSIGNED
    };
    let narrowest = range.filter(|_| pointer).and_then(|(lo, hi)| {
        storages
            .into_iter()
            .find(|s| storage_range(s).is_some_and(|(min, max)| min <= lo && hi <= max))
    });
    let storage = match plain {
        "usize" | "isize" | "u128" | "i128" => narrowest.unwrap_or(storages[3]),
        "i8" if unsigned => "u8",
        "i16" if unsigned => "u16",
        "i32" if unsigned => "u32",
        "i64" if unsigned => "u64",
        _ => return None,
    };
    let why = if narrowest.is_some() {
        format!("exact_units has no `{plain}` storage: `{storage}` holds the range")
    } else if pointer {
        format!(
            "exact_units has no `{plain}` storage: `{storage}` holds every `{plain}` on any target; take a narrower one where the value is known to fit"
        )
    } else if matches!(plain, "u128" | "i128") {
        format!(
            "exact_units has no `{plain}` storage: `{storage}` holds it while it stays within `{storage}`"
        )
    } else {
        format!("`Index` and `Seq` are unsigned: `{storage}` for the `{plain}`")
    };
    Some(Stored {
        storage,
        note: format!("; {why}"),
    })
}

/// The template with each `T` replaced by the storage
pub(crate) fn render(template: &str, storage: &str) -> String {
    let mut out = String::with_capacity(template.len() + storage.len());
    let b = template.as_bytes();
    for (i, c) in template.char_indices() {
        let word = |j: usize| {
            b.get(j)
                .is_some_and(|x| x.is_ascii_alphanumeric() || *x == b'_')
        };
        if c == 'T' && !word(i + 1) && (i == 0 || !word(i - 1)) {
            out.push_str(storage);
        } else {
            out.push(c);
        }
    }
    out
}

/// The type with `Range<lo, hi>` (`RangeU64` past `i64`, `RangeDec` for a float) as the bounds of its first `Fixed`, `Index` or `IndexFrom1`
pub(crate) fn with_bounds(ty: &str, range: (i128, i128), float: bool) -> String {
    let bound = if float {
        format!("RangeDec<{}, {}, 0>", range.0, range.1)
    } else if range.1 > i128::from(i64::MAX) {
        format!("RangeU64<{}, {}>", range.0, range.1)
    } else {
        format!("Range<{}, {}>", range.0, range.1)
    };
    let Some(start) = ["Fixed<", "IndexFrom1<", "Index<"]
        .iter()
        .find_map(|k| ty.find(k).map(|i| i + k.len()))
    else {
        return ty.to_owned();
    };
    let mut depth = 1;
    for (i, c) in ty[start..].char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    let at = start + i;
                    return format!("{}, {bound}{}", &ty[..at], &ty[at..]);
                }
            }
            _ => {}
        }
    }
    ty.to_owned()
}

/// The range a numeric storage holds, `None` for floats
pub(crate) fn storage_range(storage: &str) -> Option<(i128, i128)> {
    Some(match storage {
        "u8" => (0, u8::MAX.into()),
        "u16" => (0, u16::MAX.into()),
        "u32" => (0, u32::MAX.into()),
        "u64" | "usize" => (0, u64::MAX.into()),
        "i8" => (i8::MIN.into(), i8::MAX.into()),
        "i16" => (i16::MIN.into(), i16::MAX.into()),
        "i32" => (i32::MIN.into(), i32::MAX.into()),
        "i64" | "isize" => (i64::MIN.into(), i64::MAX.into()),
        _ => return None,
    })
}

/// Whether the storage is a float
pub(crate) fn is_float(storage: &str) -> bool {
    matches!(storage, "f32" | "f64")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn storages_exact_units_has_not_are_mapped() {
        let fit = |plain, template, range| stored(plain, template, range).map(|f| f.storage);
        let q = "Fixed<Byte, One, T>";
        assert_eq!(fit("usize", q, None), Some("u64"));
        assert_eq!(fit("usize", q, Some((0, 4096))), Some("u16"));
        assert_eq!(fit("isize", q, Some((-5, 5))), Some("i8"));
        assert_eq!(fit("u128", q, None), Some("u64"));
        assert_eq!(fit("i128", q, None), Some("i64"));
        assert_eq!(fit("isize", "Index<Of, T>", None), Some("u64"));
        assert_eq!(fit("i32", "Seq<Of, T>", None), Some("u32"));
        assert_eq!(fit("i32", q, None), None);
        assert_eq!(fit("u32", "Index<Of, T>", None), None);
    }

    #[test]
    fn bounds_past_i64_take_range_u64() {
        assert_eq!(
            with_bounds("Fixed<Byte, One, u64>", (1, u64::MAX.into()), false),
            "Fixed<Byte, One, u64, RangeU64<1, 18446744073709551615>>"
        );
    }

    #[test]
    fn renders_storage_but_not_words_with_t() {
        assert_eq!(
            render("Fixed<Per<Turn, Minute>, One, T>", "u16"),
            "Fixed<Per<Turn, Minute>, One, u16>"
        );
    }

    #[test]
    fn bounds_go_into_the_first_fixed() {
        assert_eq!(
            with_bounds(
                "Point<Celsius, Fixed<Kelvin, Centi, i16>>",
                (-4000, 12500),
                false
            ),
            "Point<Celsius, Fixed<Kelvin, Centi, i16, Range<-4000, 12500>>>"
        );
        assert_eq!(
            with_bounds("Index<Of, u8>", (0, 7), false),
            "Index<Of, u8, Range<0, 7>>"
        );
    }

    /// The tables of the tests here, with words for doc comments
    pub(crate) fn tables_with_docs() -> Tables {
        Tables {
            units: pairs(&[
                "s=Fixed<Second, One, T>".to_owned(),
                "ms=Fixed<Second, Milli, T>".to_owned(),
                "mv=Fixed<Volt, Milli, T>".to_owned(),
                "bytes=Fixed<Byte, One, T>".to_owned(),
            ]),
            doc_units: pairs(&[
                "ms=ms".to_owned(),
                "milliseconds=ms".to_owned(),
                "seconds=s".to_owned(),
                "mv=mv".to_owned(),
                "bytes=bytes".to_owned(),
                "retry=retries".to_owned(),
            ]),
            ..tables()
        }
    }

    fn tables() -> Tables {
        let list =
            |v: &[&str]| sl_core::ParamValue::StrList(v.iter().map(|x| (*x).to_owned()).collect());
        let params = |kv: &[(&str, &[&str])]| {
            Params(kv.iter().map(|(k, v)| ((*k).to_owned(), list(v))).collect())
        };
        Tables::new(
            &params(&[
                (
                    "units",
                    &[
                        "s=Fixed<Second, One, T>",
                        "ms=Fixed<Second, Milli, T>",
                        "bytes=Fixed<Byte, One, T>",
                    ],
                ),
                (
                    "words",
                    &[
                        "latency=Fixed<Second, P, T>",
                        "deadline=Fixed<Second, P, T>",
                        "rate=Fixed<Hertz, P, T>",
                    ],
                ),
                ("qualifiers", &["max", "limit"]),
                ("untyped-units", &["ticks"]),
                ("points", &["now", "deadline"]),
                ("core", &["ms", "Latency"]),
                ("doc-units", &[]),
            ]),
            &params(&[("words", &[]), ("durations", &[])]),
            &params(&[("ranges", &[]), ("unbounded", &[])]),
        )
    }

    #[test]
    fn a_rate_takes_the_quotient_of_its_units() {
        let t = tables();
        assert_eq!(
            t.unit("tx_bytes_per_ms_max"),
            Some((
                "bytes_per_ms".to_owned(),
                "Fixed<Per<Byte, Second>, Kilo, T>".to_owned()
            ))
        );
        assert_eq!(
            t.unit("frames_per_s"),
            Some((
                "frames_per_s".to_owned(),
                "Fixed<Per<Of, Second>, One, T>".to_owned()
            ))
        );
        assert_eq!(
            t.unit("timeout_ms"),
            Some(("ms".to_owned(), "Fixed<Second, Milli, T>".to_owned()))
        );
    }

    #[test]
    fn two_types_for_an_ambiguous_word() {
        let t = "Fixed<Meter, Nano, T> or Fixed<Torque, One, T>";
        assert_eq!(
            alternatives(t).collect::<Vec<_>>(),
            ["Fixed<Meter, Nano, T>", "Fixed<Torque, One, T>"]
        );
        assert_eq!(fixed_parts(t), Some(("Meter", "Nano")));
    }

    #[test]
    fn a_plural_qualifier_counts_things() {
        let t = tables();
        assert!(t.untyped("MAX_RATE_LIMITS"));
        assert!(t.quantity("MAX_RATE_LIMITS").is_some());
        assert!(!t.untyped("rate_limit"));
        assert!(!t.untyped("rate_max"));
    }

    #[test]
    fn a_doc_word_counts_only_with_a_type() {
        let t = tables_with_docs();
        assert_eq!(t.doc_unit("milliseconds"), Some("ms".to_owned()));
        assert_eq!(t.doc_unit("retry"), None);
        assert_eq!(t.doc_unit("ms"), Some("ms".to_owned()));
    }

    #[test]
    fn only_core_words_keep_the_level() {
        let t = tables();
        assert!(t.in_core("ms"));
        assert!(t.in_core("latency"));
        assert!(!t.in_core("bytes"));
        let all = Tables {
            core: vec!["*".to_owned()],
            ..tables()
        };
        assert!(all.in_core("bytes"));
    }

    #[test]
    fn a_conversion_factor_is_two_units_around_from() {
        let t = tables();
        assert!(t.factor("MS_FROM_S"));
        assert!(t.factor("ticks_from_ms"));
        assert!(!t.factor("bytes_from_host"));
    }

    #[test]
    fn a_point_word_without_a_span_word_makes_a_point() {
        let t = tables();
        assert_eq!(t.point("now_ms"), Some("now".to_owned()));
        assert_eq!(t.point("deadline"), Some("deadline".to_owned()));
        assert_eq!(t.point("now_latency_ms"), None);
        assert_eq!(t.point("timeout_ms"), None);
    }

    #[test]
    fn fixed_parts_reads_compound_units_and_points() {
        assert_eq!(
            fixed_parts("Fixed<Per<Turn, Minute>, One, T>"),
            Some(("Per<Turn, Minute>", "One"))
        );
        assert_eq!(
            fixed_parts("Point<Celsius, Fixed<Kelvin, Milli, T>>"),
            Some(("Kelvin", "Milli"))
        );
        assert_eq!(
            fixed_parts("Fixed<Second, Rational<1, TICK_HZ>, T>"),
            Some(("Second", "Rational<1, TICK_HZ>"))
        );
        assert_eq!(fixed_parts("Q15"), None);
    }

    #[test]
    fn quotients_of_prefixes() {
        assert_eq!(quotient("One", "Milli"), Some("Kilo"));
        assert_eq!(quotient("Kibi", "One"), Some("Kibi"));
        assert_eq!(quotient("Milli", "Milli"), Some("One"));
        assert_eq!(quotient("Kibi", "Milli"), None);
    }

    #[test]
    fn ranges_parse_inclusive_and_exclusive() {
        assert_eq!(parse_range("0..=100"), Some((0, 100)));
        assert_eq!(parse_range("0..8"), Some((0, 7)));
        assert_eq!(parse_range("-40..=0x7F"), Some((-40, 127)));
    }
}
