use std::collections::{HashMap, HashSet};

#[cfg(test)]
use crate::graph::DependencyGraph;

pub(crate) fn qualify_child_module(parent_module: &str, child: &str) -> String {
    if matches!(parent_module, "lib" | "main" | "build") {
        child.to_string()
    } else {
        format!("{parent_module}.{child}")
    }
}

use super::module_bindings::ModuleBindings;

const MAX_BINDING_HOPS: usize = 8;

fn is_crate_root(module: &str) -> bool {
    matches!(module, "lib" | "main" | "build")
}

fn module_segments(module: &str, suffix: &str) -> Vec<String> {
    let mut segs: Vec<String> = if is_crate_root(module) {
        Vec::new()
    } else {
        module.split('.').map(str::to_string).collect()
    };
    segs.extend(suffix.split("::").filter(|s| !s.is_empty()).map(str::to_string));
    segs
}

pub(crate) struct PathResolver<'a> {
    pub internal_modules: &'a HashSet<String>,
    pub bindings: &'a ModuleBindings,
    pub to_node: &'a HashMap<String, String>,
    pub crate_names: &'a HashSet<String>,
}

impl PathResolver<'_> {
    pub(crate) fn resolve(&self, file_module: &str, suffix: &str, segments: &[String]) -> Option<String> {
        self.resolve_hops(file_module, suffix, segments, MAX_BINDING_HOPS)
            .filter(|target| target != file_module)
            .and_then(|target| self.node_for(&target))
    }

    fn node_for(&self, logical: &str) -> Option<String> {
        let mut segs: Vec<&str> = logical.split('.').collect();
        while !segs.is_empty() {
            if let Some(node) = self.to_node.get(&segs.join(".")) {
                return Some(node.clone());
            }
            segs.pop();
        }
        self.crate_root().and_then(|root| self.to_node.get(&root).cloned())
    }

    fn resolve_hops(&self, module: &str, suffix: &str, segments: &[String], hops: usize) -> Option<String> {
        let abs = self.absolute_segments(module, suffix, segments, hops)?;
        let (owner, rest) = self.deepest_module(&abs)?;
        let Some(name) = rest.first().filter(|_| hops > 0) else {
            return Some(owner);
        };
        if let Some(path) = self.binding(&owner, name) {
            let mut next = path.clone();
            next.extend(rest[1..].iter().cloned());
            return self.resolve_hops(&owner, "", &next, hops - 1);
        }
        self.through_globs(&owner, &rest, hops - 1).or(Some(owner))
    }

    fn through_globs(&self, owner: &str, rest: &[String], hops: usize) -> Option<String> {
        let globs = self.bindings.get(owner).map(|scope| scope.globs.as_slice())?;
        globs.iter().find_map(|glob| {
            let mut next = glob.clone();
            next.extend(rest.iter().cloned());
            self.resolve_hops(owner, "", &next, hops)
                .filter(|target| target != owner)
        })
    }

    fn binding(&self, module: &str, name: &str) -> Option<&Vec<String>> {
        self.bindings.get(module).and_then(|scope| scope.names.get(name))
    }

    fn absolute_segments(
        &self,
        module: &str,
        suffix: &str,
        segments: &[String],
        hops: usize,
    ) -> Option<Vec<String>> {
        let first = segments.first()?;
        let base = module_segments(module, suffix);
        match first.as_str() {
            "crate" => Some(segments[1..].to_vec()),
            "self" | "super" => relative_segments(base, segments),
            name if self.crate_names.contains(name) => Some(segments[1..].to_vec()),
            _ => {
                let mut child = base;
                child.push(first.clone());
                if segments.len() > 1 && self.internal_modules.contains(&child.join(".")) {
                    child.extend(segments[1..].iter().cloned());
                    return Some(child);
                }
                let scope = super::module_bindings::scope_name(module, suffix);
                if let Some(bound) = self.binding(&scope, first).filter(|_| hops > 0) {
                    let mut next = bound.clone();
                    next.extend(segments[1..].iter().cloned());
                    return self.absolute_segments(&scope, "", &next, hops - 1);
                }
                (segments.len() > 1 && self.internal_modules.contains(first.as_str()))
                    .then(|| segments.to_vec())
            }
        }
    }

    fn deepest_module(&self, abs: &[String]) -> Option<(String, Vec<String>)> {
        (1..=abs.len())
            .rev()
            .find_map(|k| {
                let name = abs[..k].join(".");
                self.internal_modules
                    .contains(&name)
                    .then(|| (name, abs[k..].to_vec()))
            })
            .or_else(|| self.crate_root().map(|root| (root, abs.to_vec())))
    }

    fn crate_root(&self) -> Option<String> {
        ["lib", "main"]
            .into_iter()
            .find(|root| self.internal_modules.contains(*root))
            .map(str::to_string)
    }
}

fn relative_segments(mut abs: Vec<String>, segments: &[String]) -> Option<Vec<String>> {
    let mut rest = segments;
    while let Some(head) = rest.first() {
        match head.as_str() {
            "super" => {
                abs.pop()?;
            }
            "self" => {}
            _ => break,
        }
        rest = &rest[1..];
    }
    abs.extend(rest.iter().cloned());
    Some(abs)
}

pub(crate) fn resolve_import_targets(
    import: &str,
    module_name: &str,
    internal_modules: &HashSet<String>,
    bare_to_qualified: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    if internal_modules.contains(import) {
        return vec![import.to_string()];
    }
    let Some(qualified_names) = bare_to_qualified.get(import) else {
        return Vec::new();
    };
    qualified_names
        .iter()
        .filter(|qualified| *qualified != module_name)
        .cloned()
        .collect()
}

#[cfg(test)]
pub(crate) fn resolve_import(
    import: &str,
    module_name: &str,
    internal_modules: &HashSet<String>,
    bare_to_qualified: &HashMap<String, Vec<String>>,
    graph: &mut DependencyGraph,
) {
    for target in resolve_import_targets(import, module_name, internal_modules, bare_to_qualified) {
        graph.add_dependency(module_name, &target);
    }
}
