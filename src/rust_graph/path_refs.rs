use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Expr, Token, UseTree};

use crate::code_roles::SourceSpan;

pub(crate) type PathRef = (String, Vec<String>, SourceSpan);

pub(crate) fn collect_path_refs(ast: &syn::File) -> Vec<PathRef> {
    let mut visitor = PathRefVisitor {
        suffix: Vec::new(),
        out: Vec::new(),
    };
    visitor.visit_file(ast);
    visitor.out
}

struct PathRefVisitor {
    suffix: Vec<String>,
    out: Vec<PathRef>,
}

impl PathRefVisitor {
    fn push(&mut self, segments: Vec<String>, span: SourceSpan) {
        if !segments.is_empty() {
            self.out.push((self.suffix.join("::"), segments, span));
        }
    }
}


impl<'ast> Visit<'ast> for PathRefVisitor {
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if node.content.is_none() {
            return;
        }
        self.suffix.push(node.ident.to_string());
        syn::visit::visit_item_mod(self, node);
        self.suffix.pop();
    }

    fn visit_visibility(&mut self, _node: &'ast syn::Visibility) {}

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if !matches!(node.vis, syn::Visibility::Inherited) {
            return;
        }
        let span = SourceSpan::of_syn(node);
        let mut paths = Vec::new();
        expand_use_tree(&node.tree, &mut Vec::new(), &mut paths);
        for segments in paths.into_iter().filter(|segments| !segments.is_empty()) {
            self.out.push((self.suffix.join("::"), segments, span));
        }
    }

    fn visit_path(&mut self, node: &'ast syn::Path) {
        let segments = node.segments.iter().map(|s| s.ident.to_string()).collect();
        self.push(segments, SourceSpan::of_syn(node));
        syn::visit::visit_path(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        syn::visit::visit_macro(self, node);
        if let Ok(args) = node.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for arg in &args {
                self.visit_expr(arg);
            }
        }
    }
}

pub(crate) fn expand_use_tree(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            expand_use_tree(&path.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(name) => out.push(with_last(prefix, &name.ident)),
        UseTree::Rename(rename) => out.push(with_last(prefix, &rename.ident)),
        UseTree::Glob(_) => out.push(prefix.clone()),
        UseTree::Group(group) => {
            for item in &group.items {
                expand_use_tree(item, prefix, out);
            }
        }
    }
}

pub(crate) fn with_last(prefix: &[String], last: &syn::Ident) -> Vec<String> {
    let mut path = prefix.to_vec();
    let name = last.to_string();
    if name != "self" {
        path.push(name);
    }
    path
}

#[cfg(test)]
mod path_refs_test {
    use super::collect_path_refs;

    fn refs(src: &str) -> Vec<(String, String)> {
        collect_path_refs(&syn::parse_file(src).unwrap())
            .into_iter()
            .map(|(suffix, segs, _)| (suffix, segs.join("::")))
            .collect()
    }

    #[test]
    fn use_trees_expand_to_full_paths() {
        let got = refs("use crate::a::{b::C, d as e, self};\nuse super::f::*;\nuse std::io;");
        for want in ["crate::a::b::C", "crate::a::d", "crate::a", "super::f", "std::io"] {
            assert!(got.iter().any(|(_, p)| p == want), "{want} missing from {got:?}");
        }
    }

    #[test]
    fn inline_paths_in_bodies_types_and_macros_are_found() {
        let got = refs(
            "fn f(x: crate::t::T) -> u8 { let y = crate::a::g(); println!(\"{}\", super::m::h()); 0 }",
        );
        for want in ["crate::t::T", "crate::a::g", "super::m::h"] {
            assert!(got.iter().any(|(_, p)| p == want), "{want} missing from {got:?}");
        }
    }

    #[test]
    fn visibility_restrictions_are_not_references() {
        assert!(refs("pub(crate) fn f() {} pub(super) struct S; pub(in crate::a) fn g() {}").is_empty());
    }

    #[test]
    fn reexport_use_items_are_not_references() {
        assert!(refs("pub use crate::a::B; pub(crate) use super::c::D;").is_empty());
        assert_eq!(refs("use crate::a::B;").len(), 1);
    }

    #[test]
    fn inline_modules_record_their_suffix() {
        let got = refs("mod inner { use super::a::B; }");
        assert_eq!(got, vec![("inner".to_string(), "super::a::B".to_string())]);
    }
}
