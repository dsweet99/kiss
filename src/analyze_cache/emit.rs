use crate::analyze::FocusFilter;
use kiss::check_universe_cache::FullCheckCache;
use kiss::cli_output::{print_duplicates, print_final_status, print_violations};

use crate::analyze::{filter_duplicates_by_focus, filter_viols_by_focus};
use kiss::{DuplicateCluster, GateConfig, Violation};

pub(super) fn cached_duplicates(
    cache: FullCheckCache,
    gate_config: &GateConfig,
    focus: &FocusFilter,
) -> (
    Vec<Violation>,
    Vec<DuplicateCluster>,
    Vec<DuplicateCluster>,
    FullCheckCache,
) {
    let mut viols: Vec<Violation> = cache
        .base_violations
        .iter()
        .map(|v| v.clone().into_violation())
        .collect();
    viols.extend(
        cache
            .graph_violations
            .iter()
            .map(|v| v.clone().into_violation()),
    );
    let viols = filter_viols_by_focus(viols, focus);

    let (py_dups, rs_dups) = if gate_config.duplication_enabled {
        (
            filter_duplicates_by_focus(
                cache
                    .py_duplicates
                    .iter()
                    .map(|c| DuplicateCluster {
                        avg_similarity: c.avg_similarity,
                        chunks: c.chunks.iter().map(|cc| cc.clone().into_chunk()).collect(),
                    })
                    .collect(),
                focus,
            ),
            filter_duplicates_by_focus(
                cache
                    .rs_duplicates
                    .iter()
                    .map(|c| DuplicateCluster {
                        avg_similarity: c.avg_similarity,
                        chunks: c.chunks.iter().map(|cc| cc.clone().into_chunk()).collect(),
                    })
                    .collect(),
                focus,
            ),
        )
    } else {
        (Vec::new(), Vec::new())
    };

    (viols, py_dups, rs_dups, cache)
}

pub(super) fn emit_cached_bypass(
    cache: FullCheckCache,
    opts: &crate::analyze::AnalyzeOptions<'_>,
    focus: &FocusFilter,
) -> bool {
    let (viols, py_dups, rs_dups, cache) = cached_duplicates(cache, opts.gate_config, focus);
    print_cached_header(&cache);
    print_violations(&viols);
    print_duplicates("Python", &py_dups);
    print_duplicates("Rust", &rs_dups);
    let has_violations = !(viols.is_empty() && py_dups.is_empty() && rs_dups.is_empty());
    print_final_status(has_violations);
    !has_violations
}

pub(super) fn emit_cached_gated(
    cache: FullCheckCache,
    opts: &crate::analyze::AnalyzeOptions<'_>,
    focus: &FocusFilter,
) -> bool {
    let (viols, py_dups, rs_dups, cache) = cached_duplicates(cache, opts.gate_config, focus);
    print_cached_header(&cache);
    print_violations(&viols);
    print_duplicates("Python", &py_dups);
    print_duplicates("Rust", &rs_dups);
    let has_violations = !(viols.is_empty() && py_dups.is_empty() && rs_dups.is_empty());
    print_final_status(has_violations);
    !has_violations
}

fn print_cached_header(cache: &FullCheckCache) {
    println!(
        "Analyzed: {} files, {} code_units, {} statements, {} graph_nodes, {} graph_edges",
        cache.py_file_count + cache.rs_file_count,
        cache.code_unit_count,
        cache.statement_count,
        cache.graph_nodes,
        cache.graph_edges
    );
}
