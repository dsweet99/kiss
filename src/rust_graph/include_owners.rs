use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::imports::RustImports;
use crate::rust_include::{canonical_path, resolve_include_path};
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IncludeOwner {
    pub(crate) file: PathBuf,
    pub(crate) suffix: String,
}
pub(crate) type IncludeOwners = HashMap<PathBuf, IncludeOwner>;
pub(crate) fn include_owners(files: &[(PathBuf, RustImports)]) -> IncludeOwners {
    let scanned: HashSet<PathBuf> = files.iter().map(|(p, _)| canonical_path(p)).collect();
    let mut sorted: Vec<&(PathBuf, RustImports)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut direct: HashMap<PathBuf, (PathBuf, IncludeOwner)> = HashMap::new();
    for (path, imports) in sorted {
        let includer = canonical_path(path);
        for (suffix, lit, _) in &imports.include_spans {
            let target = canonical_path(&resolve_include_path(path, lit));
            if target != includer && scanned.contains(&target) {
                direct.entry(target).or_insert_with(|| {
                    let owner = IncludeOwner {
                        file: path.clone(),
                        suffix: suffix.clone(),
                    };
                    (includer.clone(), owner)
                });
            }
        }
    }
    direct
        .keys()
        .filter_map(|frag| root_owner(&direct, frag).map(|owner| (frag.clone(), owner)))
        .collect()
}

fn root_owner(
    direct: &HashMap<PathBuf, (PathBuf, IncludeOwner)>,
    fragment: &Path,
) -> Option<IncludeOwner> {
    let (mut owner_key, mut owner) = direct.get(fragment)?.clone();
    let mut seen: HashSet<PathBuf> = HashSet::from([fragment.to_path_buf()]);
    while let Some((parent_key, parent)) = direct.get(&owner_key) {
        if !seen.insert(owner_key.clone()) {
            return None;
        }
        owner = IncludeOwner {
            file: parent.file.clone(),
            suffix: join_suffix(&parent.suffix, &owner.suffix),
        };
        owner_key = parent_key.clone();
    }
    Some(owner)
}

pub(crate) fn join_suffix(outer: &str, inner: &str) -> String {
    match (outer.is_empty(), inner.is_empty()) {
        (true, _) => inner.to_string(),
        (_, true) => outer.to_string(),
        _ => format!("{outer}::{inner}"),
    }
}
pub(crate) fn module_view(
    files: &[(PathBuf, RustImports)],
    owners: &IncludeOwners,
) -> Vec<(PathBuf, RustImports)> {
    files
        .iter()
        .map(|(path, imports)| match owners.get(&canonical_path(path)) {
            Some(owner) => (owner.file.clone(), nest_under(imports, &owner.suffix)),
            None => (path.clone(), imports.clone()),
        })
        .collect()
}

fn nest_under(imports: &RustImports, outer: &str) -> RustImports {
    let mut out = imports.clone();
    if outer.is_empty() {
        return out;
    }
    let nest = |s: &mut String| *s = join_suffix(outer, s);
    out.use_spans.iter_mut().for_each(|e| nest(&mut e.0));
    out.path_spans.iter_mut().for_each(|e| nest(&mut e.0));
    out.use_bindings.iter_mut().for_each(|e| nest(&mut e.0));
    out.inline_scopes.iter_mut().for_each(&nest);
    out.mod_spans.iter_mut().for_each(|e| nest(&mut e.0));
    out.include_spans.iter_mut().for_each(|e| nest(&mut e.0));
    out
}

#[cfg(test)]
#[path = "include_owners_test.rs"]
mod include_owners_test;
