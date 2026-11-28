use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kiss::Language;

#[derive(Clone, Debug, Default)]
pub(crate) struct TargetSelectionQuery {
    pub direct_python: BTreeSet<String>,
    pub direct_rust: BTreeSet<String>,
    pub python_files: BTreeSet<PathBuf>,
    pub rust_files: BTreeSet<PathBuf>,
    pub python_lines: BTreeMap<PathBuf, BTreeSet<u32>>,
    pub rust_lines: BTreeMap<PathBuf, BTreeSet<u32>>,
    pub(super) unresolved_python_test_module: bool,
    pub(super) unresolved_rust_test_module: bool,
}

impl TargetSelectionQuery {
    pub(crate) fn direct(&self, language: Language) -> &BTreeSet<String> {
        match language {
            Language::Python => &self.direct_python,
            Language::Rust => &self.direct_rust,
        }
    }

    pub(crate) fn source_files(&self, language: Language) -> Vec<PathBuf> {
        let (files, lines) = match language {
            Language::Python => (&self.python_files, &self.python_lines),
            Language::Rust => (&self.rust_files, &self.rust_lines),
        };
        files.iter().chain(lines.keys()).cloned().collect()
    }
}

pub(super) fn insert_direct(
    query: &mut TargetSelectionQuery,
    language: Language,
    selector: String,
) {
    match language {
        Language::Python => {
            query.direct_python.insert(selector);
        }
        Language::Rust => {
            query.direct_rust.insert(selector);
        }
    }
}

pub(super) fn insert_file(query: &mut TargetSelectionQuery, language: Language, abs: &Path) {
    match language {
        Language::Python => {
            query.python_files.insert(abs.to_path_buf());
        }
        Language::Rust => {
            query.rust_files.insert(abs.to_path_buf());
        }
    }
}

pub(super) fn insert_lines(
    query: &mut TargetSelectionQuery,
    language: Language,
    abs: &Path,
    lines: BTreeSet<u32>,
) {
    let map = match language {
        Language::Python => &mut query.python_lines,
        Language::Rust => &mut query.rust_lines,
    };
    map.entry(abs.to_path_buf()).or_default().extend(lines);
}

pub(super) fn repo_relative(repo_root: &Path, abs: &Path) -> Option<String> {
    super::super::python_nodeid_cache::repo_relative(repo_root, abs)
}

pub(super) fn language_label(language: Language) -> &'static str {
    super::super::language_label(language)
}
