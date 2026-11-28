use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use super::imports::RustImports;
use crate::rust_include::canonical_path;

pub(crate) struct PackageFiles<'a> {
    pub prefix: String,
    pub files: Cow<'a, [(PathBuf, RustImports)]>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PackageKey {
    manifest_dir: PathBuf,
    crate_name: String,
}

pub(crate) fn crate_name_from_manifest(manifest: &Path) -> Option<String> {
    let parsed: toml::Table = std::fs::read_to_string(manifest).ok()?.parse().ok()?;
    let name_in = |section: &str| {
        parsed
            .get(section)
            .and_then(|table| table.get("name"))
            .and_then(toml::Value::as_str)
            .map(str::to_string)
    };
    parsed.get("package")?;
    name_in("lib")
        .or_else(|| name_in("package"))
        .map(|name| name.replace('-', "_"))
}

struct PackageLookup {
    by_dir: HashMap<PathBuf, Option<PackageKey>>,
}

impl PackageLookup {
    fn package_of(&mut self, file: &Path) -> Option<PackageKey> {
        let canonical = canonical_path(file);
        let canonical = std::path::absolute(&canonical).unwrap_or(canonical);
        let mut visited: Vec<PathBuf> = Vec::new();
        let mut found = None;
        for dir in canonical.ancestors().skip(1) {
            if let Some(hit) = self.by_dir.get(dir) {
                found = hit.clone();
                break;
            }
            visited.push(dir.to_path_buf());
            let manifest = dir.join("Cargo.toml");
            if let Some(crate_name) = manifest
                .is_file()
                .then(|| crate_name_from_manifest(&manifest))
                .flatten()
            {
                found = Some(PackageKey {
                    manifest_dir: dir.to_path_buf(),
                    crate_name,
                });
                break;
            }
        }
        for dir in visited {
            self.by_dir.insert(dir, found.clone());
        }
        found
    }
}

fn unique_prefixes(keys: &[Option<PackageKey>]) -> BTreeMap<Option<PackageKey>, String> {
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut out = BTreeMap::new();
    for key in keys {
        let Some(package) = key else {
            out.insert(None, String::new());
            continue;
        };
        let count = used.entry(package.crate_name.clone()).or_default();
        *count += 1;
        let name = if *count == 1 {
            package.crate_name.clone()
        } else {
            format!("{}_{count}", package.crate_name)
        };
        out.insert(key.clone(), format!("{name}."));
    }
    out
}

pub(crate) fn partition_by_package(files: &[(PathBuf, RustImports)]) -> Vec<PackageFiles<'_>> {
    let mut lookup = PackageLookup {
        by_dir: HashMap::new(),
    };
    let keys: Vec<Option<PackageKey>> = files.iter().map(|(p, _)| lookup.package_of(p)).collect();
    if keys.iter().all(|key| *key == keys[0]) {
        return vec![PackageFiles {
            prefix: String::new(),
            files: Cow::Borrowed(files),
        }];
    }
    let owners = super::include_owners::include_owners(files);
    let mut grouped: BTreeMap<Option<PackageKey>, Vec<usize>> = BTreeMap::new();
    for (i, (path, _)) in files.iter().enumerate() {
        let key = match owners.get(&canonical_path(path)) {
            Some(owner) => lookup.package_of(&owner.file),
            None => keys[i].clone(),
        };
        grouped.entry(key).or_default().push(i);
    }
    let distinct: Vec<Option<PackageKey>> = grouped.keys().cloned().collect();
    let prefixes = unique_prefixes(&distinct);
    grouped
        .into_iter()
        .map(|(key, members)| PackageFiles {
            prefix: prefixes[&key].clone(),
            files: Cow::Owned(members.into_iter().map(|i| files[i].clone()).collect()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn entry(path: PathBuf) -> (PathBuf, RustImports) {
        (path, super::super::extract_rust_imports(&syn::parse_file("").unwrap()))
    }

    #[test]
    fn single_package_keeps_unprefixed_borrowed_files() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("Cargo.toml"), "[package]\nname = \"solo\"\n");
        let lib = tmp.path().join("src/lib.rs");
        write(&lib, "");
        let files = vec![entry(lib)];
        let parts = partition_by_package(&files);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].prefix, "");
        assert!(matches!(parts[0].files, Cow::Borrowed(_)));
    }

    #[test]
    fn workspace_members_get_lib_name_prefixes() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("Cargo.toml"), "[workspace]\nmembers = [\"a\", \"b\"]\n");
        write(&tmp.path().join("a/Cargo.toml"), "[package]\nname = \"crate-a\"\n");
        write(
            &tmp.path().join("b/Cargo.toml"),
            "[package]\nname = \"crate-b\"\n[lib]\nname = \"bee\"\n",
        );
        let a = tmp.path().join("a/src/error.rs");
        let b = tmp.path().join("b/src/error.rs");
        write(&a, "");
        write(&b, "");
        let files = vec![entry(a), entry(b)];
        let prefixes: Vec<String> = partition_by_package(&files)
            .into_iter()
            .map(|p| p.prefix)
            .collect();
        assert_eq!(prefixes, vec!["crate_a.".to_string(), "bee.".to_string()]);
    }

    #[test]
    fn same_crate_name_in_two_places_is_disambiguated() {
        let keys = vec![
            Some(PackageKey {
                manifest_dir: PathBuf::from("/x"),
                crate_name: "core".into(),
            }),
            Some(PackageKey {
                manifest_dir: PathBuf::from("/y"),
                crate_name: "core".into(),
            }),
        ];
        let prefixes: Vec<String> = unique_prefixes(&keys).into_values().collect();
        assert_eq!(prefixes, vec!["core.".to_string(), "core_2.".to_string()]);
    }
}
