use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::imports::{RustImports, qualified_rust_module_name};
use super::module_bindings::{GLOB, ModuleBindings, scope_name};
use crate::rust_include::{canonical_path, resolve_include_path};

pub(crate) struct LogicalNames {
    pub by_node: HashMap<String, String>,
    pub to_node: HashMap<String, String>,
}

pub(crate) fn logical_module_names(files: &[(PathBuf, RustImports)]) -> LogicalNames {
    let node_by_path: HashMap<PathBuf, String> = files
        .iter()
        .map(|(path, _)| (canonical_path(path), qualified_rust_module_name(path)))
        .collect();
    let mut by_node: HashMap<String, String> = node_by_path
        .values()
        .map(|name| (name.clone(), name.clone()))
        .collect();
    let mut labels = Labels {
        declared: normally_declared(files),
        aliases: HashMap::new(),
    };
    for _ in 0..files.len().clamp(1, 64) {
        if !relabel_path_children(files, &node_by_path, &mut by_node, &mut labels) {
            break;
        }
    }
    let mut to_node = labels.aliases;
    for (node, logical) in &by_node {
        to_node.insert(logical.clone(), node.clone());
    }
    LogicalNames { by_node, to_node }
}

struct Labels {
    declared: HashSet<String>,
    aliases: HashMap<String, String>,
}

fn normally_declared(files: &[(PathBuf, RustImports)]) -> HashSet<String> {
    let mut out = HashSet::new();
    for (path, imports) in files {
        let parent = qualified_rust_module_name(path);
        for (suffix, child, path_lit, _) in &imports.mod_spans {
            if path_lit.is_none() {
                out.insert(child_logical_name(&parent, suffix, child));
            }
        }
    }
    out
}

fn relabel_path_children(
    files: &[(PathBuf, RustImports)],
    node_by_path: &HashMap<PathBuf, String>,
    by_node: &mut HashMap<String, String>,
    labels: &mut Labels,
) -> bool {
    let mut changed = false;
    for (path, imports) in files {
        let Some(parent) = by_node.get(&qualified_rust_module_name(path)).cloned() else {
            continue;
        };
        for (suffix, child, path_lit, _) in &imports.mod_spans {
            let Some(lit) = path_lit else { continue };
            let target = canonical_path(&resolve_include_path(path, lit));
            let Some(target_node) = node_by_path.get(&target) else {
                continue;
            };
            let wanted = child_logical_name(&parent, suffix, child);
            if labels.declared.contains(target_node) {
                labels.aliases.insert(wanted, target_node.clone());
            } else if by_node.get(target_node) != Some(&wanted) {
                by_node.insert(target_node.clone(), wanted);
                changed = true;
            }
        }
    }
    changed
}

pub(crate) fn lib_crate_names(files: &[(PathBuf, RustImports)]) -> HashSet<String> {
    files
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|n| n == "lib.rs"))
        .filter_map(|(path, _)| lib_name_for_root(path))
        .collect()
}

fn lib_name_for_root(lib_rs: &Path) -> Option<String> {
    let manifest = lib_rs
        .ancestors()
        .map(|dir| dir.join("Cargo.toml"))
        .find(|candidate| candidate.is_file())?;
    let parsed: toml::Table = std::fs::read_to_string(manifest).ok()?.parse().ok()?;
    let from = |section: &str| {
        parsed
            .get(section)
            .and_then(|table| table.get("name"))
            .and_then(toml::Value::as_str)
            .map(str::to_string)
    };
    from("lib")
        .or_else(|| from("package"))
        .map(|name| name.replace('-', "_"))
}

fn child_logical_name(parent: &str, suffix: &str, child: &str) -> String {
    let mut segs: Vec<&str> = if matches!(parent, "lib" | "main" | "build") {
        Vec::new()
    } else {
        parent.split('.').collect()
    };
    segs.extend(suffix.split("::").filter(|s| !s.is_empty()));
    segs.push(child);
    segs.join(".")
}

pub(crate) fn module_bindings(
    files: &[(PathBuf, RustImports)],
    logical_by_node: &HashMap<String, String>,
) -> ModuleBindings {
    let mut out = ModuleBindings::new();
    for (path, imports) in files {
        let node = qualified_rust_module_name(path);
        let module = logical_by_node.get(&node).cloned().unwrap_or(node);
        for suffix in &imports.inline_scopes {
            out.entry(scope_name(&module, suffix)).or_default();
        }
        for (suffix, name, segments) in &imports.use_bindings {
            let scope = out.entry(scope_name(&module, suffix)).or_default();
            if name == GLOB {
                scope.globs.push(segments.clone());
            } else {
                scope.names.entry(name.clone()).or_insert_with(|| segments.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod logical_names_test {
    use super::child_logical_name;

    #[test]
    fn child_names_follow_the_declaring_module() {
        assert_eq!(child_logical_name("lib", "", "a"), "a");
        assert_eq!(child_logical_name("out.hook", "", "exec"), "out.hook.exec");
        assert_eq!(child_logical_name("out", "inner", "x"), "out.inner.x");
    }
}
