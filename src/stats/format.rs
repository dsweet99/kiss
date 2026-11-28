use std::fmt::Write;

use super::percentile::PercentileSummary;

pub fn format_stats_table(summaries: &[PercentileSummary]) -> String {
    let header = format!(
        "{:<28} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5}",
        "metric_id", "N", "p50", "p90", "p95", "p99", "max"
    );
    let mut out = header;
    out.push('\n');
    out.push_str(&"-".repeat(out.trim_end_matches('\n').len()));
    out.push('\n');
    for s in summaries.iter().filter(|s| s.count > 0) {
        let _ = writeln!(
            out,
            "{:<28} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5}",
            s.metric_id, s.count, s.p50, s.p90, s.p95, s.p99, s.max
        );
    }
    out
}

#[cfg(test)]
fn config_key_for_fn_core(metric_id: &str) -> Option<&'static str> {
    Some(match metric_id {
        "statements_per_function" => "statements_per_function",
        "positional_args" => "arguments_positional",
        "keyword_only_args" => "arguments_keyword_only",
        "max_indentation_depth" => "max_indentation_depth",
        "nested_function_depth" => "nested_function_depth",
        "returns_per_function" => "returns_per_function",
        "return_values_per_function" => "return_values_per_function",
        _ => return None,
    })
}

#[cfg(test)]
fn config_key_for_fn_extra(metric_id: &str) -> Option<&'static str> {
    Some(match metric_id {
        "branches_per_function" => "branches_per_function",
        "local_variables_per_function" => "local_variables_per_function",
        "statements_per_try_block" => "statements_per_try_block",
        "boolean_parameters" => "boolean_parameters",
        "annotations_per_function" => "annotations_per_function",
        "calls_per_function" => "calls_per_function",
        "methods_per_class" => "methods_per_class",
        _ => return None,
    })
}

#[cfg(test)]
fn config_key_for_fn(metric_id: &str) -> Option<&'static str> {
    config_key_for_fn_core(metric_id).or_else(|| config_key_for_fn_extra(metric_id))
}

#[cfg(test)]
fn config_key_for_file(metric_id: &str) -> Option<&'static str> {
    Some(match metric_id {
        "statements_per_file" => "statements_per_file",
        "lines_per_file" => "lines_per_file",
        "functions_per_file" => "functions_per_file",
        "interface_types_per_file" => "interface_types_per_file",
        "concrete_types_per_file" => "concrete_types_per_file",
        "imported_names_per_file" => "imported_names_per_file",
        _ => return None,
    })
}

#[cfg(test)]
fn config_key_for_graph(metric_id: &str) -> Option<&'static str> {
    Some(match metric_id {
        "fan_in" => "fan_in",
        "fan_out" => "fan_out",
        "cycle_size" => "cycle_size",
        "top_level_cycle_size" => "top_level_cycle_size",
        "indirect_dependencies" => "indirect_dependencies",
        "dependency_depth" => "dependency_depth",
        _ => return None,
    })
}

#[cfg(test)]
pub(crate) fn config_key_for(metric_id: &str) -> Option<&'static str> {
    config_key_for_fn(metric_id)
        .or_else(|| config_key_for_file(metric_id))
        .or_else(|| config_key_for_graph(metric_id))
}
