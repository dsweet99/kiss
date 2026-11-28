use std::path::{Path, PathBuf};

use kiss::{Language, OrphanUnitFinding};

use super::{region_covers, repo_relative_region, test_count_violations};
use crate::test_runner::empty_planned;
use crate::test_runner::target_request::SourceRegion;

fn finding(start_line: usize, end_line: usize) -> OrphanUnitFinding {
    OrphanUnitFinding {
        file: PathBuf::from("/repo/src/a.rs"),
        unit_name: "unit".into(),
        start_line,
        end_line,
    }
}

fn lines(path: &str, wanted: &[u32]) -> SourceRegion {
    SourceRegion::FileLines {
        path: path.into(),
        lines: wanted.iter().copied().collect(),
    }
}

#[test]
fn test_count_gate_is_a_limit_not_a_floor() {
    let mut planned = empty_planned("/repo".into(), Vec::new());
    *planned.sel.get_mut(Language::Rust) = vec!["a".into(), "b".into()];
    let mut gate = kiss::GateConfig {
        max_num_tests_rust: 2,
        ..Default::default()
    };
    assert!(test_count_violations(&planned, &gate).is_empty());
    gate.max_num_tests_rust = 1;
    let found = test_count_violations(&planned, &gate);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].metric, "max_num_tests");
    assert_eq!(found[0].unit_name, "rust");
    assert_eq!((found[0].value, found[0].threshold), (2, 1));
}

#[test]
fn zero_limit_rejects_any_test_and_accepts_none() {
    let mut planned = empty_planned("/repo".into(), Vec::new());
    let gate = kiss::GateConfig {
        max_num_tests_python: 0,
        ..Default::default()
    };
    assert!(test_count_violations(&planned, &gate).is_empty());
    *planned.sel.get_mut(Language::Python) = vec!["t".into()];
    assert_eq!(test_count_violations(&planned, &gate).len(), 1);
}

#[test]
fn file_regions_match_the_path_or_a_directory_of_it() {
    let unit = finding(3, 5);
    let file = |path: &str| SourceRegion::FileAll { path: path.into() };
    assert!(region_covers(
        &SourceRegion::WorkspaceAll,
        "src/a.rs",
        &unit
    ));
    assert!(region_covers(&file("src/a.rs"), "src/a.rs", &unit));
    assert!(region_covers(&file("src"), "src/a.rs", &unit));
    assert!(region_covers(&file("src/"), "src/a.rs", &unit));
    assert!(!region_covers(&file("sr"), "src/a.rs", &unit));
    assert!(!region_covers(&file("src/a.rs"), "src/a.rs.bak", &unit));
}

#[test]
fn line_regions_need_an_overlap_with_the_unit() {
    let unit = finding(3, 5);
    assert!(region_covers(&lines("src/a.rs", &[5]), "src/a.rs", &unit));
    assert!(region_covers(
        &lines("src/a.rs", &[3, 9]),
        "src/a.rs",
        &unit
    ));
    assert!(!region_covers(
        &lines("src/a.rs", &[2, 6]),
        "src/a.rs",
        &unit
    ));
    assert!(!region_covers(&lines("src/b.rs", &[4]), "src/a.rs", &unit));
}

#[test]
fn line_regions_cover_units_without_a_line_span() {
    let module = finding(0, 0);
    assert!(region_covers(
        &lines("src/a.rs", &[40]),
        "src/a.rs",
        &module
    ));
}

#[test]
fn absolute_operand_regions_match_repo_relative_findings() {
    let root = Path::new("/repo");
    let absolute = SourceRegion::FileAll {
        path: "/repo/src/a.rs".into(),
    };
    let relative = repo_relative_region(root, absolute);
    assert!(region_covers(&relative, "src/a.rs", &finding(3, 5)));
}
