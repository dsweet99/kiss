use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use kiss::code_roles::is_test_only_file;

#[path = "runners/decision.rs"]
mod decision;
#[cfg(test)]
pub(crate) use decision::combined_selectors;
pub(crate) use decision::{
    ChangedTestSelectors, changed_test_selectors_by_language, split_source_paths,
};
pub(crate) use decision::{CombinedSelectorInput, SelectorPlan, combined_selectors_with_direct};

pub use crate::test_runner::lang_rust::rust_enumerate::enumerate_workspace_rust_selectors;
pub(crate) use crate::test_runner::lang_rust::rust_enumerate::{
    rust_logical_to_kiss_test_ids, universe_rust_selectors_for_file,
};

pub(crate) fn current_rust_selector_universe(repo_root: &Path) -> BTreeSet<String> {
    crate::test_runner::workspace_selector_cache::cached_rust_selectors_if_rust_fingerprint_current(
        repo_root,
    )
    .or_else(|| enumerate_workspace_rust_selectors(repo_root, &[]).ok())
    .unwrap_or_default()
    .into_iter()
    .collect()
}

#[cfg(test)]
pub(crate) use crate::test_runner::lang_python::backer as python_backer;
pub(crate) use crate::test_runner::lang_python::collect;
pub(crate) use collect::clear_python_collect_memo;
use collect::collect_python_nodeids;
pub(crate) fn collect_python_nodeids_for_targets(
    repo_root: &Path,
    paths: Option<&[PathBuf]>,
    pytest_args: &[String],
) -> Result<Vec<String>, String> {
    collect_python_nodeids(repo_root, paths, pytest_args)
}
#[cfg(test)]
pub(crate) use crate::test_runner::lang_rust::backer as rust_backer;

use crate::test_runner::lang_rust::workspace::{
    cargo_workspace_member_manifest_dirs, is_workspace_rust_selector_file,
};

#[path = "runners/execution_summary.rs"]
mod execution_summary;
pub(crate) use execution_summary::{
    SelectorCacheRecord, SelectorExecutionRecord, SelectorExecutionSummary,
};

pub use crate::test_runner::lang_python::workspace_enumerate::enumerate_workspace_python_selectors;
pub(crate) use crate::test_runner::runner_util::{command_stdout, require_kiss_test_report_id};
#[cfg(test)]
pub(crate) use crate::test_runner::runner_util::shlex_quote;
pub use crate::test_runner::runner_util::{build_pytest_argv, merge_exit_codes, shell_quote_line};

pub const NO_SELECTED_TESTS_MSG: &str = "NO SELECTED TESTS";

#[cfg(test)]
pub(crate) fn py_selector(test_path: &Path, test_id: &str) -> String {
    format!("{}::{}", test_path.display(), test_id)
}

#[cfg(test)]
pub fn partition_changed_paths(
    paths: &[PathBuf],
) -> Result<(Vec<PathBuf>, Vec<PathBuf>), kiss::code_roles::RoleBuildError> {
    let existing: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
    let roles = roles_for_changed_paths(&existing)?;
    Ok(partition_changed_paths_with_roles(paths, &roles))
}

pub(crate) fn partition_changed_paths_with_roles(
    paths: &[PathBuf],
    roles: &kiss::code_roles::SourceRoleIndex,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut source = Vec::new();
    let mut test = Vec::new();
    for p in paths {
        let is_py = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("py"));
        let is_rs = is_rust_planning_source_path(p);
        if !is_py && !is_rs {
            continue;
        }
        if !p.exists() {
            source.push(p.clone());
            continue;
        }
        if is_test_only_file(roles, p) {
            test.push(p.clone());
        } else {
            source.push(p.clone());
        }
    }
    (source, test)
}

pub(crate) fn roles_for_changed_paths(
    paths: &[PathBuf],
) -> Result<kiss::code_roles::SourceRoleIndex, kiss::code_roles::RoleBuildError> {
    let py: Vec<_> = paths
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("py")))
        .cloned()
        .collect();
    let rs: Vec<_> = paths
        .iter()
        .filter(|p| kiss::Language::is_rust_path(p))
        .cloned()
        .collect();
    let py_parsed = crate::analyze_parse::parse_py_files(&py)?;
    let rs_parsed = crate::analyze_parse::parse_rs_files(&rs)?;
    kiss::code_roles::build_source_role_index(&py_parsed, &rs_parsed, &py, &rs)
}

pub(crate) fn is_rust_planning_source_path(path: &Path) -> bool {
    crate::test_git::is_rust_planning_path(path)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangedFileTests {
    pub python_nodeids: BTreeSet<String>,
    pub rust_tests: BTreeSet<(PathBuf, String)>,
}

pub fn enumerate_tests_in_changed_files(
    repo_root: &Path,
    test_paths: &[PathBuf],
) -> Result<ChangedFileTests, String> {
    let mut out = ChangedFileTests::default();
    let py: Vec<_> = test_paths
        .iter()
        .filter(|p| p.is_file())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("py")))
        .cloned()
        .collect();
    let rs_candidates: Vec<_> = test_paths
        .iter()
        .filter(|p| p.is_file())
        .filter(|p| kiss::Language::is_rust_path(p))
        .cloned()
        .collect();
    let rs = if rs_candidates.is_empty() {
        Vec::new()
    } else {
        match cargo_workspace_member_manifest_dirs(repo_root) {
            Ok(member_manifest_dirs) => rs_candidates
                .into_iter()
                .filter(|p| is_workspace_rust_selector_file(p, &member_manifest_dirs))
                .collect(),
            Err(_) => rs_candidates,
        }
    };
    if !py.is_empty() {
        out.python_nodeids
            .extend(collect_python_nodeids(repo_root, Some(&py), &[])?);
    }
    if !rs.is_empty() {
        let universe = current_rust_selector_universe(repo_root);
        for path in rs {
            let ids =
                crate::test_runner::targets::rust_direct_test_selectors(&path).map_err(|e| {
                    format!("error: kiss test: failed to parse {}: {e}", path.display())
                })?;
            for id in universe_rust_selectors_for_file(repo_root, &path, ids, &universe) {
                out.rust_tests.insert((path.clone(), id));
            }
        }
    }
    Ok(out)
}

pub(crate) fn rust_report_ids_for_selectors(
    repo_root: &Path,
    selectors: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let universe =
        super::rust_report_id_cache::rust_logical_to_kiss_test_ids_cached(repo_root, &[])?;
    let mut out = BTreeMap::new();
    for selector in selectors {
        if let Some(id) = universe.get(selector) {
            out.insert(selector.clone(), id.clone());
        }
    }
    Ok(out)
}

