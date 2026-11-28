use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::code_roles::SourceRoleIndex;
use crate::graph::ContextDependencyGraph;
use crate::parsing::ParsedFile;
use crate::rust_parsing::ParsedRustFile;
use crate::units::CodeUnitKind;
use crate::violation::Violation;

mod candidates;
mod decide;
mod extract;
mod name_refs;
mod report;
mod unit_edges;

pub struct OrphanUnitInput<'a> {
    pub py: &'a [ParsedFile],
    pub rs: &'a [ParsedRustFile],
    pub py_ctx: &'a ContextDependencyGraph,
    pub rs_ctx: &'a ContextDependencyGraph,
    pub entries: &'a HashSet<PathBuf>,
    pub entry_callables: &'a HashSet<(PathBuf, String)>,
    pub orphan_allowed: &'a [String],
    pub repo_root: &'a Path,
    pub roles: &'a SourceRoleIndex,
}

#[derive(Clone, Debug)]
pub(crate) struct UnitRef {
    pub file: PathBuf,
    pub name: String,
    pub kind: CodeUnitKind,
    pub start_line: usize,
    pub end_line: usize,
    pub is_rust: bool,
    pub trait_impl: bool,
}

#[derive(Clone, Debug)]
pub struct OrphanUnitFinding {
    pub file: PathBuf,
    pub unit_name: String,
    pub start_line: usize,
    pub end_line: usize,
}

#[must_use]
pub fn orphan_unit_violations(input: &OrphanUnitInput<'_>) -> Vec<Violation> {
    orphan_unit_violations_in_scope(input, |_| true)
}

pub fn orphan_unit_violations_in_scope(
    input: &OrphanUnitInput<'_>,
    in_scope: impl Fn(&OrphanUnitFinding) -> bool,
) -> Vec<Violation> {
    let (candidates, orphans) = evaluate(input);
    let orphan_refs: Vec<&UnitRef> = orphans
        .iter()
        .filter(|unit| {
            in_scope(&OrphanUnitFinding {
                file: unit.file.clone(),
                unit_name: unit.name.clone(),
                start_line: unit.start_line,
                end_line: unit.end_line,
            })
        })
        .collect();
    report::to_violations(&candidates, &orphan_refs)
}

fn evaluate(input: &OrphanUnitInput<'_>) -> (Vec<UnitRef>, Vec<UnitRef>) {
    let units = extract::collect_units(input.py, input.rs);
    let edges =
        unit_edges::edges_from_units(&units, input.py, input.rs, input.py_ctx, input.rs_ctx);
    let reached = decide::flood_reached(&units, &edges, input);
    let cand_idx: Vec<usize> = units
        .iter()
        .enumerate()
        .filter(|(_, unit)| {
            candidates::is_candidate(candidates::CandidateIn {
                unit,
                roles: input.roles,
                entries: input.entries,
                entry_callables: input.entry_callables,
                orphan_allowed: input.orphan_allowed,
                repo_root: input.repo_root,
            })
        })
        .map(|(i, _)| i)
        .collect();
    let candidates: Vec<UnitRef> = cand_idx.iter().map(|&i| units[i].clone()).collect();
    let orphans: Vec<UnitRef> = cand_idx
        .iter()
        .filter(|&&i| !reached[i])
        .map(|&i| units[i].clone())
        .collect();
    (candidates, orphans)
}

#[cfg(test)]
#[path = "orphan_unit_test.rs"]
mod orphan_unit_test;
