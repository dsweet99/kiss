use std::sync::{Arc, Condvar, Mutex};

use kiss::Language;

use crate::bin_cli::args::TestInvocation;
use crate::test_runner::language_keyed::LanguageKeyed;

pub(crate) type PipelineHook = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct PipelineDoubles {
    pub selecting: LanguageKeyed<Option<PipelineHook>>,
    pub execute: LanguageKeyed<Option<PipelineHook>>,
    pub stub_execute: bool,
    pub fail_selecting: Option<Language>,
    pub block_selecting: Option<Language>,
    pub release: SelectingRelease,
}

#[derive(Default)]
pub(crate) struct SelectingRelease {
    released: Mutex<bool>,
    signal: Condvar,
}

#[cfg_attr(not(test), allow(dead_code))]
impl PipelineDoubles {
    pub(crate) fn release_blocked_selecting(&self) {
        *self
            .release
            .released
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.release.signal.notify_all();
    }

    pub(crate) fn wait_if_blocked(&self, language: Language) {
        if self.block_selecting != Some(language) {
            return;
        }
        let mut released = self
            .release
            .released
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while !*released {
            released = self
                .release
                .signal
                .wait(released)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

pub struct RunTestCmdArgs<'a> {
    #[cfg_attr(not(test), allow(dead_code))]
    pub invocation: TestInvocation,
    pub(crate) target_request: crate::test_runner::target_request::TargetRequest,
    pub main_branch_cli: Option<&'a str>,
    pub base_branch_cli: Option<&'a str>,
    pub dry_run: bool,
    pub force_rerun: bool,
    pub metrics: bool,
    pub jobs: usize,
    pub extras: LanguageKeyed<&'a [String]>,
    pub config_main_branch: Option<&'a str>,
    pub gate_config: kiss::GateConfig,
    pub(crate) doubles: Option<Arc<PipelineDoubles>>,
}

impl RunTestCmdArgs<'_> {
    pub(crate) fn lang_filter(&self) -> Option<Language> {
        self.target_request.language()
    }

    pub(crate) fn ignore(&self) -> &[String] {
        &self.target_request.ignore
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RunTestOnceOutcome {
    Code(i32),
    Interrupted,
    EngineError(String),
}

pub(crate) fn test_state_dir(repo_root: &std::path::Path) -> std::path::PathBuf {
    kiss::test_state_dir(repo_root)
}

pub(crate) fn emit_test_progress(message: &str) {
    emit_test_status(message);
}

pub(crate) fn emit_test_status(message: &str) {
    kiss::test_progress::emit_progress(message);
}

pub(crate) fn emit_stage_time(stage: &str, duration: std::time::Duration) {
    emit_test_progress(&format!(
        "kiss test: stage {stage} {}ms",
        duration.as_millis()
    ));
}
