use std::path::Path;

use super::cfg_attr::file_inner_predicate;
use super::cfg_pred::{AtomInterner, CfgPred};
use super::error::RoleBuildError;

mod descend;
mod walk_types;

pub(crate) use descend::walk_stmts;
pub use walk_types::WalkOutput;
use walk_types::WalkCtx;

pub fn walk_file(
    path: &Path,
    ast: &syn::File,
    inherited: &CfgPred,
    allow_production: bool,
    atoms: &mut AtomInterner,
) -> Result<WalkOutput, RoleBuildError> {
    let pred = file_inner_predicate(&ast.attrs, inherited, atoms, path)?;
    let mut out = WalkOutput {
        ranges: Vec::new(),
        mods: Vec::new(),
        includes: Vec::new(),
    };
    let ctx = WalkCtx::at_file(path);
    descend::walk_items(&ctx, &ast.items, &pred, allow_production, atoms, &mut out)?;
    Ok(out)
}
