//! cli-vc-ui-parse: a crate on `vc_ui` parses its command line through `vc_ui`, not with clap's own calls.

use sl_analysis::Context;
use sl_analysis::syntax::{Range, range, type_name, without_tests};
use sl_core::{Diagnostic, Span};
use sl_model::{DepKind, Package};
use std::collections::BTreeSet;
use syn::visit::Visit;

const ID: &str = "cli-vc-ui-parse";

/// clap's parse calls on a `Parser` type: the name, its arguments, what replaces it (`{T}` is the type's turbofish)
const PARSER_CALLS: &[(&str, usize, &str)] = &[
    ("parse", 0, "vc_ui::parse{T}()"),
    (
        "try_parse",
        0,
        "vc_ui::try_parse_from{T}(std::env::args_os())",
    ),
    (
        "parse_from",
        1,
        "vc_ui::try_parse_from{T}(args).unwrap_or_else(|e| e.exit())",
    ),
    ("try_parse_from", 1, "vc_ui::try_parse_from{T}(args)"),
];

/// clap's parse calls on a `Command`: the name, its arguments after the command, what replaces it
const COMMAND_CALLS: &[(&str, usize, &str)] = &[
    ("get_matches", 0, "vc_ui::matches(cli)"),
    (
        "try_get_matches",
        0,
        "vc_ui::try_matches_from(cli, std::env::args_os())",
    ),
    (
        "get_matches_from",
        1,
        "vc_ui::try_matches_from(cli, args).unwrap_or_else(|e| e.exit())",
    ),
    (
        "try_get_matches_from",
        1,
        "vc_ui::try_matches_from(cli, args)",
    ),
];

fn call(
    calls: &'static [(&'static str, usize, &'static str)],
    name: &str,
    args: usize,
) -> Option<&'static str> {
    calls
        .iter()
        .find(|(n, a, _)| *n == name && *a == args)
        .map(|(_, _, to)| *to)
}

pub(crate) fn run(cx: &Context<'_>, pkg: &Package) {
    if !cx.enabled(ID) || !depends_on(pkg, "vc_ui") {
        return;
    }
    let clap = clap_name(pkg);
    let files: Vec<(&str, syn::File)> = cx
        .project
        .sources(pkg)
        .iter()
        .filter(|f| f.kind == sl_model::FileKind::Src && !cx.is_test_file(pkg, f))
        .filter_map(|f| Some((f.rel.as_str(), without_tests(f.ast().ok()?))))
        .collect();
    let mut types = Types::default();
    for (_, ast) in &files {
        types.visit_file(ast);
    }
    for (file, ast) in &files {
        for (r, called, to) in calls(ast, &clap, &types) {
            let line = r.0.0;
            cx.emit(
                Diagnostic::new(
                    ID,
                    format!("{}:{file}:{line}", pkg.name),
                    format!("{called} is clap's own parsing: its error for a missing argument or subcommand does not list the choices"),
                )
                .span(Span::range((*file).to_owned(), r.0, r.1))
                .krate(&pkg.name)
                .help(format!("call `{to}`{}", if to.contains("(cli") { ", where `cli` is the function that builds the command" } else { "" })),
            );
        }
    }
}

fn depends_on(pkg: &Package, name: &str) -> bool {
    pkg.deps
        .iter()
        .any(|d| d.name == name && d.kind == DepKind::Normal)
}

/// The name the package's paths use for clap
fn clap_name(pkg: &Package) -> String {
    pkg.deps
        .iter()
        .find(|d| d.name == "clap" && d.kind == DepKind::Normal)
        .and_then(|d| d.rename.as_deref())
        .unwrap_or("clap")
        .replace('-', "_")
}

/// What a package's own types say about a `T::parse()`
#[derive(Debug, Default)]
struct Types {
    /// Types with `#[derive(Parser)]`
    parsers: BTreeSet<String>,
    /// (type, function) of inherent impls: they win over a trait's function of the same name
    inherent: BTreeSet<(String, String)>,
}

impl Types {
    fn derives(&mut self, name: &syn::Ident, attrs: &[syn::Attribute]) {
        let parser = attrs.iter().any(|a| {
            a.path().is_ident("derive")
                && a.meta.require_list().is_ok_and(|l| {
                    l.tokens
                        .to_string()
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .any(|t| t == "Parser")
                })
        });
        if parser {
            self.parsers.insert(name.to_string());
        }
    }
}

impl<'ast> Visit<'ast> for Types {
    fn visit_item_struct(&mut self, s: &'ast syn::ItemStruct) {
        self.derives(&s.ident, &s.attrs);
    }

    fn visit_item_enum(&mut self, e: &'ast syn::ItemEnum) {
        self.derives(&e.ident, &e.attrs);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        if i.trait_.is_none() {
            let ty = type_name(&i.self_ty);
            for item in &i.items {
                if let syn::ImplItem::Fn(f) = item {
                    self.inherent.insert((ty.clone(), f.sig.ident.to_string()));
                }
            }
        }
        syn::visit::visit_item_impl(self, i);
    }
}

/// The clap parse calls of a file: (range, the call as written, its replacement)
fn calls(ast: &syn::File, clap: &str, types: &Types) -> Vec<(Range, String, String)> {
    let mut scope = Scope {
        clap,
        parser: false,
    };
    scope.visit_file(ast);
    let mut v = Calls {
        types,
        parser_in_scope: scope.parser,
        self_type: None,
        found: Vec::new(),
    };
    v.visit_file(ast);
    v.found
}

/// Whether a file names clap's `Parser` trait: a `use` that brings it in, or a bound `T: clap::Parser`. Without it
/// `T::parse()` is another function
struct Scope<'a> {
    clap: &'a str,
    parser: bool,
}

impl<'ast> Visit<'ast> for Scope<'_> {
    fn visit_item_use(&mut self, u: &'ast syn::ItemUse) {
        if let syn::UseTree::Path(p) = &u.tree
            && p.ident == self.clap
        {
            self.parser |= brings_parser(&p.tree);
        }
    }

    fn visit_trait_bound(&mut self, b: &'ast syn::TraitBound) {
        let mut segs = b.path.segments.iter();
        self.parser |= segs.next().is_some_and(|s| s.ident == self.clap)
            && segs.next().is_some_and(|s| s.ident == "Parser");
        syn::visit::visit_trait_bound(self, b);
    }
}

fn brings_parser(tree: &syn::UseTree) -> bool {
    match tree {
        syn::UseTree::Name(n) => n.ident == "Parser",
        syn::UseTree::Rename(r) => r.ident == "Parser",
        syn::UseTree::Glob(_) => true,
        syn::UseTree::Group(g) => g.items.iter().any(brings_parser),
        // `clap::builder::..`: no trait Parser below it
        syn::UseTree::Path(_) => false,
    }
}

/// What a call of a `Parser` function is on
enum Owner {
    /// `Parser::parse()`: the type comes from the context
    Inferred,
    /// `Cli::parse()`
    Type(String),
}

struct Calls<'a> {
    types: &'a Types,
    parser_in_scope: bool,
    /// The type of the impl around the call, for `Self::parse()`
    self_type: Option<String>,
    found: Vec<(Range, String, String)>,
}

impl Calls<'_> {
    /// What a `Parser` call is on, when it is clap's
    fn parser_type(&self, f: &syn::ExprPath, method: &str) -> Option<Owner> {
        if let Some(q) = &f.qself {
            // `<Cli as Parser>::parse()`
            let of = f.path.segments.iter().nth_back(1)?;
            return (of.ident == "Parser").then(|| Owner::Type(type_name(&q.ty)));
        }
        let owner = f.path.segments.iter().nth_back(1)?.ident.to_string();
        if owner == "Parser" {
            return self.parser_in_scope_or(f).then_some(Owner::Inferred);
        }
        // a module's function: `vc_ui::parse()`, `toml::parse(..)`
        if !owner.starts_with(char::is_uppercase) {
            return None;
        }
        let ty = match &self.self_type {
            Some(t) if owner == "Self" => t.clone(),
            _ => owner.clone(),
        };
        let inherent = self
            .types
            .inherent
            .contains(&(ty.clone(), method.to_owned()));
        let clap = self.types.parsers.contains(&ty) || self.parser_in_scope;
        (clap && !inherent).then_some(Owner::Type(owner))
    }

    /// `Parser::parse()` with the trait imported, or the full path `clap::Parser::parse()`
    fn parser_in_scope_or(&self, f: &syn::ExprPath) -> bool {
        self.parser_in_scope || f.path.segments.len() > 2
    }
}

impl<'ast> Visit<'ast> for Calls<'_> {
    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        let outer = self.self_type.replace(type_name(&i.self_ty));
        syn::visit::visit_item_impl(self, i);
        self.self_type = outer;
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let syn::Expr::Path(f) = &*c.func
            && let Some(last) = f.path.segments.last()
        {
            let name = last.ident.to_string();
            if let Some(to) = call(PARSER_CALLS, &name, c.args.len())
                && let Some(owner) = self.parser_type(f, &name)
            {
                let (on, turbofish) = match owner {
                    Owner::Inferred => ("Parser".to_owned(), String::new()),
                    Owner::Type(t) => {
                        let turbofish = format!("::<{t}>");
                        (t, turbofish)
                    }
                };
                self.found.push((
                    range(c),
                    format!("{on}::{name}()"),
                    to.replace("{T}", &turbofish),
                ));
            }
            // `Command::get_matches(cmd)`
            if let Some(to) = call(COMMAND_CALLS, &name, c.args.len().saturating_sub(1))
                && f.path
                    .segments
                    .iter()
                    .nth_back(1)
                    .is_some_and(|s| s.ident == "Command")
            {
                self.found
                    .push((range(c), format!("Command::{name}()"), to.to_owned()));
            }
        }
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, e: &'ast syn::ExprMethodCall) {
        let name = e.method.to_string();
        let own = self.types.inherent.iter().any(|(_, f)| *f == name);
        if let Some(to) = call(COMMAND_CALLS, &name, e.args.len())
            && !own
        {
            let r = (range(&e.dot_token).0, range(&e.paren_token.span.join()).1);
            self.found.push((r, format!(".{name}()"), to.to_owned()));
        }
        syn::visit::visit_expr_method_call(self, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The calls a file makes, as the messages name them
    fn found(src: &str) -> Vec<(String, String)> {
        let ast = without_tests(&syn::parse_file(src).unwrap());
        let mut types = Types::default();
        types.visit_file(&ast);
        calls(&ast, "clap", &types)
            .into_iter()
            .map(|(_, what, to)| (what, to))
            .collect()
    }

    fn one(src: &str) -> (String, String) {
        let f = found(src);
        assert_eq!(f.len(), 1, "{src}: {f:?}");
        f.into_iter().next().unwrap()
    }

    #[test]
    fn finds_parser_calls() {
        let (what, to) = one(
            "use clap::Parser; #[derive(Parser)] struct Cli; fn main() { let c = Cli::parse(); }",
        );
        assert_eq!(what, "Cli::parse()");
        assert_eq!(to, "vc_ui::parse::<Cli>()");
        // the type is another crate's, the trait is imported under any name
        one("use clap::{CommandFactory as _, Parser as _}; fn main() { args::Cli::parse(); }");
        one("use clap::*; fn main() { Cli::try_parse().unwrap(); }");
        // no import: a prelude brings it
        one("#[derive(Debug, clap::Parser)] struct Cli; fn main() { Cli::parse_from(argv); }");
        one("fn run<A: clap::Parser>() -> A { A::parse() }");
        one("use clap::Parser; impl Cli { fn new() -> Self { Self::parse() } }");
        let (_, to) = one("fn main() { let c: Cli = clap::Parser::parse(); }");
        assert_eq!(to, "vc_ui::parse()");
        let (_, to) = one("fn main() { <Cli as clap::Parser>::try_parse_from(a)?; }");
        assert_eq!(to, "vc_ui::try_parse_from::<Cli>(args)");
    }

    #[test]
    fn finds_command_calls() {
        for (src, to) in [
            ("cli().get_matches()", "vc_ui::matches(cli)"),
            (
                "cli().try_get_matches()",
                "vc_ui::try_matches_from(cli, std::env::args_os())",
            ),
            (
                "cli().get_matches_from(args)",
                "vc_ui::try_matches_from(cli, args).unwrap_or_else(|e| e.exit())",
            ),
            (
                "cli().try_get_matches_from(args)",
                "vc_ui::try_matches_from(cli, args)",
            ),
            ("clap::Command::get_matches(cli())", "vc_ui::matches(cli)"),
        ] {
            assert_eq!(one(&format!("fn main() {{ {src}; }}")).1, to, "{src}");
        }
    }

    #[test]
    fn ignores_other_parse_functions() {
        for src in [
            "use clap::Parser; fn main() { let c: Cli = vc_ui::parse(); vc_ui::parse::<Cli>(); }",
            "use clap::Parser; fn main() { vc_ui::try_parse_from::<Cli>(args); }",
            "use clap::Parser; fn main() { Date::parse(text); text.parse::<u32>(); toml::parse(); }",
            // the type's own function wins over the trait's
            "use clap::Parser; struct Env; impl Env { fn parse() -> Self { Env } } fn main() { Env::parse(); }",
            // clap's trait is not in scope
            "fn main() { Settings::parse(); }",
            "use clap::builder::TypedValueParser; fn main() { Settings::parse(); }",
            "fn main() { vc_ui::matches(cli); vc_ui::try_matches_from(cli, args); }",
            "struct Re; impl Re { fn get_matches(&self) {} } fn main() { re.get_matches(); }",
            "use clap::Parser; #[cfg(test)] mod tests { fn t() { Cli::try_parse_from([\"x\"]); } }",
        ] {
            assert_eq!(found(src), [], "{src}");
        }
    }
}
