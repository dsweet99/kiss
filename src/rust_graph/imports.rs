use std::path::Path;

use crate::code_roles::SourceSpan;

use super::module_bindings::{self, UseBinding};
use super::path_refs::{self, PathRef};
use super::extract_imports;

pub(crate) fn qualified_rust_module_name(path: &Path) -> String {
    use std::path::Component;

    let stem = path
        .file_stem()
        .map_or("unknown", |s| s.to_str().unwrap_or("unknown"));

    let mut dirs: Vec<String> = path
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| match c {
                    Component::Normal(os) => os.to_str().map(std::string::ToString::to_string),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if let Some(pos) = dirs.iter().rposition(|d| d == "src" || d == "tests") {
        dirs = dirs[(pos + 1)..].to_vec();
    } else if path.is_absolute() && dirs.len() > 2 {
        dirs = dirs[(dirs.len() - 2)..].to_vec();
    }

    if stem == "mod" {
        if dirs.is_empty() {
            return "mod".to_string();
        }
        return dirs.join(".");
    }

    if dirs.is_empty() {
        stem.to_string()
    } else {
        format!("{}.{}", dirs.join("."), stem)
    }
}

#[derive(Clone)]
pub(crate) struct RustImports {
    #[allow(dead_code)]
    pub(crate) use_roots: Vec<String>,
    #[allow(dead_code)]
    pub(crate) mod_decls: Vec<String>,
    pub(crate) include_literals: Vec<String>,
    pub(crate) use_spans: Vec<(String, String, SourceSpan)>,
    pub(crate) path_spans: Vec<PathRef>,
    pub(crate) use_bindings: Vec<UseBinding>,
    pub(crate) inline_scopes: Vec<String>,
    pub(crate) mod_spans: Vec<(String, String, Option<String>, SourceSpan)>,
    pub(crate) include_spans: Vec<(String, String, SourceSpan)>,
}

pub(crate) fn extract_rust_imports(ast: &syn::File) -> RustImports {
    let mut use_roots = Vec::new();
    let mut mod_decls = Vec::new();
    let mut include_literals = Vec::new();
    let mut use_spans = Vec::new();
    let mut mod_spans = Vec::new();
    let mut include_spans = Vec::new();
    extract_imports::extract_imports_from_items_skip(
        &ast.items,
        &mut extract_imports::ImportSink {
            use_roots: &mut use_roots,
            mod_decls: &mut mod_decls,
            include_literals: &mut include_literals,
            use_spans: &mut use_spans,
            mod_spans: &mut mod_spans,
            include_spans: &mut include_spans,
            module_suffix: String::new(),
        },
    );
    RustImports {
        use_roots,
        mod_decls,
        include_literals,
        use_spans,
        path_spans: path_refs::collect_path_refs(ast),
        use_bindings: module_bindings::collect_use_bindings(ast),
        inline_scopes: module_bindings::collect_inline_scopes(ast),
        mod_spans,
        include_spans,
    }
}

#[cfg(test)]
mod touch_witness {
    use super::*;

    impl RustImports {
        fn witness() -> Self {
            Self {
                use_roots: vec![],
                mod_decls: vec![],
                include_literals: vec![],
                use_spans: vec![],
                path_spans: vec![],
                use_bindings: vec![],
                inline_scopes: vec![],
                mod_spans: vec![],
                include_spans: vec![],
            }
        }
    }

    #[test]
    fn witness_rust_imports() {
        let _ = RustImports::witness();
        let parsed = syn::parse_file("use std;").unwrap();
        let imports = extract_rust_imports(&parsed);
        assert_eq!(imports.use_roots, vec!["std".to_string()]);
    }
}
