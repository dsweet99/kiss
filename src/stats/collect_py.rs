use super::metric_stats::MetricStats;
use crate::parsing::ParsedFile;
use crate::py_metrics::{PyWalkAction, compute_file_metrics, walk_py_ast};
use rayon::prelude::*;

impl MetricStats {
    pub fn collect(parsed_files: &[&ParsedFile]) -> Self {
        parsed_files
            .par_iter()
            .map(|parsed| {
                let mut stats = Self::default();
                let fm = compute_file_metrics(parsed);
                stats.statements_per_file.push(fm.statements);
                stats.lines_per_file.push(parsed.source.lines().count());
                stats.functions_per_file.push(fm.functions);
                stats.interface_types_per_file.push(fm.interface_types);
                stats.concrete_types_per_file.push(fm.concrete_types);

                let fname = parsed
                    .path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if fname != "__init__.py" {
                    stats.imported_names_per_file.push(fm.imports);
                }
                let mut visitor = StatsVisitor { stats: &mut stats };
                walk_py_ast(
                    parsed.tree.root_node(),
                    &parsed.source,
                    &mut |a| visitor.process(a),
                    false,
                );
                stats
            })
            .reduce(Self::default, |mut a, b| {
                a.merge(b);
                a
            })
    }
}

pub(crate) struct StatsVisitor<'a> {
    pub(crate) stats: &'a mut MetricStats,
}

impl StatsVisitor<'_> {
    pub(crate) fn process(&mut self, action: PyWalkAction<'_>) {
        match action {
            PyWalkAction::Function(visit) => push_py_fn_metrics(self.stats, visit.metrics),
            PyWalkAction::Class(visit) => self.stats.methods_per_class.push(visit.metrics.methods),
        }
    }
}

pub(crate) fn push_py_fn_metrics(stats: &mut MetricStats, m: &crate::py_metrics::FunctionMetrics) {
    stats.statements_per_function.push(m.statements);
    stats.arguments_positional.push(m.arguments_positional);
    stats.arguments_keyword_only.push(m.arguments_keyword_only);
    stats.max_indentation.push(m.max_indentation);
    stats.nested_function_depth.push(m.nested_function_depth);
    stats.returns_per_function.push(m.returns);
    stats.return_values_per_function.push(m.max_return_values);
    stats.branches_per_function.push(m.branches);
    stats.local_variables_per_function.push(m.local_variables);
    stats
        .statements_per_try_block
        .push(m.max_try_block_statements);
    stats.boolean_parameters.push(m.boolean_parameters);
    stats.annotations_per_function.push(m.decorators);
    stats.calls_per_function.push(m.calls);
}

#[cfg(test)]
mod touch_witness {
    use super::*;
    use crate::py_metrics::{FunctionMetrics, PyWalkAction};
    use crate::stats::MetricStats;

    impl StatsVisitor<'_> {
        fn witness_for_touch<'a>(stats: &'a mut MetricStats) -> StatsVisitor<'a> {
            StatsVisitor { stats }
        }
    }

    #[test]
    fn witness_stats_visitor() {
        let mut stats = MetricStats::default();
        let metrics = FunctionMetrics::default();
        let mut visitor = StatsVisitor::witness_for_touch(&mut stats);
        visitor.process(PyWalkAction::Function(crate::py_metrics::FunctionVisit {
            name: "f",
            metrics: &metrics,
            line: 1,
            inside_class: false,
        }));
        assert_eq!(stats.statements_per_function.len(), 1);
    }
}
