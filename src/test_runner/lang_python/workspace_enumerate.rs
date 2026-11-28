use std::fs;
use std::path::{Path, PathBuf};

use super::collect::collect_python_nodeids;

pub fn enumerate_workspace_python_selectors(
    repo_root: &Path,
    ignore: &[String],
    pytest_args: &[String],
) -> Result<Vec<String>, String> {
    if !ignore.is_empty() {
        let paths = crate::test_runner::lang_python::collect_paths::workspace_python_collect_paths(
            repo_root, ignore,
        );
        let mut args = pytest_collect_ignore_args(repo_root, &paths, ignore);
        args.extend(pytest_args.iter().cloned());
        let collected = collect_from_workspace_paths(repo_root, &paths, &args)?;
        return filter_ignored_python_selectors(collected, ignore);
    }

    let tests_root = repo_root.join("tests");
    let collected = if tests_root.is_dir() {
        collect_python_nodeids(repo_root, Some(&[tests_root]), pytest_args)?
    } else {
        collect_python_nodeids(repo_root, None, pytest_args)?
    };
    filter_ignored_python_selectors(collected, ignore)
}

fn collect_from_workspace_paths(
    repo_root: &Path,
    paths: &[PathBuf],
    pytest_args: &[String],
) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    collect_python_nodeids(repo_root, Some(paths), pytest_args)
}

fn filter_ignored_python_selectors(
    selectors: Vec<String>,
    ignore: &[String],
) -> Result<Vec<String>, String> {
    Ok(selectors
        .into_iter()
        .filter(|selector| !kiss::selector_ignored_by_prefixes(selector, ignore))
        .collect())
}

fn pytest_collect_ignore_args(
    repo_root: &Path,
    paths: &[PathBuf],
    ignore: &[String],
) -> Vec<String> {
    let mut ignored = Vec::new();
    for path in paths {
        if path.is_dir() {
            push_pytest_ignores(repo_root, path, ignore, &mut ignored);
        }
    }
    ignored.sort();
    ignored.dedup();
    let mut args = Vec::with_capacity(ignored.len() * 2);
    for path in ignored {
        args.push("--ignore".to_string());
        args.push(path);
    }
    args
}

fn push_pytest_ignores(repo_root: &Path, dir: &Path, ignore: &[String], ignored: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let child = entry.path();
        let rel = repo_relative(repo_root, &child);
        if kiss::path_ignored_by_prefixes(&rel, ignore) {
            ignored.push(rel);
            continue;
        }
        if child.is_dir() {
            push_pytest_ignores(repo_root, &child, ignore, ignored);
        }
    }
}

fn repo_relative(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
