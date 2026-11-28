use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[derive(Default)]
pub struct EntryIndex {
    manifests: HashMap<PathBuf, Option<Manifest>>,
    pyprojects: HashMap<PathBuf, Option<Vec<(PathBuf, String)>>>,
}

#[derive(Clone)]
struct Manifest {
    dir: PathBuf,
    bins: Vec<(PathBuf, String)>,
}

fn read_toml(path: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(path).ok()?.parse().ok()
}

fn manifest_bins(dir: &Path, table: &toml::Table) -> Vec<(PathBuf, String)> {
    let Some(bins) = table.get("bin").and_then(toml::Value::as_array) else {
        return Vec::new();
    };
    bins.iter()
        .filter_map(|bin| {
            let path = bin.get("path")?.as_str()?;
            let name = bin.get("name")?.as_str()?;
            Some((canonical(&dir.join(path)), name.to_string()))
        })
        .collect()
}

fn script_modules(table: &toml::Table) -> Vec<(PathBuf, String)> {
    let Some(scripts) = table
        .get("project")
        .and_then(|p| p.get("scripts"))
        .and_then(toml::Value::as_table)
    else {
        return Vec::new();
    };
    scripts
        .iter()
        .filter_map(|(name, target)| {
            let module = target.as_str()?.split(':').next()?.trim();
            Some((module.split('.').collect::<PathBuf>(), name.clone()))
        })
        .collect()
}

fn nearest<T: Clone>(
    cache: &mut HashMap<PathBuf, Option<T>>,
    file: &Path,
    load: impl Fn(&Path) -> Option<T>,
) -> Option<T> {
    let file = canonical(file);
    let mut visited = Vec::new();
    let mut found = None;
    for dir in file.ancestors().skip(1) {
        if let Some(hit) = cache.get(dir) {
            found.clone_from(hit);
            break;
        }
        visited.push(dir.to_path_buf());
        if let Some(value) = load(dir) {
            found = Some(value);
            break;
        }
    }
    for dir in visited {
        cache.insert(dir, found.clone());
    }
    found
}

fn load_manifest(dir: &Path) -> Option<Manifest> {
    let table = read_toml(&dir.join("Cargo.toml"))?;
    table.get("package")?;
    Some(Manifest {
        dir: dir.to_path_buf(),
        bins: manifest_bins(dir, &table),
    })
}

fn load_pyproject(dir: &Path) -> Option<Vec<(PathBuf, String)>> {
    read_toml(&dir.join("pyproject.toml")).map(|table| script_modules(&table))
}

fn has_line_starting(source: &str, prefixes: &[&str]) -> bool {
    source
        .lines()
        .map(str::trim_start)
        .any(|line| prefixes.iter().any(|p| line.starts_with(p)))
}

fn python_file_matches_module(path: &Path, module: &Path) -> bool {
    path.with_extension("").ends_with(module)
        || (path.file_stem().is_some_and(|s| s == "__init__")
            && path.parent().is_some_and(|dir| dir.ends_with(module)))
}

impl EntryIndex {
    pub fn rust_entry(&mut self, path: &Path, source: &str) -> Option<String> {
        if has_line_starting(source, &["#[pymodule]", "#[pyo3::pymodule]"]) {
            return Some("Python extension module".to_string());
        }
        let canonical = canonical(path);
        let manifest = nearest(&mut self.manifests, path, load_manifest)?;
        if let Some((_, name)) = manifest.bins.iter().find(|(p, _)| *p == canonical) {
            return Some(format!("binary `{name}`"));
        }
        let src = manifest.dir.join("src");
        if canonical == src.join("main.rs") {
            return Some("binary".to_string());
        }
        if canonical.parent() == Some(src.join("bin").as_path()) {
            let stem = canonical.file_stem()?.to_string_lossy();
            return Some(format!("binary `{stem}`"));
        }
        (canonical == src.join("lib.rs")).then(|| "library root".to_string())
    }

    pub fn python_entry(&mut self, path: &Path, source: &str) -> Option<String> {
        let canonical = canonical(path);
        let scripts = nearest(&mut self.pyprojects, path, load_pyproject).unwrap_or_default();
        if let Some((_, name)) = scripts
            .iter()
            .find(|(module, _)| python_file_matches_module(&canonical, module))
        {
            return Some(format!("console script `{name}`"));
        }
        if canonical.file_stem().is_some_and(|s| s == "__main__") {
            return Some("`python -m` entry".to_string());
        }
        let guards = ["if __name__ == \"__main__\"", "if __name__ == '__main__'"];
        has_line_starting(source, &guards).then(|| "script (`__main__` guard)".to_string())
    }
}
