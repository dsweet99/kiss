use super::RunTestCmdArgs;
use super::planned_selectors::PlannedSelectors;
use super::target_request::{GitFocus, TargetFocus};

pub(crate) fn should_force_cold_initialization(
    a: &RunTestCmdArgs<'_>,
    repo_root: &std::path::Path,
) -> bool {
    matches!(
        super::target_request::request_from_run_args(a).focus,
        TargetFocus::Git(
            GitFocus::AutomaticBase
                | GitFocus::ExplicitBase { .. }
                | GitFocus::DefaultMain
                | GitFocus::ConfiguredMain { .. }
                | GitFocus::ExplicitMain { .. }
        )
    ) && !a.dry_run
        && !a.force_rerun
        && !a.metrics
        && !crate::test_runner::lang_registry::languages()
            .into_iter()
            .any(|language| {
                crate::test_runner::lang_registry::rules_for(language)
                    .extras_block_cold_population(a.extras.get(language))
            })
        && a.ignore().is_empty()
        && a.lang_filter().is_none()
        && !crate::test_runner::test_state_dir(repo_root).exists()
}

pub(crate) fn apply_cold_initialization_population(
    a: &RunTestCmdArgs<'_>,
    planned: &mut PlannedSelectors,
) {
    if !should_force_cold_initialization(a, &planned.repo_root) {
        return;
    }
    planned.population_required =
        crate::test_runner::language_keyed::LanguageKeyed::from_fn(|_| true);
}

pub(crate) fn apply_force_all_population(a: &RunTestCmdArgs<'_>, planned: &mut PlannedSelectors) {
    if !a.force_rerun {
        return;
    }
    if !matches!(
        super::target_request::request_from_run_args(a).focus,
        TargetFocus::Workspace
    ) {
        return;
    }
    for language in crate::test_runner::lang_registry::languages() {
        if language.allowed_by(a.lang_filter()) && !planned.sel.get(language).is_empty() {
            *planned.population_required.get_mut(language) = true;
        }
    }
}

pub(crate) fn planned_current(
    repo_root: &std::path::Path,
    ignore: &[String],
    sel: crate::test_runner::language_keyed::LanguageKeyed<Vec<String>>,
    population_required: crate::test_runner::language_keyed::LanguageKeyed<bool>,
    workspace_files_fingerprint: Option<String>,
) -> PlannedSelectors {
    PlannedSelectors {
        repo_root: repo_root.to_path_buf(),
        sel,
        population_required,
        source_paths: crate::test_runner::language_keyed::LanguageKeyed::default(),
        vcs_source_paths: crate::test_runner::language_keyed::LanguageKeyed::default(),
        prior_failure_selectors: crate::test_runner::language_keyed::LanguageKeyed::default(),
        selection_engine_used: false,
        selection_basis: crate::test_runner::language_keyed::LanguageKeyed::from_fn(|_| {
            crate::test_runner::test_selection::SelectionBasis::Current
        }),
        ignore: ignore.to_vec(),
        workspace_files_fingerprint,
        skip_index_rebuild_after_selective: crate::test_runner::language_keyed::LanguageKeyed::from_fn(|language| {
            crate::test_runner::lang_registry::rules_for(language).all_mode_skips_index_rebuild()
        }),
    }
}

pub(crate) fn planned_from_selector_plan(
    repo_root: std::path::PathBuf,
    selector_plan: crate::test_runner::runners::SelectorPlan,
    ignore: Vec<String>,
) -> PlannedSelectors {
    PlannedSelectors {
        repo_root,
        sel: selector_plan.selectors,
        population_required: selector_plan.population_required,
        source_paths: selector_plan.source_paths,
        vcs_source_paths: selector_plan.vcs_source_paths,
        prior_failure_selectors: selector_plan.prior_failure_selectors,
        selection_engine_used: selector_plan.selection_engine_used,
        selection_basis: selector_plan.selection_basis,
        ignore,
        workspace_files_fingerprint: None,
        skip_index_rebuild_after_selective: crate::test_runner::language_keyed::LanguageKeyed::default(),
    }
}
