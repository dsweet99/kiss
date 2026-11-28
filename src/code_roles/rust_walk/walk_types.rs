use std::path::{Path, PathBuf};

use crate::rust_include::{extract_include_literal_from_macro, resolve_include_path};

use super::super::cfg_pred::CfgPred;
use super::super::cfg_sat::contexts_for_pred;
use super::super::facts::RoleRange;
use super::super::rust_include_parse::IncludeKind;
use super::super::rust_modules::ModEdge;
use super::super::span::SourceSpan;

pub struct WalkOutput {
    pub ranges: Vec<RoleRange>,
    pub mods: Vec<ModEdge>,
    pub includes: Vec<(PathBuf, CfgPred, IncludeKind)>,
}

#[derive(Clone, Copy)]
pub(crate) struct WalkCtx<'a> {
    pub(super) file: &'a Path,
    pub(super) inline_dirs: &'a [PathBuf],
}

impl<'a> WalkCtx<'a> {
    pub(super) fn at_file(file: &'a Path) -> Self {
        WalkCtx {
            file,
            inline_dirs: &[],
        }
    }
}

pub(super) fn push_include(
    from: &Path,
    mac: &syn::Macro,
    pred: &CfgPred,
    kind: IncludeKind,
    out: &mut WalkOutput,
) {
    if let Some(lit) = extract_include_literal_from_macro(mac) {
        let target = resolve_include_path(from, &lit);
        out.includes.push((target, pred.clone(), kind));
    }
}

pub(super) fn record_span(
    out: &mut WalkOutput,
    span: SourceSpan,
    pred: &CfgPred,
    allow_production: bool,
) {
    out.ranges.push(RoleRange {
        span,
        contexts: contexts_for_pred(pred, allow_production),
    });
}
