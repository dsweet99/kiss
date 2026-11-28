#[path = "pipeline_jobs.rs"]
mod pipeline_jobs;
#[path = "pipeline_prefix.rs"]
mod prefix;
#[cfg(test)]
pub(crate) use pipeline_jobs::PipelineDoubles;

use std::time::Instant;

use kiss::Language;

use super::RunTestCmdArgs;
use super::planned_selectors::{PlannedSelectors, SelectorRunOptions};
use prefix::{SharedPrefix, plan_shared_prefix};
#[cfg(test)]
pub(super) use prefix::git_plan_request;
#[cfg(test)]
use prefix::{LanguageMayWork, language_paths_may_work};
#[cfg(test)]
use super::plan::VcsWorkspace;
use super::run_logic::{finish_joined_run, merge_language_planned, print_joined_dry_run};

pub(crate) fn run_overlapped_test(
    a: &RunTestCmdArgs<'_>,
    process_started: Instant,
) -> Result<i32, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("error: kiss test: {e}"))?;
    let session_root = crate::test_git::require_git_repo_root(&cwd)
        .map_err(|e| format!("error: kiss test requires a git repository ({e})"))?;
    for rules in crate::test_runner::lang_registry::all_rules() {
        rules.reclaim_unreferenced(&session_root);
    }
    let _inventory_session =
        super::workspace_selector_cache::begin_inventory_session(&session_root);
    let prefix = run_workspace_prefix(a, &session_root)?;
    let slots = pipeline_jobs::LanguageSlots::default();
    pipeline_jobs::spawn_language_jobs(a, &prefix, &slots)?;
    let jobs = pipeline_jobs::take_job_results(&slots)?;
    let planned = merge_and_cache_planned(a, &prefix, &slots)?;
    let options = run_options(a, a.jobs, process_started);
    if a.dry_run && !joined_has_work(&planned) {
        return finish_joined_run(&planned, &options, process_started, jobs);
    }
    if a.dry_run {
        print_joined_dry_run(&planned, &options)?;
        return Ok(0);
    }
    let code = finish_joined_run(&planned, &options, process_started, jobs)?;
    super::run_gates::enforce_after_passing_run(a, &planned, code)
}

fn joined_has_work(planned: &PlannedSelectors) -> bool {
    Language::ALL
        .into_iter()
        .any(|language| super::run_logic::language_has_work(planned, language))
}

fn run_workspace_prefix(
    a: &RunTestCmdArgs<'_>,
    repo_root: &std::path::Path,
) -> Result<SharedPrefix, String> {
    super::emit_test_progress("kiss test: Running workspace");
    let workspace_started = Instant::now();
    let prefix = plan_shared_prefix(a, repo_root)?;
    super::emit_test_progress(&format!(
        "kiss test: Ran workspace {}ms",
        workspace_started.elapsed().as_millis()
    ));
    Ok(prefix)
}

fn merge_and_cache_planned(
    a: &RunTestCmdArgs<'_>,
    prefix: &SharedPrefix,
    slots: &pipeline_jobs::LanguageSlots,
) -> Result<PlannedSelectors, String> {
    let mut planned = merge_language_planned(
        prefix.repo_root.clone(),
        prefix.ignore.clone(),
        pipeline_jobs::take_planned(slots),
    );
    if crate::test_runner::target_request::is_workspace_run(a)
        && a.lang_filter().is_none()
        && planned.workspace_files_fingerprint.is_none()
        && !planned.sel.both_empty()
    {
        planned.workspace_files_fingerprint =
            crate::test_runner::workspace_selector_cache::store_workspace_selector_sets(
                &prefix.repo_root,
                &prefix.ignore,
                &planned.sel,
                a.extras,
            );
    }
    Ok(planned)
}

fn run_options<'a>(
    a: &'a RunTestCmdArgs<'a>,
    jobs: usize,
    process_started: Instant,
) -> SelectorRunOptions<'a> {
    SelectorRunOptions {
        dry_run: a.dry_run,
        force_rerun: a.force_rerun,
        metrics: a.metrics,
        jobs,
        extras: a.extras,
        plan_duration: process_started.elapsed(),
        gate: a.gate_config.clone(),
    }
}

#[cfg(test)]
#[path = "pipeline_unit_test.rs"]
mod pipeline_tests;
