use std::collections::HashMap;

use syn::{Item, UseTree};

use super::path_refs::with_last;

pub(crate) type UseBinding = (String, String, Vec<String>);

pub(crate) const GLOB: &str = "*";

#[derive(Default)]
pub(crate) struct ScopeBindings {
    pub names: HashMap<String, Vec<String>>,
    pub globs: Vec<Vec<String>>,
}

pub(crate) type ModuleBindings = HashMap<String, ScopeBindings>;

pub(crate) fn collect_use_bindings(ast: &syn::File) -> Vec<UseBinding> {
    let mut out = Vec::new();
    collect_items(&ast.items, &mut Vec::new(), &mut out);
    out
}

pub(crate) fn collect_inline_scopes(ast: &syn::File) -> Vec<String> {
    let mut out = Vec::new();
    inline_scopes(&ast.items, &mut Vec::new(), &mut out);
    out
}

fn inline_scopes(items: &[Item], suffix: &mut Vec<String>, out: &mut Vec<String>) {
    for item in items {
        if let Item::Mod(module) = item
            && let Some((_, inner)) = &module.content
        {
            suffix.push(module.ident.to_string());
            out.push(suffix.join("::"));
            inline_scopes(inner, suffix, out);
            suffix.pop();
        }
    }
}

fn collect_items(items: &[Item], suffix: &mut Vec<String>, out: &mut Vec<UseBinding>) {
    for item in items {
        match item {
            Item::Use(use_item) => {
                let scope = suffix.join("::");
                bind_use_tree(&use_item.tree, &mut Vec::new(), &mut |name, path| {
                    out.push((scope.clone(), name, path));
                });
            }
            Item::Mod(module) => {
                if let Some((_, inner)) = &module.content {
                    suffix.push(module.ident.to_string());
                    collect_items(inner, suffix, out);
                    suffix.pop();
                }
            }
            _ => {}
        }
    }
}

fn bind_use_tree(tree: &UseTree, prefix: &mut Vec<String>, push: &mut impl FnMut(String, Vec<String>)) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            bind_use_tree(&path.tree, prefix, push);
            prefix.pop();
        }
        UseTree::Name(name) => bind_name(prefix, &name.ident, &name.ident, push),
        UseTree::Rename(rename) => bind_name(prefix, &rename.ident, &rename.rename, push),
        UseTree::Glob(_) => push(GLOB.to_string(), prefix.clone()),
        UseTree::Group(group) => {
            for item in &group.items {
                bind_use_tree(item, prefix, push);
            }
        }
    }
}

fn bind_name(
    prefix: &[String],
    ident: &syn::Ident,
    bound: &syn::Ident,
    push: &mut impl FnMut(String, Vec<String>),
) {
    let path = with_last(prefix, ident);
    let name = if ident == "self" && bound == "self" {
        path.last().cloned()
    } else {
        Some(bound.to_string())
    };
    if let Some(name) = name.filter(|n| n != "_" && n != "self") {
        push(name, path);
    }
}

pub(crate) fn scope_name(module: &str, suffix: &str) -> String {
    let inner = suffix.replace("::", ".");
    match (matches!(module, "lib" | "main" | "build"), inner.is_empty()) {
        (_, true) => module.to_string(),
        (true, false) => inner,
        (false, false) => format!("{module}.{inner}"),
    }
}


#[cfg(test)]
mod module_bindings_test {
    use super::{collect_inline_scopes, collect_use_bindings, scope_name};

    fn binds(src: &str) -> Vec<(String, String, String)> {
        collect_use_bindings(&syn::parse_file(src).unwrap())
            .into_iter()
            .map(|(scope, name, path)| (scope, name, path.join("::")))
            .collect()
    }

    #[test]
    fn names_renames_self_and_globs_are_bound() {
        let got = binds("pub use crate::a::{B, c as d, e::{self}, f::*}; fn g() { use crate::z::Y; }");
        let want = [
            ("", "B", "crate::a::B"),
            ("", "d", "crate::a::c"),
            ("", "e", "crate::a::e"),
            ("", "*", "crate::a::f"),
        ];
        let want: Vec<(String, String, String)> = want
            .iter()
            .map(|(s, n, p)| ((*s).to_string(), (*n).to_string(), (*p).to_string()))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn inline_modules_bind_in_their_own_scope() {
        let got = binds("pub mod facade { pub use crate::x::*; }");
        assert_eq!(got, vec![("facade".into(), "*".into(), "crate::x".into())]);
    }

    #[test]
    fn inline_scopes_include_nested_and_use_free_modules() {
        let ast = syn::parse_file("pub mod g { pub const X: u8 = 0; pub mod h {} } mod f;").unwrap();
        assert_eq!(collect_inline_scopes(&ast), vec!["g".to_string(), "g::h".to_string()]);
    }

    #[test]
    fn scope_names_join_module_and_inline_suffix() {
        assert_eq!(scope_name("lib", ""), "lib");
        assert_eq!(scope_name("lib", "facade"), "facade");
        assert_eq!(scope_name("a.b", "c::d"), "a.b.c.d");
    }
}
