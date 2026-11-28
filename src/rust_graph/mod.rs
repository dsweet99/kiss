use crate::code_roles::{SourceRoleIndex, SourceSpan, contexts_for_span};
use crate::graph::{ContextDependencyGraph, DependencyGraph, EdgeOrigin};
use crate::rust_parsing::ParsedRustFile;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
mod extract_imports;
mod imports;
mod include_graph;
mod include_owners;
mod logical_names;
mod module_bindings;
mod path_refs;
mod resolve;
mod use_binds;

pub(crate) use imports::{RustImports, extract_rust_imports, qualified_rust_module_name};
pub(crate) use use_binds::collect_file_use_binds;

#[cfg(test)]
pub(crate) use extract_imports::collect_use_paths;

#[cfg(test)]
pub(crate) use resolve::{qualify_child_module, resolve_import};

#[cfg(test)]
pub(crate) use extract_imports::{
    extract_imports_from_block, extract_imports_from_expr, extract_imports_from_items,
};

pub(crate) use include_graph::include_graph_from_literals;
pub use include_graph::{IncludeGraph, build_include_graph, expand_rust_files};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reference_tests;


pub fn build_rust_dependency_graph(parsed_files: &[&ParsedRustFile]) -> DependencyGraph {
    build_rust_dependency_graph_with_roles(parsed_files, None)
}

pub fn build_rust_dependency_graph_with_roles(
    parsed_files: &[&ParsedRustFile],
    roles: Option<&SourceRoleIndex>,
) -> DependencyGraph {
    match roles {
        Some(roles) => build_rust_context_graph(parsed_files, roles).production_view(),
        None => build_rust_context_graph(parsed_files, &SourceRoleIndex::empty()).production_view(),
    }
}

pub fn build_rust_context_graph(
    parsed_files: &[&ParsedRustFile],
    roles: &SourceRoleIndex,
) -> ContextDependencyGraph {
    let owned: Vec<(PathBuf, RustImports)> = parsed_files
        .iter()
        .map(|parsed| (parsed.path.clone(), extract_rust_imports(&parsed.ast)))
        .collect();
    context_graph_from_imports(&owned, roles)
}

pub(crate) fn context_graph_from_imports(
    files: &[(PathBuf, RustImports)],
    roles: &SourceRoleIndex,
) -> ContextDependencyGraph {
    let mut ctx = ContextDependencyGraph::empty();
    ctx.use_reference_cycles();
    let owners = include_owners::include_owners(files);
    let named = include_owners::module_view(files, &owners);
    let mut internal_modules = HashSet::new();
    let mut bare_to_qualified: HashMap<String, Vec<String>> = HashMap::new();
    for (path, _) in files {
        let key = crate::rust_include::canonical_path(path);
        if let Some(owner) = owners.get(&key) {
            let module = qualified_rust_module_name(&owner.file);
            crate::graph::alias_path_to_module(&mut ctx, key, &qualify_owner(&module, &owner.suffix));
            continue;
        }
        register_module_path(
            &mut ctx,
            path,
            roles,
            &mut internal_modules,
            &mut bare_to_qualified,
        );
    }
    let logical = logical_names::logical_module_names(&named);
    let bindings = logical_names::module_bindings(&named, &logical.by_node);
    let mut logical_modules: HashSet<String> = logical.to_node.keys().cloned().collect();
    logical_modules.extend(bindings.keys().cloned());
    let crate_names = logical_names::lib_crate_names(files);
    let index = ModuleIndex {
        internal_modules: &internal_modules,
        bare_to_qualified: &bare_to_qualified,
        bindings: &bindings,
        logical: &logical,
        logical_modules: &logical_modules,
        crate_names: &crate_names,
        owners: &owners,
    };
    for ((path, _), (module_path, imports)) in files.iter().zip(&named) {
        OriginEnv {
            ctx: &mut ctx,
            path,
            node_path: crate::rust_include::canonical_path(module_path),
            module_name: qualified_rust_module_name(module_path),
            roles,
            index: &index,
        }
        .add_imports(imports);
    }
    ctx
}

struct ModuleIndex<'a> {
    internal_modules: &'a HashSet<String>,
    bare_to_qualified: &'a HashMap<String, Vec<String>>,
    bindings: &'a module_bindings::ModuleBindings,
    logical: &'a logical_names::LogicalNames,
    logical_modules: &'a HashSet<String>,
    crate_names: &'a HashSet<String>,
    owners: &'a include_owners::IncludeOwners,
}

fn register_module_path(
    ctx: &mut ContextDependencyGraph,
    path: &Path,
    roles: &SourceRoleIndex,
    internal_modules: &mut HashSet<String>,
    bare_to_qualified: &mut HashMap<String, Vec<String>>,
) {
    let qualified = qualified_rust_module_name(path);
    let bare = path.file_stem().map_or_else(
        || String::from("unknown"),
        |s| s.to_string_lossy().into_owned(),
    );
    internal_modules.insert(qualified.clone());
    bare_to_qualified
        .entry(bare)
        .or_default()
        .push(qualified.clone());
    ctx.register_module(&qualified, crate::rust_include::canonical_path(path), roles);
}

struct OriginEnv<'a> {
    ctx: &'a mut ContextDependencyGraph,
    path: &'a Path,
    node_path: PathBuf,
    module_name: String,
    roles: &'a SourceRoleIndex,
    index: &'a ModuleIndex<'a>,
}

impl OriginEnv<'_> {
    fn add_imports(&mut self, imports: &RustImports) {
        self.includes(&imports.include_spans);
        self.mods(&imports.mod_spans);
        self.uses(&imports.use_spans);
        self.paths(&imports.path_spans);
    }

    fn includes(&mut self, include_spans: &[(String, String, SourceSpan)]) {
        for (suffix, lit, span) in include_spans {
            let from = qualify_owner(&self.module_name, suffix);
            self.ensure(&from, *span);
            let target = crate::rust_include::resolve_include_path(self.path, lit);
            let key = crate::rust_include::canonical_path(&target);
            if self.index.owners.contains_key(&key) {
                continue;
            }
            if let Some(child_module) = self.ctx.inner().path_to_module.get(&key).cloned() {
                self.edge(&from, &child_module, *span);
                self.reference(&from, &child_module, *span);
            }
        }
    }

    fn mods(&mut self, mod_spans: &[(String, String, Option<String>, SourceSpan)]) {
        for (suffix, child, path_lit, span) in mod_spans {
            let from = qualify_owner(&self.module_name, suffix);
            self.ensure(&from, *span);
            if let Some(lit) = path_lit {
                let target = crate::rust_include::resolve_include_path(self.path, lit);
                let key = crate::rust_include::canonical_path(&target);
                if let Some(child_module) = self.ctx.inner().path_to_module.get(&key).cloned() {
                    self.edge(&from, &child_module, *span);
                }
                continue;
            }
            let expected = resolve::qualify_child_module(&from, child);
            if self.index.internal_modules.contains(&expected) {
                self.edge(&from, &expected, *span);
            } else {
                self.emit_resolved(&from, child, *span);
            }
        }
    }

    fn uses(&mut self, use_spans: &[(String, String, SourceSpan)]) {
        for (suffix, import, span) in use_spans {
            let from = qualify_owner(&self.module_name, suffix);
            self.emit_resolved(&from, import, *span);
        }
    }

    fn paths(&mut self, path_spans: &[path_refs::PathRef]) {
        for (suffix, segments, span) in path_spans {
            let resolver = resolve::PathResolver {
                internal_modules: self.index.logical_modules,
                bindings: self.index.bindings,
                to_node: &self.index.logical.to_node,
                crate_names: self.index.crate_names,
            };
            let logical_name = self
                .index
                .logical
                .by_node
                .get(&self.module_name)
                .map_or(self.module_name.as_str(), String::as_str);
            if let Some(target) = resolver.resolve(logical_name, suffix, segments) {
                let from = qualify_owner(&self.module_name, suffix);
                self.ensure(&from, *span);
                self.reference(&from, &target, *span);
            }
        }
    }

    fn emit_resolved(&mut self, from: &str, import: &str, span: SourceSpan) {
        self.ensure(from, span);
        for target in resolve::resolve_import_targets(
            import,
            &self.module_name,
            self.index.internal_modules,
            self.index.bare_to_qualified,
        ) {
            self.edge(from, &target, span);
        }
    }

    fn ensure(&mut self, from: &str, span: SourceSpan) {
        let contexts = contexts_for_span(self.roles, self.path, span);
        self.ctx
            .ensure_named_node(from, self.node_path.clone(), contexts);
    }

    fn reference(&mut self, from: &str, to: &str, span: SourceSpan) {
        self.ctx.record_reference(
            from,
            to,
            EdgeOrigin {
                source_span: span,
                contexts: contexts_for_span(self.roles, self.path, span),
            },
        );
    }

    fn edge(&mut self, from: &str, to: &str, span: SourceSpan) {
        self.ctx.record_origin(
            from,
            to,
            EdgeOrigin {
                source_span: span,
                contexts: contexts_for_span(self.roles, self.path, span),
            },
        );
    }
}

fn qualify_owner(file_module: &str, suffix: &str) -> String {
    if suffix.is_empty() {
        file_module.to_string()
    } else {
        format!("{file_module}::{suffix}")
    }
}




