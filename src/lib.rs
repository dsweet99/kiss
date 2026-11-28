#![allow(clippy::redundant_pub_crate)]
#![allow(clippy::must_use_candidate)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]

#[cfg(all(test, target_os = "linux"))]
#[used]
#[allow(non_upper_case_globals)]
#[unsafe(link_section = ".init_array")]
static prefer_tmpfs_tmpdir_init: extern "C" fn() = {
    extern "C" fn init() {
        if std::env::var_os("TMPDIR").is_none() && std::path::Path::new("/dev/shm").is_dir() {
            unsafe { std::env::set_var("TMPDIR", "/dev/shm") };
        }
    }
    init
};

pub mod kiss_publication_barrier;
pub mod rpytest_runner;
pub mod subprocess_observer;
pub mod test_progress;

pub mod cli_output;
pub mod config;
pub mod config_gen;
pub mod defaults;
pub mod gate_config;
pub mod host_parallelism;
pub mod py_imports;
pub mod py_metrics;
pub mod shared_helpers;
pub mod violation;

pub mod check_cache;
pub mod check_universe_cache;
pub mod comments;
pub mod counts;
pub mod discovery;
pub mod duplication;
pub mod graph;
pub mod layout_cycles;
pub mod minhash;
pub mod parsing;
pub mod stats;
pub mod stats_detailed;
pub mod test_cache_policy;
pub mod test_records;
pub mod test_refs;
pub mod test_section_config;
pub mod test_state_lock;
pub(crate) mod test_toml;
mod test_section_toml;
pub mod units;
pub mod watch_report;

pub mod code_roles;

pub fn test_state_dir(repo_root: &std::path::Path) -> std::path::PathBuf {
    repo_root.join(".kiss").join("test")
}
pub mod lang_analysis;
pub mod rust_counts;
pub mod rust_fn_metrics;
pub mod rust_graph;
pub mod rust_include;
mod rust_parallel;
pub mod rust_parsing;
pub mod rust_test_refs;
pub mod rust_units;

pub mod global_metrics;
pub mod layout_layers;
pub mod layout_output;

#[cfg(test)]
pub mod test_utils;

pub use cli_output::print_dry_results;
pub use comments::{
    COMMENT_METRIC, DOC_METRIC, collect_comment_violations, collect_comment_violations_with_roles,
    collect_doc_violations, collect_doc_violations_with_roles, has_non_doc_comments,
    has_non_doc_comments_with_roles,
};
pub use config::{
    Config, ConfigError, ConfigPathOverrideGuard, LanguageTablesPresent, active_kissconfig_path,
    find_repo_root, is_similar, kissconfig_path_for_repo, kissconfig_path_from_cwd,
    missing_language_table_message, reject_unconfigured_languages, set_config_path_override,
};
pub use counts::analyze_file;
pub use counts::analyze_file_with_statement_count;
pub use defaults::default_config_toml;
pub use discovery::{
    DEFAULT_CHECK_IGNORE_PREFIXES, Language, SourceFile, default_check_ignore_prefixes,
    find_python_files, find_rust_files, find_source_files, find_source_files_with_ignore,
    gather_files_by_lang, gather_files_by_lang_opts, ignore_prefix_matches,
    merge_check_ignore_prefixes, normalize_ignore_prefixes, path_ignored_by_prefixes,
    path_skipped_by_source_ignore, selector_ignored_by_prefixes, split_selector,
};
pub use duplication::{
    CodeChunk, DuplicateCluster, DuplicatePair, DuplicationConfig, MinHashSignature,
    cluster_duplicates, cluster_duplicates_from_chunks, detect_duplicates,
    detect_duplicates_from_chunks, extract_chunks_for_duplication,
    extract_chunks_for_duplication_with_roles, extract_rust_chunks_for_duplication,
    extract_rust_chunks_for_duplication_with_roles,
};
pub use gate_config::{
    GateConfig, MatchedUnitTestSecondsRule, catch_all_limit, exceeds_limit,
    format_nested_toml_table, limit_for_selector, matched_rule_for_selector, max_num_tests_for,
    time_gate_uses_path_prefixes,
};
pub use graph::{
    ContextDependencyGraph, CycleInfo, DependencyGraph, EdgeOrigin, GraphKeyMaxima,
    ModuleGraphMetrics, OrphanUnitFinding, OrphanUnitInput, RoleDependencyGraphs, TopLevelCycle,
    analyze_graph, top_level_cycle_sizes, top_level_cycles,
    build_dependency_graph, build_python_context_graph, collect_orphan_entry_callables,
    collect_orphan_entry_paths, compute_cyclomatic_complexity, graph_key_maxima,
    module_name_for_path, orphan_unit_violations, orphan_unit_violations_in_scope,
    orphan_violations, path_for_module_name,
};
pub use layout_cycles::{CycleBreakSuggestion, LayoutCycleAnalysis, analyze_cycles};
pub use layout_layers::{LayerInfo, compute_layers};
pub use layout_output::{LayoutAnalysis, LayoutMetrics, WhatIfAnalysis, format_markdown};
pub use parsing::{ParseError, ParsedFile, create_parser, parse_file, parse_files};
pub use py_metrics::{
    ClassMetrics, FileMetrics, FunctionMetrics, compute_class_metrics, compute_file_metrics,
    compute_function_metrics,
};
pub use shared_helpers::{
    cargo_target_linker_env, env_map_from_allowlist, host_cpu_count, json_entry_paths,
    python_test_env_map, pythonpath_for_tests, scrubbed_git_command,
};
pub use stats::{
    METRICS, MetricDef, MetricScope, MetricStats, PercentileSummary, compute_summaries,
    format_stats_table, get_metric_def,
};
pub use stats_detailed::{
    UnitMetrics, collect_detailed_py, collect_detailed_rs, collect_detailed_rs_with_roles,
    format_detailed_table, truncate,
};
pub use test_refs::is_in_test_directory;
pub use test_section_config::{
    TestSectionConfig, effective_python_pytest_args, pytest_plugin_cli_args,
};
pub use units::count_code_units;
pub use units::{CodeUnit, CodeUnitKind, extract_code_units};
pub use violation::{Violation, ViolationBuilder};

pub use rust_counts::{
    analyze_rust_file, analyze_rust_file_include_rollup,
    analyze_rust_file_include_rollup_with_roles, analyze_rust_file_with_roles,
};
pub use rust_fn_metrics::{
    RustFileMetrics, RustFunctionMetrics, RustTypeMetrics, compute_rust_file_metrics,
    compute_rust_file_metrics_with_roles, compute_rust_function_metrics, count_non_doc_attrs,
};
pub use rust_graph::{
    IncludeGraph, build_include_graph, build_rust_context_graph, build_rust_dependency_graph,
    build_rust_dependency_graph_with_roles, expand_rust_files,
};
pub use rust_parallel::{ParallelRustOutput, ParallelRustRequest, parallel_rust_analysis};
pub use rust_parsing::{ParsedRustFile, RustParseError, parse_rust_file, parse_rust_files};
pub use rust_test_refs::is_binary_entry_point;
pub use rust_units::{RustCodeUnit, extract_rust_code_units};

pub use code_roles::{
    CodeRole, FileComposition, RoleBuildError, SourceRoleIndex,
    is_default_pytest_collect_candidate, is_python_test_module_path, is_test_only_file,
};
pub use global_metrics::GlobalMetrics;

#[cfg(test)]
pub mod cwd_test_lock {
    use std::cell::Cell;
    use std::path::PathBuf;
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());
    thread_local! {
        static DEPTH: Cell<usize> = const { Cell::new(0) };
    }

    pub struct Guard {
        _lock: Option<std::sync::MutexGuard<'static, ()>>,
        original: Option<PathBuf>,
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            if let Some(original) = &self.original {
                let _ = std::env::set_current_dir(original);
            }
            DEPTH.set(DEPTH.get().saturating_sub(1));
        }
    }

    pub fn lock() -> Guard {
        let lock = (DEPTH.get() == 0).then(|| LOCK.lock().unwrap());
        DEPTH.set(DEPTH.get() + 1);
        Guard {
            _lock: lock,
            original: std::env::current_dir().ok(),
        }
    }
}
