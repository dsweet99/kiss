use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::code_roles::SourceRoleIndex;
use crate::graph::ContextDependencyGraph;
use crate::parsing::ParsedFile;
use crate::rust_parsing::ParsedRustFile;
use crate::units::CodeUnitKind;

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

pub(super) struct NamedBind {
    pub file: PathBuf,
    pub line: usize,
    pub target_module: String,
    pub last: String,
}
