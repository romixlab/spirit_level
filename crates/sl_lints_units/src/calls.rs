//! Numbers the crate hands to `Duration::from_secs` and its siblings: the call says the unit their names leave out.

use std::collections::BTreeMap;
use syn::visit::Visit;

/// The constructors of `Duration` from a number, with the word of the units table each reads its number in
const FROM: &[(&str, &str)] = &[
    ("from_secs", "secs"),
    ("from_secs_f32", "secs"),
    ("from_secs_f64", "secs"),
    ("from_millis", "millis"),
    ("from_micros", "micros"),
    ("from_nanos", "nanos"),
];

/// A declaration a `Duration` constructor reads, with the constructor's name and unit word
#[derive(Clone)]
pub(crate) struct Read {
    pub call: &'static str,
    pub unit: &'static str,
}

/// The fields, constants, statics and parameters across one crate that reach a `Duration` constructor whole
pub(crate) struct Calls {
    by: BTreeMap<String, Read>,
}

impl Calls {
    pub fn new<'a>(files: impl Iterator<Item = &'a syn::File>) -> Self {
        let mut v = Walk {
            by: BTreeMap::new(),
            impls: Vec::new(),
            fns: Vec::new(),
        };
        for f in files {
            v.visit_file(f);
        }
        Self { by: v.by }
    }

    /// The call a field reaches as `self.name` in an impl of its type
    pub fn field(&self, owner: &str, name: &str) -> Option<&Read> {
        self.by.get(&format!("field:{owner}::{name}"))
    }

    /// The call a constant or static reaches as `NAME` or `Self::NAME`
    pub fn constant(&self, name: &str) -> Option<&Read> {
        self.by.get(&format!("const:{name}"))
    }

    /// The call a parameter reaches; `path` is the function's path and the parameter (`Type::fname::name`)
    pub fn param(&self, path: &str) -> Option<&Read> {
        self.by.get(&format!("param:{path}"))
    }
}

/// A function the walk is in: its path, its parameters, the names its body binds again
struct Fn {
    path: String,
    params: Vec<String>,
    bound: Vec<String>,
}

struct Walk {
    by: BTreeMap<String, Read>,
    /// The types of the impls the walk is in; `None` for a trait's impl, whose signatures are the trait's
    impls: Vec<(String, bool)>,
    fns: Vec<Fn>,
}

/// The names a pattern binds
fn bindings(pat: &syn::Pat, out: &mut Vec<String>) {
    struct V<'o>(&'o mut Vec<String>);
    impl<'ast> Visit<'ast> for V<'_> {
        fn visit_pat_ident(&mut self, p: &'ast syn::PatIdent) {
            self.0.push(p.ident.to_string());
            syn::visit::visit_pat_ident(self, p);
        }
    }
    V(out).visit_pat(pat);
}

/// The names a body binds with `let`, `for`, a closure or a match arm
fn bound(block: &syn::Block) -> Vec<String> {
    struct V(Vec<String>);
    impl<'ast> Visit<'ast> for V {
        fn visit_pat(&mut self, p: &'ast syn::Pat) {
            bindings(p, &mut self.0);
        }
    }
    let mut v = V(Vec::new());
    v.visit_block(block);
    v.0
}

/// The expression without a cast, parentheses, a reference, a dereference or a `T::from(..)` around it
fn strip(e: &syn::Expr) -> &syn::Expr {
    match e {
        syn::Expr::Cast(c) => strip(&c.expr),
        syn::Expr::Paren(p) => strip(&p.expr),
        syn::Expr::Reference(r) => strip(&r.expr),
        syn::Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => strip(&u.expr),
        syn::Expr::Call(c)
            if c.args.len() == 1
                && matches!(&*c.func, syn::Expr::Path(p)
                    if p.path.segments.last().is_some_and(|s| s.ident == "from")) =>
        {
            c.args.first().map_or(e, strip)
        }
        _ => e,
    }
}

/// Whether a name is written as a constant's: no lowercase letter
fn screaming(name: &str) -> bool {
    !name.chars().any(|c| c.is_ascii_lowercase())
}

impl Walk {
    fn enter(&mut self, sig: &syn::Signature, block: &syn::Block) {
        let owner = self.impls.last();
        let path = owner.map_or_else(
            || sig.ident.to_string(),
            |(t, _)| format!("{t}::{}", sig.ident),
        );
        let mut params = Vec::new();
        // a trait's impl keeps the trait's parameters
        if owner.is_none_or(|(_, own)| *own) {
            for a in &sig.inputs {
                if let syn::FnArg::Typed(t) = a
                    && let syn::Pat::Ident(p) = &*t.pat
                {
                    params.push(p.ident.to_string());
                }
            }
        }
        self.fns.push(Fn {
            path,
            params,
            bound: bound(block),
        });
    }

    /// The key of the declaration an argument names
    fn key(&self, arg: &syn::Expr) -> Option<String> {
        match strip(arg) {
            syn::Expr::Path(p) if p.qself.is_none() => {
                let segs: Vec<String> = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                match segs.as_slice() {
                    [owner, name] if owner == "Self" => Some(format!("const:{name}")),
                    [name] if screaming(name) => Some(format!("const:{name}")),
                    [name] => {
                        let f = self.fns.last()?;
                        (f.params.contains(name) && !f.bound.contains(name))
                            .then(|| format!("param:{}::{name}", f.path))
                    }
                    _ => None,
                }
            }
            syn::Expr::Field(f) => {
                let syn::Member::Named(name) = &f.member else {
                    return None;
                };
                let on_self = matches!(&*f.base, syn::Expr::Path(p) if p.path.is_ident("self"));
                let (owner, _) = self.impls.last()?;
                on_self.then(|| format!("field:{owner}::{name}"))
            }
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for Walk {
    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        self.impls.push((
            sl_analysis::syntax::type_name(&i.self_ty),
            i.trait_.is_none(),
        ));
        syn::visit::visit_item_impl(self, i);
        self.impls.pop();
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.enter(&f.sig, &f.block);
        syn::visit::visit_item_fn(self, f);
        self.fns.pop();
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.enter(&f.sig, &f.block);
        syn::visit::visit_impl_item_fn(self, f);
        self.fns.pop();
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let syn::Expr::Path(p) = &*c.func
            && let [.., ty, ctor] = p.path.segments.iter().collect::<Vec<_>>().as_slice()
            && ty.ident == "Duration"
            && let Some(&(call, unit)) = FROM.iter().find(|(n, _)| ctor.ident == n)
            && let [arg] = c.args.iter().collect::<Vec<_>>().as_slice()
            && let Some(key) = self.key(arg)
        {
            self.by.entry(key).or_insert(Read { call, unit });
        }
        syn::visit::visit_expr_call(self, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(src: &str) -> Calls {
        let f: syn::File = syn::parse_str(src).expect("test source parses");
        Calls::new(std::iter::once(&f))
    }

    #[test]
    fn parameters_fields_and_constants() {
        let c = calls(
            "const POLL: u64 = 5;
             struct Link { wait: u32 }
             impl Link {
                 const BACKOFF: u64 = 1;
                 fn go(&self, n: u64, k: u64) {
                     sleep(Duration::from_millis(n));
                     sleep(core::time::Duration::from_secs(u64::from(self.wait)));
                     sleep(Duration::from_secs(POLL + Self::BACKOFF));
                     sleep(Duration::from_micros(Self::BACKOFF as u64));
                     let k = 3;
                     sleep(Duration::from_nanos(k));
                 }
             }",
        );
        assert_eq!(c.param("Link::go::n").map(|r| r.call), Some("from_millis"));
        assert_eq!(c.field("Link", "wait").map(|r| r.unit), Some("secs"));
        assert_eq!(c.constant("BACKOFF").map(|r| r.unit), Some("micros"));
        assert!(c.constant("POLL").is_none(), "a sum is no single name");
        assert!(c.param("Link::go::k").is_none(), "`k` is bound again");
    }

    #[test]
    fn a_trait_impl_keeps_its_parameters() {
        let c = calls(
            "impl Wait for Link {
                 fn wait(&self, n: u64) { sleep(Duration::from_millis(n)); }
             }",
        );
        assert!(c.param("Link::wait::n").is_none());
    }
}
