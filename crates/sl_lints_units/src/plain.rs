//! Which expressions hold a plain number, as far as the syntax shows: literals, casts, the number methods of
//! `Duration`, a number type's own functions and methods, the way out of a typed value, and locals already shown
//! plain. An expression of unknown type is never plain: a syn lint has no types.

use crate::items::{NUMERIC, numeric};
use std::collections::BTreeMap;
use syn::{BinOp, Expr, Lit};

/// A plain number, with its type when the syntax names it
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plain(pub Option<String>);

impl Plain {
    /// The type in a message: `u32`, or `number` when the syntax does not name it
    pub fn shown(&self) -> &str {
        self.0.as_deref().unwrap_or("number")
    }

    /// The storage in a suggested type: `u32`, or `T` for the number's own type
    pub fn storage(&self) -> &str {
        self.0.as_deref().unwrap_or("T")
    }
}

/// Methods of `Duration` (and of the `Instant`s of embedded runtimes) that give its length as a number
const LENGTHS: &[(&str, &str)] = &[
    ("as_secs", "u64"),
    ("as_millis", "u128"),
    ("as_micros", "u128"),
    ("as_nanos", "u128"),
    ("as_secs_f32", "f32"),
    ("as_secs_f64", "f64"),
    ("subsec_millis", "u32"),
    ("subsec_micros", "u32"),
    ("subsec_nanos", "u32"),
];

/// Methods that give a `usize` whatever they are called on
const SIZES: &[&str] = &["len", "count"];

/// Methods of a number that give a number of the same type
const SAME: &[&str] = &[
    "min",
    "max",
    "clamp",
    "abs",
    "abs_diff",
    "pow",
    "powi",
    "powf",
    "sqrt",
    "round",
    "floor",
    "ceil",
    "trunc",
    "signum",
    "div_ceil",
    "div_euclid",
    "rem_euclid",
    "clone",
    "unwrap",
    "expect",
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "ok",
];

/// Prefixes of a number's methods that give a number of the same type, or an `Option` of it
const SAME_PREFIXES: &[&str] = &["saturating_", "wrapping_", "checked_"];

/// The plain numbers a function body has shown so far, by local name
pub(crate) struct Scope<'a> {
    known: BTreeMap<String, Plain>,
    /// Methods without arguments that take the plain number out of a typed value
    escapes: &'a [String],
    /// Whether the crate uses `exact_units`, so a bare `.get()` is likely its way out of a typed value
    has_dep: bool,
}

/// The primitive number type a type names: `u32`, `&f64`; not an `Option` or a collection
pub(crate) fn primitive(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(p)
            if p.path.segments.len() == 1
                && p.path.segments.iter().all(|s| s.arguments.is_empty()) =>
        {
            numeric(ty)
        }
        syn::Type::Reference(r) => primitive(&r.elem),
        syn::Type::Paren(p) => primitive(&p.elem),
        _ => None,
    }
}

/// The number type a path segment names: `u32` in `u32::MAX`
fn number_type(seg: &syn::PathSegment) -> Option<String> {
    NUMERIC
        .iter()
        .find(|n| seg.ident == n)
        .map(|n| (*n).to_owned())
}

/// The literal's value: `1_000`, `1e3` and `1000.0` are one value
pub(crate) fn value(e: &Expr) -> Option<f64> {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Int(i) => i.base10_digits().parse().ok(),
            Lit::Float(f) => f.base10_digits().parse().ok(),
            _ => None,
        },
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => value(&u.expr).map(|v| -v),
        Expr::Paren(p) => value(&p.expr),
        Expr::Group(g) => value(&g.expr),
        _ => None,
    }
}

/// Whether two values are the same number, bit for bit: both come from decimal literals
pub(crate) fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

/// The literal's type when it says one (`500u32`), else the default integer or float
fn literal_type(e: &Expr) -> Option<String> {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Int(i) if i.suffix().is_empty() => Some("i32".to_owned()),
            Lit::Int(i) => Some(i.suffix().to_owned()),
            Lit::Float(f) if f.suffix().is_empty() => Some("f64".to_owned()),
            Lit::Float(f) => Some(f.suffix().to_owned()),
            _ => None,
        },
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => literal_type(&u.expr),
        Expr::Paren(p) => literal_type(&p.expr),
        Expr::Group(g) => literal_type(&g.expr),
        _ => None,
    }
}

impl<'a> Scope<'a> {
    pub fn new(escapes: &'a [String], has_dep: bool) -> Self {
        Self {
            known: BTreeMap::new(),
            escapes,
            has_dep,
        }
    }

    /// A new function body: what the outer one showed does not hold in it
    pub fn enter(&mut self) -> BTreeMap<String, Plain> {
        std::mem::take(&mut self.known)
    }

    /// The plain numbers so far, to restore when a block or closure ends
    pub fn snapshot(&self) -> BTreeMap<String, Plain> {
        self.known.clone()
    }

    /// Back to the outer function body, block or closure
    pub fn leave(&mut self, outer: BTreeMap<String, Plain>) {
        self.known = outer;
    }

    /// A binding: plain when its value is, else it shadows any plain local of that name
    pub fn bind(&mut self, name: &str, plain: Option<Plain>) {
        match plain {
            Some(p) => self.known.insert(name.to_owned(), p),
            None => self.known.remove(name),
        };
    }

    /// The function's parameters of a primitive number type
    pub fn params(&mut self, sig: &syn::Signature) {
        for a in &sig.inputs {
            if let syn::FnArg::Typed(t) = a
                && let syn::Pat::Ident(p) = &*t.pat
            {
                self.bind(
                    &p.ident.to_string(),
                    primitive(&t.ty).map(|s| Plain(Some(s))),
                );
            }
        }
    }

    /// The expression's plain number, if the syntax shows it is one
    pub fn plain(&self, e: &Expr) -> Option<Plain> {
        if let Some(inner) = wrapped(e) {
            return self.plain(inner);
        }
        match e {
            Expr::Lit(_) => literal_type(e).map(|t| Plain(Some(t))),
            Expr::Cast(c) => primitive(&c.ty).map(|t| Plain(Some(t))),
            Expr::Path(p) if p.qself.is_none() => self.path(&p.path),
            Expr::Binary(b) => self.binary(b),
            Expr::MethodCall(m) => self.method(m),
            Expr::Call(c) => match &*c.func {
                Expr::Path(p) if p.path.segments.len() == 2 => {
                    number_type(&p.path.segments[0]).map(|t| Plain(Some(t)))
                }
                _ => None,
            },
            Expr::If(i) => self.branches(i),
            Expr::Block(b) => self.plain(tail(&b.block)?),
            _ => None,
        }
    }

    /// An `if` with an `else` whose branches both end in a plain number
    fn branches(&self, i: &syn::ExprIf) -> Option<Plain> {
        let (_, other) = i.else_branch.as_ref()?;
        let then = self.plain(tail(&i.then_branch)?)?;
        self.plain(other).map(|_| then)
    }

    /// A local shown plain, or a number type's constant (`u32::MAX`)
    fn path(&self, p: &syn::Path) -> Option<Plain> {
        match p.segments.len() {
            1 => p
                .get_ident()
                .and_then(|i| self.known.get(&i.to_string()).cloned()),
            2 => number_type(&p.segments[0]).map(|t| Plain(Some(t))),
            _ => None,
        }
    }

    /// Arithmetic on a plain number gives that number's type. A bare literal does not decide it: a typed value
    /// times `2` stays typed. A shift has the type of its left side.
    fn binary(&self, b: &syn::ExprBinary) -> Option<Plain> {
        match b.op {
            BinOp::Shl(_) | BinOp::Shr(_) => return self.plain(&b.left),
            BinOp::Add(_)
            | BinOp::Sub(_)
            | BinOp::Mul(_)
            | BinOp::Div(_)
            | BinOp::Rem(_)
            | BinOp::BitAnd(_)
            | BinOp::BitOr(_)
            | BinOp::BitXor(_) => {}
            _ => return None,
        }
        let deciding = |e: &Expr| self.plain(e).filter(|_| value(e).is_none());
        match (self.plain(&b.left), self.plain(&b.right)) {
            (Some(l), Some(r)) => Some(if value(&b.left).is_some() { r } else { l }),
            _ => deciding(&b.left).or_else(|| deciding(&b.right)),
        }
    }

    fn method(&self, m: &syn::ExprMethodCall) -> Option<Plain> {
        let name = m.method.to_string();
        if let Some((_, t)) = LENGTHS.iter().find(|(n, _)| *n == name) {
            return Some(Plain(Some((*t).to_owned())));
        }
        if SIZES.contains(&name.as_str()) && m.args.is_empty() {
            return Some(Plain(Some("usize".to_owned())));
        }
        if name == "parse"
            && let Some(t) = &m.turbofish
            && let Some(syn::GenericArgument::Type(ty)) = t.args.first()
        {
            return primitive(ty).map(|t| Plain(Some(t)));
        }
        if self.has_dep && m.args.is_empty() && self.escapes.contains(&name) {
            return Some(Plain(None));
        }
        let same =
            SAME.contains(&name.as_str()) || SAME_PREFIXES.iter().any(|p| name.starts_with(p));
        if same {
            return self.plain(&m.receiver);
        }
        None
    }
}

/// The expression inside a negation, parentheses or a `?`: it has the same number type
fn wrapped(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => Some(&u.expr),
        Expr::Paren(p) => Some(&p.expr),
        Expr::Group(g) => Some(&g.expr),
        Expr::Try(t) => Some(&t.expr),
        _ => None,
    }
}

/// The value a block ends in
fn tail(b: &syn::Block) -> Option<&Expr> {
    match b.stmts.last()? {
        syn::Stmt::Expr(e, None) => Some(e),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(src: &str) -> Option<String> {
        let escapes = vec!["get".to_owned()];
        let mut s = Scope::new(&escapes, true);
        s.bind("n", Some(Plain(Some("u16".to_owned()))));
        let e: Expr = syn::parse_str(src).expect("an expression");
        s.plain(&e).map(|p| p.shown().to_owned())
    }

    #[test]
    fn plain_values() {
        for (src, ty) in [
            ("500", "i32"),
            ("500u64", "u64"),
            ("-1.5", "f64"),
            ("x as u32", "u32"),
            ("t.elapsed().as_millis()", "u128"),
            ("buf.len()", "usize"),
            ("s.parse::<u32>()?", "u32"),
            ("s.parse::<u32>().ok()?", "u32"),
            ("u32::from_le_bytes(b)", "u32"),
            ("u64::MAX", "u64"),
            ("n * 1000", "u16"),
            ("2 * (x as u8)", "u8"),
            ("(10 * 1_000_000u64).div_ceil(b)", "u64"),
            ("n.saturating_sub(1)", "u16"),
            ("lease.get()", "number"),
            ("if a { 1 } else { 2 }", "i32"),
            ("1 << n", "i32"),
        ] {
            assert_eq!(plain(src).as_deref(), Some(ty), "{src}");
        }
    }

    #[test]
    fn unknown_values() {
        for src in [
            "x",
            "cfg.timeout_ms",
            "delay * 2",
            "2 * delay",
            "x.into()",
            "foo(1)",
            "m.unwrap_or(5)",
            "s.parse()",
            "Millis(500)",
            "if a { 1 } else { x }",
            "a < 3",
        ] {
            assert_eq!(plain(src), None, "{src}");
        }
    }

    #[test]
    fn values_compare_by_number() {
        let v = |s: &str| value(&syn::parse_str(s).expect("an expression"));
        for (a, b) in [
            ("1e3", "1_000"),
            ("1000.0", "1000"),
            ("0.001", "1e-3"),
            ("1e6", "1000000"),
        ] {
            assert!(same(v(a).expect(a), v(b).expect(b)), "{a} and {b}");
        }
    }
}
