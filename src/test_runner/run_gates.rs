use std::collections::BTreeSet;
use std::path::Path;

use kiss::{Language, OrphanUnitFinding, Violation};

use super::RunTestCmdArgs;
use super::planned_selectors::PlannedSelectors;
use super::target_request::{SourceRegion, is_workspace_run, resolve_only};

pub(super) fn enforce_after_passing_run(
    a: &RunTestCmdArgs<'_>,
    planned: &PlannedSelectors,
    code: i32,
) -> Result<i32, String> {
    if code != 0 {
        return Ok(code);
    }
    let mut violations = if is_workspace_run(a) {
        test_count_violations(planned, &a.gate_config)
    } else {
        Vec::new()
    };
    if a.gate_config.orphan_detection {
        violations.extend(orphan_violations(a, &planned.repo_root)?);
    }
    kiss::cli_output::print_violations(&violations);
    Ok(i32::from(!violations.is_empty()))
}

fn test_count_violations(planned: &PlannedSelectors, gate: &kiss::GateConfig) -> Vec<Violation> {
    Language::ALL
        .into_iter()
        .filter_map(|language| {
            let count = planned.sel.get(language).len();
            let limit = kiss::max_num_tests_for(gate, language);
            (count > limit).then(|| test_count_violation(language, count, limit))
        })
        .collect()
}

fn test_count_violation(language: Language, count: usize, limit: usize) -> Violation {
    let label = language.label();
    Violation {
        file: ".".into(),
        line: 0,
        unit_name: label.to_string(),
        metric: "max_num_tests".to_string(),
        value: count,
        threshold: limit,
        message: format!("{label} has {count} test(s), which exceeds max_num_tests={limit}."),
        suggestion: "Delete or merge low-value tests.".to_string(),
    }
}

fn orphan_violations(a: &RunTestCmdArgs<'_>, repo_root: &Path) -> Result<Vec<Violation>, String> {
    let regions: Vec<SourceRegion> = resolve_only(repo_root, &a.target_request)?
        .regions
        .into_iter()
        .map(|region| repo_relative_region(repo_root, region))
        .collect();
    if regions.is_empty() {
        return Ok(Vec::new());
    }
    let root = repo_root.to_string_lossy().into_owned();
    let (py, rs) = kiss::gather_files_by_lang(std::slice::from_ref(&root), a.lang_filter(), &[]);
    let in_scope = |finding: &OrphanUnitFinding| {
        let rel = repo_relative_path(repo_root, &finding.file);
        !kiss::path_ignored_by_prefixes(&rel, a.ignore())
            && regions
                .iter()
                .any(|region| region_covers(region, &rel, finding))
    };
    let mut violations = crate::analyze::collect_orphan_unit_violations(
        repo_root,
        &py,
        &rs,
        &a.gate_config.orphan_allowed,
        in_scope,
    )
    .map_err(|()| "error: kiss test: orphan gate could not parse the workspace".to_string())?;
    for violation in &mut violations {
        violation.file = repo_relative_path(repo_root, &violation.file).into();
    }
    Ok(violations)
}

fn repo_relative_path(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn repo_relative_region(repo_root: &Path, region: SourceRegion) -> SourceRegion {
    let rel = |path: String| repo_relative_path(repo_root, Path::new(&path));
    match region {
        SourceRegion::WorkspaceAll => SourceRegion::WorkspaceAll,
        SourceRegion::FileAll { path } => SourceRegion::FileAll { path: rel(path) },
        SourceRegion::FileLines { path, lines } => SourceRegion::FileLines {
            path: rel(path),
            lines,
        },
    }
}

fn region_covers(region: &SourceRegion, rel: &str, finding: &OrphanUnitFinding) -> bool {
    match region {
        SourceRegion::WorkspaceAll => true,
        SourceRegion::FileAll { path } => path_contains(path, rel),
        SourceRegion::FileLines { path, lines } => {
            path_contains(path, rel) && unit_overlaps_lines(finding, lines)
        }
    }
}

fn path_contains(path: &str, rel: &str) -> bool {
    rel == path || rel.starts_with(&format!("{}/", path.trim_end_matches('/')))
}

fn unit_overlaps_lines(finding: &OrphanUnitFinding, lines: &BTreeSet<u32>) -> bool {
    if finding.start_line == 0 && finding.end_line == 0 {
        return true;
    }
    let first = finding.start_line.max(1);
    let last = finding.end_line.max(first);
    lines
        .iter()
        .any(|line| (first..=last).contains(&(*line as usize)))
}

#[cfg(test)]
#[path = "run_gates_test.rs"]
mod tests;
