//! Declarations: fields, constants, statics, function parameters and results.

use crate::evidence::Evidence;
use crate::names::{Tables, fixed_parts, is_float, is_time, render, with_bounds, words};
use crate::{BOUNDS, CRATE, Found, PLAIN, QUANTITY};
use quote::ToTokens;
use sl_analysis::Context;
use sl_analysis::syntax::range;
use sl_core::Confidence;
use syn::visit::Visit;

pub(crate) const NUMERIC: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64",
];

/// The `exact_units` types that hold a unit besides its aliases
const UNIT_TYPES: &[&str] = &[
    "Fixed",
    "Point",
    "Count",
    "Index",
    "IndexFrom1",
    "Seq",
    "Q15",
    "Q31",
];

/// The first words of a function that converts to the unit its name ends in (`as_millis`, `to_secs`)
const CONVERSIONS: &[&str] = &["as", "to", "into", "from", "in"];

/// `exact_units`' aliases written out, so bounds can be added to them
const ALIASES: &[(&str, &str)] = &[
    ("Nanos", "Fixed<Second, Nano, T>"),
    ("Micros", "Fixed<Second, Micro, T>"),
    ("Millis", "Fixed<Second, Milli, T>"),
    ("Secs", "Fixed<Second, One, T>"),
    ("Minutes", "Fixed<Minute, One, T>"),
    ("Hours", "Fixed<Hour, One, T>"),
    ("Days", "Fixed<Day, One, T>"),
    ("Hz", "Fixed<Hertz, One, T>"),
    ("Bytes", "Fixed<Byte, One, T>"),
    ("Kibibytes", "Fixed<Byte, Kibi, T>"),
    ("Mebibytes", "Fixed<Byte, Mebi, T>"),
    ("Gibibytes", "Fixed<Byte, Gibi, T>"),
    ("Percent", "Fixed<Ratio, Centi, T>"),
    ("Permille", "Fixed<Ratio, Milli, T>"),
    ("Ppm", "Fixed<Ratio, Micro, T>"),
    ("Ppb", "Fixed<Ratio, Nano, T>"),
];

/// A type as people write it: `Option<Fixed<Second, Milli, u32>>`
pub(crate) fn tidy(ty: &syn::Type) -> String {
    ty.to_token_stream()
        .to_string()
        .replace(" :: ", "::")
        .replace(" <", "<")
        .replace("< ", "<")
        .replace(" >", ">")
        .replace(" ,", ",")
        .replace(" ;", ";")
        .replace("& ", "&")
        .replace("[ ", "[")
        .replace(" ]", "]")
}

/// The numeric type inside a plain number, an `Option`, a `Vec`, an array, a slice or a reference; a byte buffer
/// (`&[u8]`, `Vec<u8>`, `[u8; 4]`) holds bytes, no number
pub(crate) fn numeric(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(p) if p.qself.is_none() => {
            let seg = p.path.segments.last()?;
            if p.path.segments.len() == 1 && NUMERIC.iter().any(|n| seg.ident == n) {
                return Some(seg.ident.to_string());
            }
            if seg.ident != "Option" && seg.ident != "Vec" {
                return None;
            }
            match &seg.arguments {
                syn::PathArguments::AngleBracketed(a) if a.args.len() == 1 => {
                    match a.args.first()? {
                        syn::GenericArgument::Type(t) if seg.ident == "Vec" => element(t),
                        syn::GenericArgument::Type(t) => numeric(t),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        syn::Type::Array(a) => element(&a.elem),
        syn::Type::Slice(s) => element(&s.elem),
        syn::Type::Reference(r) => numeric(&r.elem),
        syn::Type::Paren(p) => numeric(&p.elem),
        _ => None,
    }
}

/// The numeric type of a collection's element, none for bytes
fn element(ty: &syn::Type) -> Option<String> {
    let byte = matches!(ty, syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident("u8"));
    if byte { None } else { numeric(ty) }
}

/// The text with its first whole-word `word` replaced
fn replace_first(text: &str, word: &str, with: &str) -> String {
    let b = text.as_bytes();
    let w = |j: usize| {
        b.get(j)
            .is_some_and(|x| x.is_ascii_alphanumeric() || *x == b'_')
    };
    let mut from = 0;
    while let Some(i) = text[from..].find(word).map(|i| i + from) {
        let end = i + word.len();
        if (i == 0 || !w(i - 1)) && !w(end) {
            return format!("{}{with}{}", &text[..i], &text[end..]);
        }
        from = end;
    }
    text.to_owned()
}

/// The name without the matched words (`timeout_ms` to `timeout`, `tx_bytes_per_s` to `tx`), when something is left
fn without_word(name: &str, word: &str) -> Option<String> {
    let screaming = name.chars().any(|c| c.is_ascii_uppercase());
    let mut rest = words(name);
    let drop = words(word);
    if let Some(i) = rest.windows(drop.len()).position(|w| w == drop.as_slice()) {
        rest.drain(i..i + drop.len());
    }
    (!rest.is_empty()).then(|| {
        let n = rest.join("_");
        if screaming { n.to_ascii_uppercase() } else { n }
    })
}

/// The type arguments of the last path segment
fn type_args(p: &syn::TypePath) -> Vec<&syn::Type> {
    match p.path.segments.last().map(|s| &s.arguments) {
        Some(syn::PathArguments::AngleBracketed(a)) => a
            .args
            .iter()
            .filter_map(|g| match g {
                syn::GenericArgument::Type(t) => Some(t),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// How the crate stands to `exact_units`
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// It depends on it already
    Depends,
    /// It can add the dependency
    Addable,
    /// It is published, and so cannot depend on it: `exact_units` is not on crates.io
    Published,
}

pub(crate) struct Items<'a> {
    cx: &'a Context<'a>,
    tables: &'a Tables,
    ev: &'a Evidence,
    reach: Reach,
    /// The struct, enum, impl or function the walk is in
    owner: Vec<String>,
    /// The struct or enum the walk is in derives a serde trait
    serde: bool,
    pub found: Vec<Found>,
}

/// What is being declared
struct Decl<'d> {
    what: &'static str,
    name: &'d str,
    ty: &'d syn::Type,
    attrs: &'d [syn::Attribute],
}

impl<'a> Items<'a> {
    pub fn new(cx: &'a Context<'a>, tables: &'a Tables, ev: &'a Evidence, reach: Reach) -> Self {
        Self {
            cx,
            tables,
            ev,
            reach,
            owner: Vec::new(),
            serde: false,
            found: Vec::new(),
        }
    }

    fn item(&self, name: &str) -> String {
        let mut path = self.owner.join("::");
        if !path.is_empty() {
            path.push_str("::");
        }
        path.push_str(name);
        path
    }

    fn dep_note(&self, time: bool) -> &'static str {
        if self.reach == Reach::Depends {
            ""
        } else if time {
            "; the crate needs `exact_units` as a dependency, with the feature `time`; `core::time::Duration` needs none"
        } else {
            "; the crate needs `exact_units` as a dependency, with the unit group's feature"
        }
    }

    fn decl(&mut self, d: &Decl<'_>) {
        if let Some(storage) = numeric(d.ty) {
            self.plain_number(d, &storage);
            return;
        }
        self.repeated(d);
        if let syn::Type::Path(p) = d.ty {
            self.typed(d, p);
        }
    }

    /// How a serialized field keeps the name a file or message fixes, when the Rust name changes
    fn serde_note(&self, d: &Decl<'_>) -> String {
        if d.what == "field" && self.serde {
            format!(
                ", with `#[serde(rename = \"{}\")]` where a file or message fixes the name",
                d.name
            )
        } else {
            String::new()
        }
    }

    /// Whether the type holds a unit: an `exact_units` type or a time span type, inside an `Option`, a `Vec`, an
    /// array, a slice or a reference
    fn unit_type(&self, ty: &syn::Type) -> bool {
        match ty {
            syn::Type::Path(p) if p.qself.is_none() => {
                let Some(seg) = p.path.segments.last() else {
                    return false;
                };
                let head = seg.ident.to_string();
                let args = type_args(p);
                let alias = |h: &str| self.tables.unbounded.iter().any(|u| u == h);
                match head.as_str() {
                    "Option" | "Vec" => args.first().is_some_and(|t| self.unit_type(t)),
                    h if UNIT_TYPES.contains(&h) => true,
                    h if self.tables.durations.iter().any(|d| d == h) => true,
                    // an alias takes its storage; `Bytes` alone is the bytes crate's buffer
                    h => {
                        args.len() == 1
                            && (alias(h)
                                || ["Unix", "Device"]
                                    .iter()
                                    .any(|o| h.strip_prefix(o).is_some_and(alias)))
                    }
                }
            }
            syn::Type::Array(a) => self.unit_type(&a.elem),
            syn::Type::Slice(s) => self.unit_type(&s.elem),
            syn::Type::Reference(r) => self.unit_type(&r.elem),
            syn::Type::Paren(p) => self.unit_type(&p.elem),
            _ => false,
        }
    }

    /// A value of a type that holds its unit, under a name that repeats it (`timeout_ms: Millis<u32>`); a
    /// conversion (`fn as_millis() -> Millis<u64>`) names the unit it converts to
    fn repeated(&mut self, d: &Decl<'_>) {
        let t = self.tables;
        if !self.cx.enabled(QUANTITY) || !self.unit_type(d.ty) {
            return;
        }
        let Some((word, _)) = t.unit(d.name) else {
            return;
        };
        let Some(rest) = without_word(d.name, &word) else {
            return;
        };
        if d.what == "result of" && CONVERSIONS.contains(&rest.to_ascii_lowercase().as_str()) {
            return;
        }
        self.found.push(Found {
            lint: QUANTITY,
            range: range(d.ty),
            item: self.item(d.name),
            message: format!(
                "{} `{}` is a `{}`, and its name repeats the unit `{word}`",
                d.what,
                d.name,
                tidy(d.ty)
            ),
            help: format!(
                "name it `{rest}`: the type holds the unit, and a name that repeats it is wrong once the type changes{}",
                self.serde_note(d)
            ),
            confidence: Confidence::Estimate,
            capped: !t.in_core(&word),
        });
    }

    /// A plain number: a unit word ends the name, else a word of a position or count, else a quantity word; a
    /// conversion factor (`MS_FROM_S`) is left to the bodies' lint
    fn plain_number(&mut self, d: &Decl<'_>, storage: &str) {
        let t = self.tables;
        if t.factor(d.name) {
            return;
        }
        let picked = if let Some((w, ty)) = t.unit(d.name) {
            (QUANTITY, w, ty, "unit")
        } else if let Some((w, ty)) = t.plain(d.name) {
            (PLAIN, w, ty.to_owned(), "word")
        } else if t.untyped(d.name) {
            return;
        } else if let Some((w, ty)) = t.quantity(d.name) {
            (QUANTITY, w, ty.to_owned(), "word")
        } else {
            return;
        };
        let (lint, word, template, kind) = picked;
        if !self.cx.enabled(lint) {
            return;
        }
        let time = lint == QUANTITY && is_time(&template);
        let point = if time { t.point(d.name) } else { None };
        let rename = without_word(d.name, &word)
            .filter(|_| kind == "unit")
            .map(|n| {
                format!(
                    "; the unit then lives in the type, and the name drops it: `{n}`{}",
                    self.serde_note(d)
                )
            })
            .unwrap_or_default();
        let shown = tidy(d.ty);
        let help = if time && self.reach == Reach::Published {
            let since = if point.is_some() {
                ", counted from the clock's zero"
            } else {
                ""
            };
            format!(
                "use `{}` (`core::time::Duration`){since}: a published crate cannot depend on {CRATE}, which is not on crates.io{rename}",
                replace_first(&shown, storage, "Duration")
            )
        } else if point.is_some() {
            let (unix, device) = points(&template, storage);
            format!(
                "use `{}` from {CRATE}::origins when it counts from the Unix epoch, `{}` when it counts from boot{}{rename}{}",
                replace_first(&shown, storage, &unix),
                replace_first(&shown, storage, &device),
                holes(&template),
                self.dep_note(true)
            )
        } else {
            let mut ty = render(&template, storage);
            let mut bounds = String::new();
            if let Some(r) = self.ev.range(d.name, d.attrs, storage, t) {
                ty = with_bounds(&ty, r.range, is_float(storage));
                bounds = format!(", bounded to {}..={} as {}", r.range.0, r.range.1, r.from);
            }
            format!(
                "use `{}` from {CRATE}{bounds}{}{rename}{}",
                replace_first(&shown, storage, &ty),
                holes(&ty),
                self.dep_note(time)
            )
        };
        let (holds, also) = match (&point, lint) {
            (_, PLAIN) => ("a position or a count", String::new()),
            (Some(p), _) if *p != word => ("a point in time", format!(", the word `{p}`")),
            (Some(_), _) => ("a point in time", String::new()),
            (None, _) => ("a quantity", String::new()),
        };
        self.found.push(Found {
            lint,
            range: range(d.ty),
            item: self.item(d.name),
            message: format!(
                "{} `{}` holds {holds} in a plain {storage} (the {kind} `{word}`{also})",
                d.what, d.name
            ),
            help,
            confidence: Confidence::Estimate,
            capped: lint == QUANTITY && !t.in_core(&word),
        });
    }

    /// A value of an `exact_units` type that could carry bounds; or a `Duration`, which the strict lint flags
    fn typed(&mut self, d: &Decl<'_>, p: &syn::TypePath) {
        let Some(seg) = p.path.segments.last() else {
            return;
        };
        let head = seg.ident.to_string();
        let args = type_args(p);
        if self.tables.durations.contains(&head) {
            if self.cx.enabled(PLAIN) {
                self.found.push(Found {
                    lint: PLAIN,
                    range: range(d.ty),
                    item: self.item(d.name),
                    message: format!("{} `{}` is a `{head}`, 12 or 16 bytes for a time span", d.what, d.name),
                    help: format!(
                        "use `Fixed<Second, Milli, u32>` (`Millis<u32>`, 4 bytes, 49 days) or the scale and storage the span needs, from {CRATE}{}",
                        self.dep_note(false)
                    ),
                    confidence: Confidence::Estimate,
                    capped: false,
                });
            }
            return;
        }
        if !self.cx.enabled(BOUNDS) {
            return;
        }
        let storage_of = |i: usize| args.get(i).and_then(|t| numeric(t));
        let (storage, full) = match head.as_str() {
            "Fixed" if args.len() == 3 => (storage_of(2), tidy(d.ty)),
            "Index" | "IndexFrom1" if args.len() == 2 => (storage_of(1), tidy(d.ty)),
            "Count" if args.len() == 2 => (
                storage_of(1),
                format!("Fixed<{}, One, {}>", tidy(args[0]), tidy(args[1])),
            ),
            h if args.len() == 1 && self.tables.unbounded.iter().any(|u| u == h) => {
                let s = storage_of(0);
                let tpl = ALIASES
                    .iter()
                    .find(|(a, _)| *a == h)
                    .map_or_else(|| format!("{h}<T>"), |(_, t)| (*t).to_owned());
                (s.clone(), render(&tpl, s.as_deref().unwrap_or("T")))
            }
            _ => return,
        };
        let Some(storage) = storage else { return };
        let Some(r) = self.ev.range(d.name, d.attrs, &storage, self.tables) else {
            return;
        };
        let bounded = with_bounds(&full, r.range, is_float(&storage));
        self.found.push(Found {
            lint: BOUNDS,
            range: range(d.ty),
            item: self.item(d.name),
            message: format!(
                "{} `{}` is `{}` without bounds, but stays in {}..={} by {}",
                d.what,
                d.name,
                tidy(d.ty),
                r.range.0,
                r.range.1,
                r.from
            ),
            help: format!(
                "use `{bounded}`: the type then refuses a value out of range where it is made, and the range is in the API"
            ),
            confidence: Confidence::Estimate,
            capped: false,
        });
    }
}

/// The point types of a time on the Unix epoch's clock and on a device's clock since boot: `UnixMillis<u64>` and
/// `DeviceMillis<u64>`, or a `Point` of the span where no alias names its scale (there is no `DeviceSecs`)
fn points(template: &str, storage: &str) -> (String, String) {
    let alias = match fixed_parts(template) {
        Some(("Second", "Nano")) => "Nanos",
        Some(("Second", "Micro")) => "Micros",
        Some(("Second", "Milli")) => "Millis",
        Some(("Second", "One")) => {
            return (
                format!("UnixSecs<{storage}>"),
                format!("Point<DeviceBoot, Secs<{storage}>>"),
            );
        }
        _ => {
            let span = render(template, storage);
            return (
                format!("Point<UnixEpoch, {span}>"),
                format!("Point<DeviceBoot, {span}>"),
            );
        }
    };
    (
        format!("Unix{alias}<{storage}>"),
        format!("Device{alias}<{storage}>"),
    )
}

/// What the suggested type leaves to choose
fn holes(ty: &str) -> String {
    let mut h = Vec::new();
    let has = |w: &str| replace_first(ty, w, "\u{0}") != ty;
    if has("P") {
        h.push("P is the scale: One, Milli, Micro or a Rational");
    }
    if has("Of") {
        h.push("Of is what is counted, a unit of the crate made with `counted!`");
    }
    if has("TICK_HZ") {
        h.push("TICK_HZ is the timer's rate");
    }
    if h.is_empty() {
        String::new()
    } else {
        format!("; {}", h.join("; "))
    }
}

/// Whether the attributes derive `Serialize` or `Deserialize`
fn derives_serde(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("derive") && {
            let t = a.meta.to_token_stream().to_string();
            t.contains("Serialize") || t.contains("Deserialize")
        }
    })
}

fn is_ffi(attrs: &[syn::Attribute], abi: Option<&syn::Abi>) -> bool {
    abi.is_some()
        || attrs
            .iter()
            .any(|a| a.path().is_ident("no_mangle") || a.path().is_ident("unsafe"))
}

impl<'ast> Visit<'ast> for Items<'_> {
    fn visit_item_struct(&mut self, s: &'ast syn::ItemStruct) {
        self.owner.push(s.ident.to_string());
        let outer = std::mem::replace(&mut self.serde, derives_serde(&s.attrs));
        for (i, f) in s.fields.iter().enumerate() {
            let name = f
                .ident
                .as_ref()
                .map_or_else(|| i.to_string(), ToString::to_string);
            self.decl(&Decl {
                what: "field",
                name: &name,
                ty: &f.ty,
                attrs: &f.attrs,
            });
        }
        syn::visit::visit_item_struct(self, s);
        self.serde = outer;
        self.owner.pop();
    }

    fn visit_item_enum(&mut self, e: &'ast syn::ItemEnum) {
        let outer = std::mem::replace(&mut self.serde, derives_serde(&e.attrs));
        for v in &e.variants {
            self.owner.push(format!("{}::{}", e.ident, v.ident));
            for f in v.fields.iter().filter(|f| f.ident.is_some()) {
                let name = f
                    .ident
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                self.decl(&Decl {
                    what: "field",
                    name: &name,
                    ty: &f.ty,
                    attrs: &f.attrs,
                });
            }
            self.owner.pop();
        }
        self.serde = outer;
        syn::visit::visit_item_enum(self, e);
    }

    fn visit_item_const(&mut self, c: &'ast syn::ItemConst) {
        let name = c.ident.to_string();
        self.decl(&Decl {
            what: "constant",
            name: &name,
            ty: &c.ty,
            attrs: &c.attrs,
        });
        syn::visit::visit_item_const(self, c);
    }

    fn visit_item_static(&mut self, s: &'ast syn::ItemStatic) {
        let name = s.ident.to_string();
        self.decl(&Decl {
            what: "static",
            name: &name,
            ty: &s.ty,
            attrs: &s.attrs,
        });
        syn::visit::visit_item_static(self, s);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        // a trait's signatures are the trait's to change
        if i.trait_.is_some() {
            return;
        }
        self.owner.push(sl_analysis::syntax::type_name(&i.self_ty));
        syn::visit::visit_item_impl(self, i);
        self.owner.pop();
    }

    fn visit_impl_item_const(&mut self, c: &'ast syn::ImplItemConst) {
        let name = c.ident.to_string();
        self.decl(&Decl {
            what: "constant",
            name: &name,
            ty: &c.ty,
            attrs: &c.attrs,
        });
        syn::visit::visit_impl_item_const(self, c);
    }

    fn visit_item_foreign_mod(&mut self, _: &'ast syn::ItemForeignMod) {}

    fn visit_signature(&mut self, s: &'ast syn::Signature) {
        if s.abi.is_some() {
            return;
        }
        let fname = s.ident.to_string();
        self.owner.push(fname.clone());
        for a in &s.inputs {
            if let syn::FnArg::Typed(t) = a
                && let syn::Pat::Ident(p) = &*t.pat
            {
                let name = p.ident.to_string();
                self.decl(&Decl {
                    what: "parameter",
                    name: &name,
                    ty: &t.ty,
                    attrs: &t.attrs,
                });
            }
        }
        self.owner.pop();
        if let syn::ReturnType::Type(_, ty) = &s.output {
            self.decl(&Decl {
                what: "result of",
                name: &fname,
                ty,
                attrs: &[],
            });
        }
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if is_ffi(&f.attrs, f.sig.abi.as_ref()) {
            return;
        }
        syn::visit::visit_item_fn(self, f);
    }
}
