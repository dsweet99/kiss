use std::path::PathBuf;
use std::time::Duration;

pub(crate) use super::planned_build::{
    apply_cold_initialization_population, apply_force_all_population, planned_current,
    planned_from_selector_plan, should_force_cold_initialization,
};

#[derive(Clone)]
pub(crate) struct PlannedSelectors {
    pub repo_root: PathBuf,
    pub sel: crate::test_runner::language_keyed::LanguageKeyed<Vec<String>>,
    pub population_required: crate::test_runner::language_keyed::LanguageKeyed<bool>,
    pub source_paths: crate::test_runner::language_keyed::LanguageKeyed<Vec<PathBuf>>,
    pub vcs_source_paths: crate::test_runner::language_keyed::LanguageKeyed<usize>,
    pub prior_failure_selectors: crate::test_runner::language_keyed::LanguageKeyed<Vec<String>>,
    pub selection_engine_used: bool,
    pub selection_basis: crate::test_runner::language_keyed::LanguageKeyed<
        crate::test_runner::test_selection::SelectionBasis,
    >,
    pub ignore: Vec<String>,
    pub workspace_files_fingerprint: Option<String>,
    pub skip_index_rebuild_after_selective: crate::test_runner::language_keyed::LanguageKeyed<bool>,
}

pub(crate) fn empty_planned(repo_root: PathBuf, ignore: Vec<String>) -> PlannedSelectors {
    use crate::test_runner::language_keyed::LanguageKeyed;
    PlannedSelectors {
        repo_root,
        sel: LanguageKeyed::default(),
        population_required: LanguageKeyed::default(),
        source_paths: LanguageKeyed::default(),
        vcs_source_paths: LanguageKeyed::default(),
        prior_failure_selectors: LanguageKeyed::default(),
        selection_engine_used: false,
        selection_basis: LanguageKeyed::from_fn(|_| {
            crate::test_runner::test_selection::SelectionBasis::Current
        }),
        ignore,
        workspace_files_fingerprint: None,
        skip_index_rebuild_after_selective: LanguageKeyed::default(),
    }
}

pub(crate) struct SelectorRunOptions<'a> {
    #[allow(dead_code)]
    pub dry_run: bool,
    pub force_rerun: bool,
    pub metrics: bool,
    pub jobs: usize,
    pub extras: crate::test_runner::language_keyed::LanguageKeyed<&'a [String]>,
    pub plan_duration: Duration,
    pub gate: kiss::GateConfig,
}

#[cfg(test)]
#[path = "planned_selectors_test.rs"]
mod tests;

