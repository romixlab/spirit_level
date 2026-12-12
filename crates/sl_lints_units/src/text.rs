//! Numbers in text: a placeholder of a format string with a unit after it (`"{} ms"`), and a function that parses
//! a number next to a unit by hand (`s.strip_suffix("ms")` before a `.parse()`).

use crate::evidence::name_of;
use crate::{Found, TEXT};
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use sl_analysis::syntax::range;
use sl_core::{Confidence, Params};
use std::collections::BTreeMap;
use syn::visit::Visit;
use syn::{Expr, Lit, LitStr};

/// Time units, for which the help names `core::time::Duration`
const TIME: &[&str] = &[
    "ns", "nanos", "µs", "μs", "us", "micros", "ms", "millis", "s", "sec", "secs", "second",
    "seconds", "min", "mins", "minute", "minutes", "h", "hr", "hrs", "hour", "hours", "day",
    "days",
];

/// String methods whose argument, a unit, is cut off or tested before the number is parsed
const CUTS: &[&str] = &[
    "strip_suffix",
    "trim_end_matches",
    "ends_with",
    "split_once",
    "rsplit_once",
];

/// Calls that read a number from text
const PARSES: &[&str] = &["parse", "from_str", "from_str_radix"];

/// Longest argument text kept in a finding's item
const ARG_TEXT_MAX: usize = 40;

/// The units the lint reports, and when
struct Units<'a> {
    units: &'a [String],
    percent: bool,
    glued_letters: bool,
}

impl Units<'_> {
    /// The unit a placeholder is followed by in `rest`, the text after its `}`
    fn after(&self, rest: &str) -> Option<String> {
        let (spaced, r) = match rest.strip_prefix([' ', '\u{a0}']) {
            Some(r) => (true, r),
            None => (false, rest),
        };
        let word: String = r.chars().take_while(|c| is_unit_char(*c)).collect();
        let unit = word.split('/').next().unwrap_or_default();
        if unit == "%" {
            return self.percent.then(|| unit.to_owned());
        }
        if !self.units.iter().any(|u| u == unit) {
            return None;
        }
        let one_letter = unit.chars().count() == 1 && unit.chars().all(char::is_alphabetic);
        (spaced || !one_letter || self.glued_letters).then(|| unit.to_owned())
    }

    /// Whether a string literal of a parsing function is a unit: `"ms"`, `" ms"`
    fn is_unit(&self, lit: &str) -> bool {
        let t = lit.trim();
        if t == "%" {
            return self.percent;
        }
        !t.is_empty() && self.units.iter().any(|u| u == t)
    }
}

fn is_unit_char(c: char) -> bool {
    c.is_alphabetic() || "µμ°Ω%‰/²³".contains(c)
}

/// One placeholder of a format string: what it prints and the unit after it
struct Hole {
    arg: Arg,
    unit: String,
}

/// The value a placeholder prints
enum Arg {
    /// The n-th argument after the format string
    Position(usize),
    /// An argument by name, given after the format string or captured from the scope
    Named(String),
}

/// The placeholders of a format string that a unit follows, in order
fn holes(fmt: &str, units: &Units<'_>) -> Vec<Hole> {
    let mut out = Vec::new();
    let mut next = 0usize;
    let mut rest = fmt;
    while let Some(i) = rest.find(['{', '}']) {
        let tail = &rest[i..];
        if let Some(r) = tail
            .strip_prefix("{{")
            .or_else(|| tail.strip_prefix("}}"))
            .or_else(|| tail.strip_prefix('}'))
        {
            rest = r;
            continue;
        }
        let Some(end) = tail.find('}') else {
            break;
        };
        let spec = &tail[1..end];
        rest = &tail[end + 1..];
        let arg = arg_of(spec, &mut next);
        if let Some(unit) = units.after(rest) {
            out.push(Hole { arg, unit });
        }
    }
    out
}

/// The argument of a placeholder's spec (`""`, `"0"`, `"name:.2"`, `":.*"`, `"=u32"`), counting implicit positions
fn arg_of(spec: &str, next: &mut usize) -> Arg {
    let (name, format) = spec.split_at(spec.find([':', '=']).unwrap_or(spec.len()));
    if format.contains(".*") {
        *next += 1;
    }
    let name = name.trim();
    if name.is_empty() {
        *next += 1;
        Arg::Position(*next - 1)
    } else if let Ok(n) = name.parse() {
        Arg::Position(n)
    } else {
        Arg::Named(name.to_owned())
    }
}

/// The parts of a macro's arguments that a format string takes
struct FormatCall {
    fmt: LitStr,
    positional: Vec<Expr>,
    named: BTreeMap<String, Expr>,
}

/// The top-level, comma-separated pieces of a macro's tokens
fn pieces(tokens: TokenStream) -> Vec<Vec<TokenTree>> {
    let mut out = vec![Vec::new()];
    for t in tokens {
        match &t {
            TokenTree::Punct(p) if p.as_char() == ',' => out.push(Vec::new()),
            _ => out.last_mut().expect("out starts with one piece").push(t),
        }
    }
    out
}

/// The format string of a macro and the arguments after it: the first piece that is a lone string literal
fn format_call(tokens: TokenStream) -> Option<FormatCall> {
    let pieces = pieces(tokens);
    let at = pieces.iter().position(|p| {
        matches!(p.as_slice(), [TokenTree::Literal(_)])
            && syn::parse2::<LitStr>(p.iter().cloned().collect()).is_ok()
    })?;
    let fmt: LitStr = syn::parse2(pieces[at].iter().cloned().collect()).ok()?;
    let mut call = FormatCall {
        fmt,
        positional: Vec::new(),
        named: BTreeMap::new(),
    };
    for p in &pieces[at + 1..] {
        match p.as_slice() {
            [] => {}
            [TokenTree::Ident(name), TokenTree::Punct(eq), rest @ ..]
                if eq.as_char() == '=' && !rest.is_empty() =>
            {
                if let Ok(e) = syn::parse2::<Expr>(rest.iter().cloned().collect()) {
                    call.named.insert(name.to_string(), e);
                }
            }
            _ => {
                if let Ok(e) = syn::parse2::<Expr>(p.iter().cloned().collect()) {
                    call.positional.push(e);
                }
            }
        }
    }
    Some(call)
}

/// How a finding names the value printed: its name, else its text cut short
fn arg_text(e: &Expr) -> String {
    name_of(e).unwrap_or_else(|| {
        let t: String = e
            .to_token_stream()
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        match t.char_indices().nth(ARG_TEXT_MAX) {
            Some((i, _)) => format!("{}..", &t[..i]),
            None => t,
        }
    })
}

fn is_time(unit: &str) -> bool {
    TIME.contains(&unit)
}

fn print_help(unit: &str) -> String {
    let time = if is_time(unit) {
        "; for time `core::time::Duration` needs no dependency and writes its unit with `{:?}`"
    } else {
        ""
    };
    format!(
        "print a typed value, which writes its own unit: an exact_units `Fixed` prints `1500 µs` with `{{}}` and `0.0015 s` with `{{:#}}`{time}. Text a program reads back takes `exact_units::serde::with_unit`"
    )
}

fn parse_help(units: &[String]) -> String {
    let time = if units.iter().any(|u| is_time(u)) {
        "; a time without exact_units goes into `core::time::Duration` in one place"
    } else {
        ""
    };
    format!(
        "read the number with its unit as `exact_units::Exact<U>` (`FromStr`: `1.5 ms`, `24 MHz`, any metric prefix) and convert it into the field's `Fixed`; a serde field takes `exact_units::serde::with_unit`{time}"
    )
}

/// The unit literals and number parses of one function body, without nested items
#[derive(Default)]
struct Body {
    parses: bool,
    /// The first unit literal, where the finding points
    first: Option<LitStr>,
    /// The units matched, each once, in order
    units: Vec<String>,
}

struct BodyScan<'u, 'a> {
    units: &'u Units<'a>,
    body: Body,
}

impl BodyScan<'_, '_> {
    fn unit_lit(&mut self, e: &Expr) {
        if let Expr::Lit(l) = e
            && let Lit::Str(s) = &l.lit
        {
            self.unit_str(s);
        }
    }

    fn unit_str(&mut self, s: &LitStr) {
        let v = s.value();
        if self.units.is_unit(&v) {
            let u = v.trim().to_owned();
            if !self.body.units.contains(&u) {
                self.body.units.push(u);
            }
            self.body.first.get_or_insert_with(|| s.clone());
        }
    }
}

impl<'ast> Visit<'ast> for BodyScan<'_, '_> {
    fn visit_item(&mut self, _: &'ast syn::Item) {}

    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        let name = m.method.to_string();
        if PARSES.contains(&name.as_str()) {
            self.body.parses = true;
        }
        if CUTS.contains(&name.as_str())
            && let Some(a) = m.args.first()
        {
            self.unit_lit(a);
        }
        syn::visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_path(&mut self, p: &'ast syn::ExprPath) {
        if p.path
            .segments
            .last()
            .is_some_and(|s| PARSES.iter().any(|x| s.ident == x))
        {
            self.body.parses = true;
        }
        syn::visit::visit_expr_path(self, p);
    }

    fn visit_expr_binary(&mut self, b: &'ast syn::ExprBinary) {
        if matches!(b.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_)) {
            self.unit_lit(&b.left);
            self.unit_lit(&b.right);
        }
        syn::visit::visit_expr_binary(self, b);
    }

    fn visit_pat(&mut self, p: &'ast syn::Pat) {
        if let syn::Pat::Lit(l) = p
            && let Lit::Str(s) = &l.lit
        {
            self.unit_str(s);
        }
        syn::visit::visit_pat(self, p);
    }
}

pub(crate) struct Text<'a> {
    units: Units<'a>,
    owner: Vec<String>,
    /// Findings so far by item, so a repeated one gets a number
    seen: BTreeMap<String, usize>,
    pub found: Vec<Found>,
}

impl<'a> Text<'a> {
    pub fn new(params: &'a Params) -> Self {
        Self {
            units: Units {
                units: params.list("units"),
                percent: params.bool("percent"),
                glued_letters: params.bool("glued-letters"),
            },
            owner: Vec::new(),
            seen: BTreeMap::new(),
            found: Vec::new(),
        }
    }

    fn item(&mut self, what: &str) -> String {
        let mut s = self.owner.join("::");
        if !s.is_empty() {
            s.push_str("::");
        }
        s.push_str(what);
        let n = self.seen.entry(s.clone()).or_default();
        *n += 1;
        if *n > 1 {
            s = format!("{s}#{n}");
        }
        s
    }

    fn push(&mut self, at: &LitStr, what: &str, message: String, help: String) {
        let item = self.item(what);
        self.found.push(Found {
            lint: TEXT,
            range: range(at),
            item,
            message,
            help,
            confidence: Confidence::Estimate,
            capped: false,
        });
    }

    fn format_string(&mut self, call: &FormatCall) {
        for h in holes(&call.fmt.value(), &self.units) {
            let value = match &h.arg {
                Arg::Position(n) => call.positional.get(*n).map(arg_text),
                Arg::Named(n) => Some(call.named.get(n).map_or_else(|| n.clone(), arg_text)),
            }
            .unwrap_or_else(|| "a value".to_owned());
            self.push(
                &call.fmt,
                &format!("{value} {}", h.unit),
                format!(
                    "`{value}` is printed as a plain number before `{}`: read as an untyped quantity, since a typed value prints its own unit",
                    h.unit
                ),
                print_help(&h.unit),
            );
        }
    }

    fn function(&mut self, name: &syn::Ident, block: &syn::Block) {
        self.owner.push(name.to_string());
        let mut scan = BodyScan {
            units: &self.units,
            body: Body::default(),
        };
        scan.visit_block(block);
        let body = scan.body;
        if body.parses
            && let Some(at) = &body.first
        {
            let noun = if body.units.len() > 1 {
                "units"
            } else {
                "unit"
            };
            let list = body
                .units
                .iter()
                .map(|u| format!("`{u}`"))
                .collect::<Vec<_>>()
                .join(", ");
            self.push(
                at,
                "parse",
                format!(
                    "`{name}` parses a number beside the {noun} {list} by hand: read as a parser of untyped quantities, since it both parses and matches unit text"
                ),
                parse_help(&body.units),
            );
        }
        self.visit_block(block);
        self.owner.pop();
    }
}

/// The type an impl block is for, by its last path segment
fn self_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Text<'_> {
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.function(&f.sig.ident, &f.block);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.function(&f.sig.ident, &f.block);
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if let Some(b) = &f.default {
            self.function(&f.sig.ident, b);
        }
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        let name = self_name(&i.self_ty);
        if let Some(n) = &name {
            self.owner.push(n.clone());
        }
        syn::visit::visit_item_impl(self, i);
        if name.is_some() {
            self.owner.pop();
        }
    }

    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        self.owner.push(m.ident.to_string());
        syn::visit::visit_item_mod(self, m);
        self.owner.pop();
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        let Some(call) = format_call(m.tokens.clone()) else {
            return;
        };
        self.format_string(&call);
        for e in call.positional.iter().chain(call.named.values()) {
            self.visit_expr(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units() -> Vec<String> {
        ["ms", "s", "KiB", "V", "MHz", "°C"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    }

    /// The placeholders found, with `percent` and `glued-letters` both set to `all`
    fn found(fmt: &str, all: bool) -> Vec<(String, String)> {
        let list = units();
        let u = Units {
            units: &list,
            percent: all,
            glued_letters: all,
        };
        holes(fmt, &u)
            .into_iter()
            .map(|h| {
                let a = match h.arg {
                    Arg::Position(n) => n.to_string(),
                    Arg::Named(n) => n,
                };
                (a, h.unit)
            })
            .collect()
    }

    fn pair(a: &str, u: &str) -> (String, String) {
        (a.to_owned(), u.to_owned())
    }

    #[test]
    fn placeholders_before_a_unit() {
        assert_eq!(
            found("took {} ms, {:.1} KiB", false),
            vec![pair("0", "ms"), pair("1", "KiB")]
        );
        assert_eq!(found("{v:.2} V", false), vec![pair("v", "V")]);
        assert_eq!(found("{1}ms {0}", false), vec![pair("1", "ms")]);
        assert_eq!(found("{=u32} MHz/s", false), vec![pair("0", "MHz")]);
        assert_eq!(found("{:.*} ms", false), vec![pair("1", "ms")]);
        assert_eq!(found("{}°C", false), vec![pair("0", "°C")]);
    }

    #[test]
    fn text_that_is_no_unit() {
        assert_eq!(found("{{}} ms {}", false), Vec::<(String, String)>::new());
        assert_eq!(
            found("{}'s {} items {} msg", false),
            Vec::<(String, String)>::new()
        );
        assert_eq!(found("{}s and {}%", false), Vec::<(String, String)>::new());
    }

    #[test]
    fn parameters_add_percent_and_glued_letters() {
        assert_eq!(
            found("{}s and {}%", true),
            vec![pair("0", "s"), pair("1", "%")]
        );
        assert_eq!(found("{} s", false), vec![pair("0", "s")]);
    }

    #[test]
    fn format_call_finds_the_string_after_a_writer() {
        let call = format_call(quote::quote!(f, "{} ms {n}", self.t, n = x as u64)).unwrap();
        assert_eq!(call.fmt.value(), "{} ms {n}");
        assert_eq!(call.positional.len(), 1);
        assert_eq!(arg_text(&call.positional[0]), "t");
        assert_eq!(arg_text(&call.named["n"]), "x");
    }
}
