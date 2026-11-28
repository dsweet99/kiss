use crate::analyze;
use crate::analyze::DryRunParams;
use crate::bin_cli::check_cmd;
use crate::bin_cli::stats::{RunStatsArgs, run_stats};
use crate::bin_cli::test_cmd::run_test_command;
use crate::bin_cli::util;
use crate::rules::run_rules;
use crate::viz::{VizRequest, VizSelection, run_viz};

use super::options::{
    CheckDispatchOptions, DryDispatchOptions, RulesDispatchOptions, StatsDispatchOptions,
    TestDispatchOptions, VizDispatchOptions,
};

pub(in crate::bin_cli::dispatch) fn dispatch_check(o: CheckDispatchOptions<'_>) -> i32 {
    let args = check_cmd::CheckCommandArgs {
        paths: &o.paths,
        lang_filter: o.lang,
        py_config: o.cfg.py,
        rs_config: o.cfg.rs,
        gate_config: o.cfg.gate,
        ignore: &o.ignore,
        timing: o.timing,
        config: o.config.as_deref(),
        language_tables: o.cfg.language_tables,
    };
    check_cmd::run_check_command(&args)
}

pub(in crate::bin_cli::dispatch) fn dispatch_stats(o: StatsDispatchOptions) -> i32 {
    let ignore = util::merge_check_ignore_prefixes(&o.ignore);
    run_stats(RunStatsArgs {
        paths: &o.paths,
        lang_filter: o.lang,
        ignore: &ignore,
        all: o.all,
        table: o.table,
        py_config: o.cfg.py,
        rs_config: o.cfg.rs,
        gate_config: o.cfg.gate,
        language_tables: o.cfg.language_tables,
        config: o.config.as_deref(),
    })
}

pub(in crate::bin_cli::dispatch) fn dispatch_dry(o: DryDispatchOptions) -> i32 {
    let ignore = util::merge_check_ignore_prefixes(&o.ignore);
    if let Err(msg) = util::validate_min_similarity(o.min_similarity) {
        eprintln!("Error: {msg}");
        return 1;
    }
    let config = kiss::DuplicationConfig {
        shingle_size: o.shingle_size,
        minhash_size: o.minhash_size,
        lsh_bands: o.lsh_bands,
        min_similarity: o.min_similarity,
    };
    let params = DryRunParams {
        path: o.path.as_str(),
        filter_files: &o.filter_files,
        config: &config,
        ignore_prefixes: &ignore,
        lang_filter: o.lang,
        language_tables: o.language_tables,
    };
    analyze::run_dry(&params)
}

pub(in crate::bin_cli::dispatch) fn dispatch_rules(o: RulesDispatchOptions<'_>) -> i32 {
    run_rules(o.cfg.py, o.cfg.rs, o.cfg.gate, o.lang);
    0
}

pub(in crate::bin_cli::dispatch) fn dispatch_viz(o: VizDispatchOptions) -> i32 {
    let ignore = util::merge_check_ignore_prefixes(&o.ignore);
    util::validate_paths(&o.paths);
    let request = VizRequest {
        selection: VizSelection {
            zoom: o.zoom,
            num_nodes: o.num_nodes,
            level: o.level,
        },
        focus: o.focus.as_deref(),
    };
    if let Err(e) = run_viz(
        &o.out,
        &o.paths,
        o.lang,
        &ignore,
        &request,
        o.language_tables,
    ) {
        eprint_viz_error(&e);
        return 1;
    }
    0
}

fn eprint_viz_error(e: &std::io::Error) {
    let msg = e.to_string();
    if msg.starts_with("Error:") {
        eprintln!("{msg}");
    } else {
        eprintln!("Error: {msg}");
    }
}

pub(in crate::bin_cli::dispatch) fn dispatch_test(o: TestDispatchOptions<'_>) -> i32 {
    let ignore = o.test_cfg.merged_ignore(&o.ignore);
    run_test_command(crate::bin_cli::test_cmd::TestCommandArgs {
        invocation: o.invocation,
        main_branch: o.main_branch.as_deref(),
        base_branch: o.base_branch.as_deref(),
        dry_run: o.dry_run,
        metrics: o.metrics,
        jobs: o.jobs.unwrap_or_else(|| o.test_cfg.command_jobs()),
        ignore: &ignore,
        extra: &o.extra,
        lang_filter: o.lang,
        test_cfg: o.test_cfg,
        gate_config: o.cfg.gate,
        language_tables: o.cfg.language_tables,
    })
}

#[cfg(test)]
mod viz_error_tests {
    use super::*;
    use std::io::{Error, ErrorKind};
    use std::path::PathBuf;

    #[test]
    fn eprint_viz_error_both_prefix_branches() {
        eprint_viz_error(&Error::new(
            ErrorKind::InvalidInput,
            "Error: found rust files",
        ));
        eprint_viz_error(&Error::new(
            ErrorKind::InvalidInput,
            "No source files found.",
        ));
    }

    #[test]
    fn dispatch_viz_prints_reclamp_without_double_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.py"), "x = 1\n").unwrap();
        let code = dispatch_viz(VizDispatchOptions {
            lang: None,
            out: tmp.path().join("g.mmd"),
            paths: vec![tmp.path().to_string_lossy().into_owned()],
            zoom: None,
            num_nodes: None,
            level: None,
            focus: None,
            ignore: vec![],
            language_tables: kiss::LanguageTablesPresent::none(),
        });
        assert_eq!(code, 1);
        let empty = tempfile::tempdir().unwrap();
        let empty_code = dispatch_viz(VizDispatchOptions {
            lang: None,
            out: PathBuf::from("g.mmd"),
            paths: vec![empty.path().to_string_lossy().into_owned()],
            zoom: None,
            num_nodes: None,
            level: None,
            focus: None,
            ignore: vec![],
            language_tables: kiss::LanguageTablesPresent::both(),
        });
        assert_eq!(empty_code, 1);
    }
}
