//! Lock guards in blocks, read without types: a `let` whose value is a zero-argument `lock()`, `read()`,
//! `write()`, `try_lock()`, `borrow()` or `borrow_mut()` call (after peeling `.unwrap()`, `.expect(..)`, `?` and
//! `.await`) binds a guard that lives to the end of its block or a `drop(name)`. Later statements of the block
//! that `.await`, do I/O or take another lock while it lives are reported. A `read()` or `write()` under a `?`
//! or with a turbofish (`rd.read()?`, `rd.read::<T>()`) is a decoder's, not a lock's.
//!
//! A lock helper of the workspace ([`Helper`]) takes a guard too: a call of one that returns the guard binds it
//! like `lock()`, and the closure handed to one that passes the guard on runs while it lives. A helper the caller
//! cannot see, or another function of the same name in the module a path names ([`Places`]), is none.
//!
//! A `RefCell` borrow is a guard for `.await` and I/O, but no lock: it waits for nobody, so it nests freely. Nor is a
//! thread-local's `with`, whatever the workspace's own helpers are called; its closure runs at once.

use crate::places::{Home, Places, Reach};
use sl_core::Span;
use sl_model::SourceFile;
use std::collections::BTreeSet;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Expr, Pat, Stmt};

/// Methods that take a lock (not `borrow`: a second `RefCell` borrow is common and safe)
const LOCK_METHODS: &[&str] = &[
    "lock",
    "read",
    "write",
    "try_lock",
    "try_read",
    "try_write",
    "lock_arc",
];

const GUARD_METHODS: &[&str] = &[
    "lock",
    "read",
    "write",
    "try_lock",
    "try_read",
    "try_write",
    "borrow",
    "borrow_mut",
    "lock_arc",
];

/// The guard methods of a `RefCell`
const CELL_METHODS: &[&str] = &["borrow", "borrow_mut"];

/// What the workspace's code says about its own names
#[derive(Clone, Copy)]
pub(crate) struct Known<'a> {
    /// The lock helpers of every crate
    pub(crate) helpers: &'a [Helper],
    /// The `thread_local!` statics of every crate: a method call on one is `LocalKey`'s
    pub(crate) thread_locals: &'a BTreeSet<String>,
    /// The modules of every crate
    pub(crate) places: &'a Places<'a, 'a>,
    /// The file being read
    pub(crate) file: &'a SourceFile,
}

impl<'h> Known<'h> {
    /// The helper that fits a call written on `line`, by `fits` and by who may call it; a path call names the
    /// function by `path`
    fn helper<'e>(
        &self,
        line: u32,
        path: Option<&[String]>,
        fits: impl Fn(&'h Helper) -> Option<HelperCall<'h, 'e>>,
    ) -> Option<HelperCall<'h, 'e>> {
        self.helpers.iter().find_map(|h| {
            let call = fits(h)?;
            let from = self.places.home(self.file, line);
            (self.places.sees(from, h.home, h.reach)
                && path.is_none_or(|p| self.places.names(from, p, h.home)))
            .then_some(call)
        })
    }

    /// Whether a method is called on a thread-local (`FORKING.with(..)`, `super::FORKING.take()`)
    fn on_thread_local(&self, m: &syn::ExprMethodCall) -> bool {
        matches!(&*m.receiver, Expr::Path(p)
            if p.path.segments.last().is_some_and(|s| self.thread_locals.contains(&s.ident.to_string())))
    }
}

pub(crate) struct Guards<'a> {
    io: &'a [String],
    known: Known<'a>,
    /// (lint, place, message)
    pub(crate) found: Vec<(&'static str, Span, String)>,
    /// `.lock().unwrap()`-style calls
    pub(crate) unwraps: Vec<Unwrap>,
    /// The functions being visited, innermost last
    frames: Vec<Frame>,
    /// The impl being visited's own methods that return no guard ([`own_methods`])
    own: Vec<String>,
}

/// Line and column of a call's method name: tells two calls apart
type Pos = (usize, usize);

fn pos(m: &syn::ExprMethodCall) -> Pos {
    let at = m.method.span().start();
    (at.line, at.column)
}

/// One `.lock().unwrap()`-style call
pub(crate) struct Unwrap {
    pub(crate) span: Span,
    /// The function it is in, when that function is a lock helper: the call is its only one, and the guard is
    /// returned or handed to a closure parameter, so the function decides what poison means for its callers
    pub(crate) helper: Option<String>,
    at: Pos,
}

/// A function being visited
struct Frame {
    name: String,
    /// The call that makes it a helper, if any
    helper_at: Option<Pos>,
    /// Its own calls, as indices into `unwraps`
    calls: Vec<usize>,
}

impl<'a> Guards<'a> {
    pub(crate) fn new(io: &'a [String], known: Known<'a>) -> Self {
        Guards {
            io,
            known,
            found: Vec::new(),
            unwraps: Vec::new(),
            frames: Vec::new(),
            own: Vec::new(),
        }
    }

    fn enter(&mut self, name: String, sig: &syn::Signature, body: &syn::Block) {
        self.frames.push(Frame {
            name,
            helper_at: helper_call(sig, body, lock_unwrap).map(|(at, _)| at),
            calls: Vec::new(),
        });
    }

    fn exit(&mut self) {
        let Some(f) = self.frames.pop() else { return };
        if let ([i], Some(at)) = (f.calls.as_slice(), f.helper_at)
            && self.unwraps[*i].at == at
        {
            self.unwraps[*i].helper = Some(f.name);
        }
    }
}

/// The `.lock()`, `.read()` or `.write()` call under an `.unwrap()` or `.expect(..)`
fn lock_unwrap(e: &Expr) -> Option<&syn::ExprMethodCall> {
    let Expr::MethodCall(m) = e else { return None };
    lock_unwrap_call(m)
}

/// [`lock_unwrap`] of a method call
fn lock_unwrap_call(m: &syn::ExprMethodCall) -> Option<&syn::ExprMethodCall> {
    let Expr::MethodCall(inner) = &*m.receiver else {
        return None;
    };
    (["unwrap", "expect"].contains(&m.method.to_string().as_str())
        && inner.args.is_empty()
        && ["lock", "read", "write"].contains(&inner.method.to_string().as_str()))
    .then_some(inner)
}

/// The call that makes a function a lock helper, by `take` (which finds a lock call in an expression): its body
/// ends in the call (the guard is returned), or binds the guard with `let` and ends in a call of one of its
/// parameters that takes the guard (`f(&mut held)`); with that parameter's index among the non-receiver inputs
fn helper_call(
    sig: &syn::Signature,
    body: &syn::Block,
    take: fn(&Expr) -> Option<&syn::ExprMethodCall>,
) -> Option<(Pos, Option<usize>)> {
    let Some(Stmt::Expr(tail, None)) = body.stmts.last() else {
        return None;
    };
    if let Some(c) = take(tail) {
        return Some((pos(c), None));
    }
    let Expr::Call(call) = tail else { return None };
    let Expr::Path(f) = &*call.func else {
        return None;
    };
    let f = f.path.get_ident()?;
    let param = sig
        .inputs
        .iter()
        .filter_map(|a| match a {
            syn::FnArg::Typed(t) => Some(pat_name(&t.pat)),
            syn::FnArg::Receiver(_) => None,
        })
        .position(|p| p.is_some_and(|p| *f == p))?;
    let at = call.args.iter().find_map(|a| {
        let mut a = a;
        while let Expr::Reference(syn::ExprReference { expr, .. })
        | Expr::Paren(syn::ExprParen { expr, .. })
        | Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Deref(_),
            expr,
            ..
        }) = a
        {
            a = expr;
        }
        let Expr::Path(arg) = a else { return None };
        let arg = arg.path.get_ident()?;
        body.stmts.iter().find_map(|s| match s {
            Stmt::Local(l) if pat_name(&l.pat).is_some_and(|n| *arg == n) => {
                l.init.as_ref().and_then(|i| take(&i.expr)).map(pos)
            }
            _ => None,
        })
    })?;
    Some((at, Some(param)))
}

/// A function of the workspace that takes a lock for its callers: it returns the guard (its return type is one,
/// [`returns_guard`]), or hands it to one of its closure parameters (found by [`helper_call`] with any lock call,
/// `unwrap_or_else` and `.await` included)
pub(crate) struct Helper {
    name: String,
    /// Whether it takes `self`
    method: bool,
    /// Its inputs other than `self`
    inputs: usize,
    /// The closure parameter it hands the guard to, among those inputs
    closure: Option<usize>,
    /// The module it is defined in
    home: Option<Home>,
    /// Who may call it
    reach: Reach,
}

impl Helper {
    /// The call, when its callee and argument count are this helper's (`self` is the first argument of a path
    /// call to a method, which only a path through a type makes)
    fn call<'h, 'e>(
        &'h self,
        callee: &syn::Ident,
        args: &'e Args,
        call: Callee,
    ) -> Option<HelperCall<'h, 'e>> {
        let fits = match call {
            Callee::Method => self.method,
            Callee::TypePath => true,
            Callee::Path => !self.method,
        };
        let shift = usize::from(self.method && call != Callee::Method);
        (*callee == self.name && fits && args.len() == self.inputs + shift)
            .then(|| (self, self.closure.and_then(|c| args.iter().nth(c + shift))))
    }
}

/// How a call names its callee
#[derive(Clone, Copy, PartialEq, Eq)]
enum Callee {
    /// `x.f()`
    Method,
    /// `Self::f(..)`, `Type::f(..)`, `<T as Trait>::f(..)`: a method or an associated function
    TypePath,
    /// `f(..)`, `module::f(..)`: a free function
    Path,
}

/// The lock helpers of a file
pub(crate) fn helpers(ast: &syn::File, file: &SourceFile, places: &Places<'_, '_>) -> Vec<Helper> {
    struct Find<'a> {
        file: &'a SourceFile,
        places: &'a Places<'a, 'a>,
        /// Whether the impl being visited is a trait's: its methods reach as far as the trait
        of_trait: bool,
        found: Vec<Helper>,
    }
    impl Find<'_> {
        fn add(&mut self, sig: &syn::Signature, body: &syn::Block, reach: Reach) {
            if let Some((_, closure)) = helper_call(sig, body, |e| guard_call(e, LOCK_METHODS))
                && (closure.is_some() || returns_guard(&sig.output))
            {
                let method = sig.receiver().is_some();
                self.found.push(Helper {
                    name: sig.ident.to_string(),
                    method,
                    inputs: sig.inputs.len() - usize::from(method),
                    closure,
                    home: self
                        .places
                        .home(self.file, sig.ident.span().start().line as u32),
                    reach,
                });
            }
        }
    }
    impl<'ast> Visit<'ast> for Find<'_> {
        fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
            self.add(&f.sig, &f.block, Reach::of(&f.vis));
            syn::visit::visit_item_fn(self, f);
        }
        fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
            let outer = std::mem::replace(&mut self.of_trait, i.trait_.is_some());
            syn::visit::visit_item_impl(self, i);
            self.of_trait = outer;
        }
        fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
            let reach = if self.of_trait {
                Reach::Everywhere
            } else {
                Reach::of(&f.vis)
            };
            self.add(&f.sig, &f.block, reach);
            syn::visit::visit_impl_item_fn(self, f);
        }
        fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
            if let Some(b) = &f.default {
                self.add(&f.sig, b, Reach::Everywhere);
            }
            syn::visit::visit_trait_item_fn(self, f);
        }
    }
    let mut f = Find {
        file,
        places,
        of_trait: false,
        found: Vec::new(),
    };
    f.visit_file(ast);
    f.found
}

/// Wrappers a guard comes back in from a helper
const GUARD_WRAPPERS: &[&str] = &["Result", "Option", "LockResult", "TryLockResult"];

/// Whether a function's return type is a guard: a type whose name ends in `Guard` (`MutexGuard`,
/// `RwLockReadGuard`, a crate's own), or a `Result` or `Option` of one
fn returns_guard(out: &syn::ReturnType) -> bool {
    fn guard(t: &syn::Type) -> bool {
        let syn::Type::Path(p) = t else { return false };
        let Some(last) = p.path.segments.last() else {
            return false;
        };
        if last.ident.to_string().ends_with("Guard") {
            return true;
        }
        let syn::PathArguments::AngleBracketed(a) = &last.arguments else {
            return false;
        };
        GUARD_WRAPPERS.contains(&last.ident.to_string().as_str())
            && a.args
                .iter()
                .find_map(|g| match g {
                    syn::GenericArgument::Type(t) => Some(t),
                    _ => None,
                })
                .is_some_and(guard)
    }
    matches!(out, syn::ReturnType::Type(_, t) if guard(t))
}

/// A helper call: the helper, and the closure argument it hands the guard to
type HelperCall<'h, 'e> = (&'h Helper, Option<&'e Expr>);

/// A call's arguments
type Args = syn::punctuated::Punctuated<Expr, syn::Token![,]>;

/// The helper a method call is to
fn method_helper<'h, 'e>(
    known: Known<'h>,
    m: &'e syn::ExprMethodCall,
) -> Option<HelperCall<'h, 'e>> {
    if m.turbofish.is_some() || known.on_thread_local(m) {
        return None;
    }
    known.helper(pos(m).0 as u32, None, |h| {
        h.call(&m.method, &m.args, Callee::Method)
    })
}

/// The helper a path call is to (`locked(&m)`, `Self::locked(self)`)
fn call_helper<'h, 'e>(known: Known<'h>, c: &'e syn::ExprCall) -> Option<HelperCall<'h, 'e>> {
    let Expr::Path(p) = &*c.func else { return None };
    let segs = &p.path.segments;
    let callee = &segs.last()?.ident;
    let through_type = p.qself.is_some()
        || segs.len() >= 2
            && segs[segs.len() - 2]
                .ident
                .to_string()
                .starts_with(|c: char| c.is_ascii_uppercase());
    let call = if through_type {
        Callee::TypePath
    } else {
        Callee::Path
    };
    let path: Option<Vec<String>> =
        (call == Callee::Path).then(|| segs.iter().map(|s| s.ident.to_string()).collect());
    known.helper(callee.span().start().line as u32, path.as_deref(), |h| {
        h.call(callee, &c.args, call)
    })
}

/// The helper a call expression is to
fn helper_of<'h, 'e>(known: Known<'h>, e: &'e Expr) -> Option<HelperCall<'h, 'e>> {
    match e {
        Expr::MethodCall(m) => method_helper(known, m),
        Expr::Call(c) => call_helper(known, c),
        _ => None,
    }
}

/// The call a value expression ends in, after peeling unwrap/expect/?/await; `None` for a decoder's `read()?`
fn peel(mut e: &Expr) -> Option<&Expr> {
    loop {
        match e {
            Expr::MethodCall(m)
                if ["unwrap", "expect", "unwrap_or_else"]
                    .contains(&m.method.to_string().as_str()) =>
            {
                e = &m.receiver;
            }
            Expr::Try(t) if decoder_read(&t.expr) => return None,
            Expr::Try(t) => e = &t.expr,
            Expr::Await(a) => e = &a.base,
            _ => return Some(e),
        }
    }
}

/// The call of one of `methods` a value expression ends in, after [`peel`]
fn guard_call<'e>(e: &'e Expr, methods: &[&str]) -> Option<&'e syn::ExprMethodCall> {
    match peel(e)? {
        Expr::MethodCall(m) if takes_lock(m, methods) => Some(m),
        _ => None,
    }
}

/// A guard that lives: the call that took it, where, and whether it is a lock's or a `RefCell`'s
struct Taken {
    what: String,
    at: u32,
    lock: bool,
}

/// The guard a value expression takes: a guard method's, or a call of a helper that returns the guard
fn guard_taken(e: &Expr, known: Known<'_>, own: &[String]) -> Option<Taken> {
    let e = peel(e)?;
    if let Expr::MethodCall(m) = e
        && takes_lock(m, GUARD_METHODS)
        && !own_method(m, own)
    {
        return Some(Taken {
            what: format!(".{}()", m.method),
            at: m.method.span().start().line as u32,
            lock: !takes_lock(m, CELL_METHODS),
        });
    }
    let (h, None) = helper_of(known, e)? else {
        return None;
    };
    Some(Taken {
        what: format!("{}()", h.name),
        at: e.span().start().line as u32,
        lock: true,
    })
}

/// Whether a call is a zero-argument call of one of `methods` with no turbofish
fn takes_lock(m: &syn::ExprMethodCall, methods: &[&str]) -> bool {
    m.args.is_empty() && m.turbofish.is_none() && methods.contains(&m.method.to_string().as_str())
}

/// Whether a call is `self.f()` and `f` is a method of the impl being visited that returns a value, not a guard:
/// the call resolves to it before any lock's method (`self.read()` of a type with its own `fn read(&self)`)
fn own_method(m: &syn::ExprMethodCall, own: &[String]) -> bool {
    matches!(&*m.receiver, Expr::Path(p) if p.path.is_ident("self"))
        && own.iter().any(|o| m.method == o)
}

/// The zero-argument methods of an impl that return no guard
fn own_methods(i: &syn::ItemImpl) -> Vec<String> {
    i.items
        .iter()
        .filter_map(|it| match it {
            syn::ImplItem::Fn(f)
                if f.sig.receiver().is_some()
                    && f.sig.inputs.len() == 1
                    && !returns_guard(&f.sig.output) =>
            {
                Some(f.sig.ident.to_string())
            }
            _ => None,
        })
        .collect()
}

/// Whether an expression under a `?` is a `read()` or `write()` call: a decoder's, as a lock's returns the guard,
/// a `LockResult` (unwrapped, not `?`-ed) or a future
fn decoder_read(e: &Expr) -> bool {
    matches!(e, Expr::MethodCall(m) if ["read", "write"].contains(&m.method.to_string().as_str()))
}

fn pat_name(p: &Pat) -> Option<String> {
    match p {
        Pat::Ident(i) => Some(i.ident.to_string()),
        Pat::Type(t) => pat_name(&t.pat),
        _ => None,
    }
}

/// What a statement does that matters while a guard lives
#[derive(Default)]
struct Effects {
    awaits: Option<u32>,
    io: Option<(u32, String)>,
    lock: Option<u32>,
    drops: Vec<String>,
}

struct Scan<'a> {
    io: &'a [String],
    known: Known<'a>,
    own: &'a [String],
    fx: Effects,
}

impl<'ast> Visit<'ast> for Scan<'_> {
    fn visit_expr_await(&mut self, e: &'ast syn::ExprAwait) {
        self.fx
            .awaits
            .get_or_insert(e.await_token.span.start().line as u32);
        syn::visit::visit_expr_await(self, e);
    }

    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        let name = m.method.to_string();
        if (takes_lock(m, LOCK_METHODS) && !own_method(m, self.own))
            || method_helper(self.known, m).is_some()
        {
            self.fx
                .lock
                .get_or_insert(m.method.span().start().line as u32);
        }
        if self.io.contains(&name) {
            self.fx
                .io
                .get_or_insert((m.method.span().start().line as u32, format!(".{name}()")));
        }
        // the closure of a thread-local's `with` runs now, unlike one only defined here
        if self.known.on_thread_local(m)
            && let Some(Expr::Closure(c)) = m.args.last()
        {
            self.visit_expr(&c.body);
        }
        syn::visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if call_helper(self.known, c).is_some() {
            self.fx.lock.get_or_insert(c.span().start().line as u32);
        }
        if let Expr::Path(p) = &*c.func {
            let segs: Vec<String> = p
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            if segs.len() == 1 && segs[0] == "drop" {
                if let Some(Expr::Path(a)) = c.args.first()
                    && let Some(i) = a.path.get_ident()
                {
                    self.fx.drops.push(i.to_string());
                }
            } else if segs.len() > 1 && segs[..segs.len() - 1].iter().any(|s| self.io.contains(s)) {
                self.fx
                    .io
                    .get_or_insert((c.span().start().line as u32, segs.join("::")));
            }
        }
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_expr_try(&mut self, t: &'ast syn::ExprTry) {
        match &*t.expr {
            Expr::MethodCall(m) if decoder_read(&t.expr) => {
                self.visit_expr(&m.receiver);
                for a in &m.args {
                    self.visit_expr(a);
                }
            }
            _ => syn::visit::visit_expr_try(self, t),
        }
    }

    // a closure or async block defined here runs later, not while the guard lives
    fn visit_expr_closure(&mut self, _: &'ast syn::ExprClosure) {}
    fn visit_expr_async(&mut self, _: &'ast syn::ExprAsync) {}
    fn visit_item(&mut self, _: &'ast syn::Item) {}
}

impl Guards<'_> {
    /// What a stretch of code does while guard `name` lives; whether it ended the guard's watch (a finding or its
    /// drop)
    fn effects(&mut self, name: &str, taken: &Taken, fx: &Effects) -> bool {
        let Taken { what, at, lock } = taken;
        let found = if let Some(l2) = fx.awaits {
            (
                "lock-held-across",
                Span::new(&*self.known.file.rel, l2).label(".await"),
                format!("guard `{name}` (from {what} on line {at}) is held across an .await"),
            )
        } else if let Some((l2, call)) = &fx.io {
            (
                "lock-held-across",
                Span::new(&*self.known.file.rel, *l2).label(call.clone()),
                format!("guard `{name}` (from {what} on line {at}) is held across I/O ({call})"),
            )
        } else if let Some(l2) = fx.lock.filter(|_| *lock) {
            (
                "nested-locks",
                Span::new(&*self.known.file.rel, l2),
                format!("a second lock is taken while guard `{name}` (line {at}) is alive"),
            )
        } else {
            return fx.drops.iter().any(|d| d == name);
        };
        self.found.push(found);
        true
    }

    fn scan(&self, visit: impl FnOnce(&mut Scan<'_>)) -> Effects {
        let mut sc = Scan {
            io: self.io,
            known: self.known,
            own: &self.own,
            fx: Effects::default(),
        };
        visit(&mut sc);
        sc.fx
    }

    /// The closure handed to a helper that passes it the guard runs while the guard lives
    fn helper_closure(&mut self, call: Option<HelperCall<'_, '_>>, line: u32) {
        let Some((h, Some(Expr::Closure(c)))) = call else {
            return;
        };
        let name = c
            .inputs
            .first()
            .and_then(pat_name)
            .unwrap_or_else(|| "_".to_owned());
        let fx = self.scan(|sc| sc.visit_expr(&c.body));
        let taken = Taken {
            what: format!("{}()", h.name),
            at: line,
            lock: true,
        };
        self.effects(&name, &taken, &fx);
    }
}

impl<'ast> Visit<'ast> for Guards<'_> {
    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        if let Some(inner) = lock_unwrap_call(m) {
            let at = pos(inner);
            if let Some(f) = self.frames.last_mut() {
                f.calls.push(self.unwraps.len());
            }
            self.unwraps.push(Unwrap {
                span: Span::new(&*self.known.file.rel, at.0 as u32)
                    .label(format!(".{}().{}()", inner.method, m.method)),
                helper: None,
                at,
            });
        }
        self.helper_closure(
            method_helper(self.known, m),
            m.method.span().start().line as u32,
        );
        syn::visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        self.helper_closure(call_helper(self.known, c), c.span().start().line as u32);
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        let outer = std::mem::replace(&mut self.own, own_methods(i));
        syn::visit::visit_item_impl(self, i);
        self.own = outer;
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.enter(f.sig.ident.to_string(), &f.sig, &f.block);
        syn::visit::visit_item_fn(self, f);
        self.exit();
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.enter(f.sig.ident.to_string(), &f.sig, &f.block);
        syn::visit::visit_impl_item_fn(self, f);
        self.exit();
    }

    fn visit_block(&mut self, b: &'ast syn::Block) {
        let stmts = &b.stmts;
        for (i, s) in stmts.iter().enumerate() {
            let Stmt::Local(l) = s else { continue };
            let Some(init) = &l.init else { continue };
            let Some(taken) = guard_taken(&init.expr, self.known, &self.own) else {
                continue;
            };
            let Some(name) = pat_name(&l.pat) else {
                continue;
            };
            if name == "_" {
                continue; // `let _ = m.lock()` drops the guard at once
            }
            for later in &stmts[i + 1..] {
                let fx = self.scan(|sc| sc.visit_stmt(later));
                if self.effects(&name, &taken, &fx) {
                    break;
                }
            }
        }
        syn::visit::visit_block(self, b);
    }
}
