//! The state of fork handlers: a function registered with `pthread_atfork` takes no argument, so whatever it hands
//! from one handler to the next, or reads in the child, it reaches through a static or a thread-local.

use std::collections::{BTreeMap, BTreeSet};
use syn::visit::Visit;

/// The names a file's fork handlers reach: every path they and the file's functions they call name, statics and
/// thread-locals among them. Empty when the file registers no handler.
pub(crate) fn reached(file: &syn::File) -> BTreeSet<String> {
    let mut fns = Fns::default();
    fns.visit_file(file);
    if fns.handlers.is_empty() {
        return BTreeSet::new();
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut todo: Vec<String> = fns.handlers.iter().cloned().collect();
    let mut names = BTreeSet::new();
    while let Some(f) = todo.pop() {
        if !seen.insert(f.clone()) {
            continue;
        }
        let Some(body) = fns.bodies.get(&f) else {
            continue;
        };
        let mut p = Paths::default();
        p.visit_block(body);
        todo.extend(p.calls.into_iter().filter(|c| fns.bodies.contains_key(c)));
        names.extend(p.names);
    }
    names
}

/// The file's functions by name, and the handlers given to `pthread_atfork`
#[derive(Default)]
struct Fns<'ast> {
    bodies: BTreeMap<String, &'ast syn::Block>,
    handlers: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for Fns<'ast> {
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.bodies.insert(f.sig.ident.to_string(), &f.block);
        syn::visit::visit_item_fn(self, f);
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if last_ident(&c.func).is_some_and(|n| n == "pthread_atfork") {
            for arg in &c.args {
                // `Some(prepare)`, or a bare `prepare` where the binding takes the function itself
                let handler = match arg {
                    syn::Expr::Call(some)
                        if last_ident(&some.func).is_some_and(|n| n == "Some") =>
                    {
                        some.args.first().and_then(last_ident)
                    }
                    other => last_ident(other),
                };
                if let Some(h) = handler.filter(|h| h != "None") {
                    self.handlers.insert(h);
                }
            }
        }
        syn::visit::visit_expr_call(self, c);
    }
}

/// The paths a body names and the functions it calls by path
#[derive(Default)]
struct Paths {
    names: BTreeSet<String>,
    calls: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for Paths {
    fn visit_expr_path(&mut self, p: &'ast syn::ExprPath) {
        if let Some(s) = p.path.segments.last() {
            self.names.insert(s.ident.to_string());
        }
        syn::visit::visit_expr_path(self, p);
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let Some(n) = last_ident(&c.func) {
            self.calls.insert(n);
        }
        syn::visit::visit_expr_call(self, c);
    }
}

/// The last segment of a path expression
fn last_ident(e: &syn::Expr) -> Option<String> {
    match e {
        syn::Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::reached;

    #[test]
    fn handlers_and_their_callees_reach_statics() {
        let f: syn::File = syn::parse_str(
            r#"
            static TABLE: Mutex<u8> = Mutex::new(0);
            static OTHER: Mutex<u8> = Mutex::new(0);
            fn table() -> u8 { *TABLE.lock().unwrap() }
            fn install() { unsafe { libc::pthread_atfork(Some(prepare), None, Some(child)) }; }
            extern "C" fn prepare() { table(); }
            extern "C" fn child() { FORKING.with(|f| f.take()); }
            fn elsewhere() { OTHER.lock(); }
            "#,
        )
        .expect("the test source parses");
        let r = reached(&f);
        assert!(r.contains("TABLE"), "reached through table(): {r:?}");
        assert!(r.contains("FORKING"), "named by child: {r:?}");
        assert!(!r.contains("OTHER"), "no handler reaches it: {r:?}");
    }

    #[test]
    fn no_handler_reaches_nothing() {
        let f: syn::File =
            syn::parse_str("static S: Mutex<u8> = Mutex::new(0); fn f() { S.lock(); }")
                .expect("the test source parses");
        assert!(reached(&f).is_empty(), "no pthread_atfork in the file");
    }
}
