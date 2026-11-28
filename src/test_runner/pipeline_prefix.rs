use kiss::Language;

use crate::test_runner::RunTestCmdArgs;
use crate::test_runner::language_keyed::LanguageKeyed;
use crate::test_runner::plan::{
    AllWorkspaceCache, PlanSelectorsRequest, TargetPlanKind, VcsWorkspace,
    plan_selectors_from_workspace, plan_target_selectors, plan_vcs_workspace_at,
    select_all_language,
};
use crate::test_runner::planned_selectors::{PlannedSelectors, should_force_cold_initialization};
use crate::test_runner::target_request::{TargetFocus, git_resolve_args, operand_raws};

pub(super) enum SharedKind {
    Change(VcsWorkspace),
    All { cache: Option<AllWorkspaceCache> },
    Targets(Vec<String>),
}

pub(super) struct SharedPrefix {
    pub(super) repo_root: std::path::PathBuf,
    pub(super) ignore: Vec<String>,
    pub(super) kind: SharedKind,
    pub(super) may_work: LanguageKeyed<bool>,
    pub(super) cold_init: bool,
}

pub(super) fn plan_shared_prefix(
    a: &RunTestCmdArgs<'_>,
    repo_root: &std::path::Path,
) -> Result<SharedPrefix, String> {
    match &a.target_request.focus {
        TargetFocus::Git(_) => {
            let req = git_plan_request(a);
            let ws = plan_vcs_workspace_at(&req, repo_root.to_path_buf())?;
            let cold_init = should_force_cold_initialization(a, &ws.repo_root);
            let mut may_work = LanguageKeyed::<bool>::default();
            for language in crate::test_runner::lang_registry::languages() {
                *may_work.get_mut(language) = language.allowed_by(a.lang_filter())
                    && language_thread_may_work(&ws, language, cold_init)?;
            }
            Ok(SharedPrefix {
                repo_root: ws.repo_root.clone(),
                ignore: ws.ignore_norm.clone(),
                kind: SharedKind::Change(ws),
                may_work,
                cold_init,
            })
        }
        TargetFocus::Workspace => plan_all_or_targets_prefix(a, repo_root, None),
        TargetFocus::Operands(_) => {
            let targets = operand_raws(&a.target_request.focus).unwrap_or_default();
            plan_all_or_targets_prefix(a, repo_root, Some(&targets))
        }
    }
}

fn plan_all_or_targets_prefix(
    a: &RunTestCmdArgs<'_>,
    repo_root: &std::path::Path,
    targets: Option<&[String]>,
) -> Result<SharedPrefix, String> {
    let ignore = kiss::normalize_ignore_prefixes(a.ignore());
    if let Some(language) = a.lang_filter() {
        crate::test_runner::lang_registry::rules_for(language).validate_extra_args(a.extras.get(language))?;
    }
    let kind = match targets {
        None => SharedKind::All {
            cache: crate::test_runner::plan::load_all_workspace_cache(
                repo_root,
                &ignore,
                a.extras,
                a.lang_filter(),
            ),
        },
        Some(targets) => SharedKind::Targets(targets.to_vec()),
    };
    let has_cached_work = LanguageKeyed::from_fn(|language| match &kind {
        SharedKind::All { cache: Some(cache) } => !cache.sel.get(language).is_empty(),
        _ => true,
    });
    let cold_init = should_force_cold_initialization(a, repo_root);
    let mut may_work = has_cached_work;
    for language in crate::test_runner::lang_registry::languages() {
        *may_work.get_mut(language) &= language.allowed_by(a.lang_filter());
    }
    Ok(SharedPrefix {
        may_work,
        repo_root: repo_root.to_path_buf(),
        ignore,
        kind,
        cold_init,
    })
}

pub(super) struct LanguageMayWork {
    pub(super) paths: bool,
    pub(super) priors: bool,
    pub(super) cold_init: bool,
}

impl LanguageMayWork {
    pub(super) fn yes(self) -> bool {
        self.cold_init || self.paths || self.priors
    }
}

fn language_thread_may_work(
    ws: &VcsWorkspace,
    language: Language,
    cold_init: bool,
) -> Result<bool, String> {
    Ok(LanguageMayWork {
        paths: language_paths_may_work(ws, language),
        priors: !kiss::test_records::nonpassed_test_ids(&kiss::test_records::records_dir(
            &ws.repo_root,
            language.label(),
        ))
        .is_empty(),
        cold_init,
    }
    .yes())
}

pub(super) fn language_paths_may_work(ws: &VcsWorkspace, language: Language) -> bool {
    let ext = language.extension();
    ws.source_changed
        .iter()
        .chain(ws.test_changed.iter())
        .any(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        })
}

pub(super) fn select_language(
    a: &RunTestCmdArgs<'_>,
    prefix: &SharedPrefix,
    language: Language,
) -> Result<PlannedSelectors, String> {
    if selecting_should_fail(a, language) {
        return Err("error: kiss test: selecting failed".to_string());
    }
    let extras = a.extras;
    match &prefix.kind {
        SharedKind::Change(ws) => plan_selectors_from_workspace(ws, extras, Some(language)),
        SharedKind::All { cache } => select_all_language(
            &prefix.repo_root,
            &prefix.ignore,
            extras,
            language,
            &a.gate_config,
            cache.as_ref(),
        ),
        SharedKind::Targets(targets) => {
            let thread_targets = select_thread_targets(targets, language, a.lang_filter())?;
            if thread_targets.is_empty() {
                return Ok(crate::test_runner::empty_planned(
                    prefix.repo_root.clone(),
                    prefix.ignore.clone(),
                ));
            }
            plan_target_selectors(
                TargetPlanKind::Targets(thread_targets.as_slice()),
                &prefix.ignore,
                extras,
                Some(language),
                &a.gate_config,
            )
        }
    }
}

pub(crate) fn git_plan_request<'a>(a: &'a RunTestCmdArgs<'a>) -> PlanSelectorsRequest<'a> {
    let TargetFocus::Git(focus) = &a.target_request.focus else {
        panic!("git_plan_request requires a git focus");
    };
    let (mode, config_main_branch, main_branch_cli, base_branch_cli) = git_resolve_args(focus);
    PlanSelectorsRequest {
        mode,
        main_branch_cli,
        base_branch_cli,
        ignore: a.ignore(),
        extras: a.extras,
        lang_filter: a.lang_filter(),
        config_main_branch,
    }
}

fn select_thread_targets(
    targets: &[String],
    language: Language,
    user_lang: Option<Language>,
) -> Result<Vec<String>, String> {
    reject_user_lang_on_targets(targets, user_lang)?;
    Ok(targets
        .iter()
        .filter(|raw| target_belongs_to_thread(raw, language))
        .cloned()
        .collect())
}

fn reject_user_lang_on_targets(
    targets: &[String],
    user_lang: Option<Language>,
) -> Result<(), String> {
    let Some(filter) = user_lang else {
        return Ok(());
    };
    for raw in targets {
        let Some(language) = operand_source_language(raw) else {
            continue;
        };
        if language != filter {
            return Err(format!(
                "error: kiss test: target '{raw}' is {} but --lang selects only {}",
                language.label(),
                filter.label()
            ));
        }
    }
    Ok(())
}

fn target_belongs_to_thread(raw: &str, language: Language) -> bool {
    operand_source_language(raw).is_none_or(|operand| operand == language)
}

fn operand_source_language(raw: &str) -> Option<Language> {
    let (path_part, _) = kiss::split_selector(raw);
    std::path::Path::new(path_part)
        .extension()
        .and_then(|ext| ext.to_str())
        .and_then(crate::test_runner::lang_registry::language_for_extension)
}

fn selecting_should_fail(a: &RunTestCmdArgs<'_>, language: Language) -> bool {
    a.doubles
        .as_deref()
        .is_some_and(|doubles| doubles.fail_selecting == Some(language))
}
