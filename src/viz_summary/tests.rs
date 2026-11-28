use super::*;
use crate::viz_coarsen::by_level;
use crate::viz_model::VizNode;

fn toy(names: &[&str], edges: &[(usize, usize)]) -> VizGraph {
    VizGraph {
        nodes: names
            .iter()
            .map(|n| VizNode {
                name: (*n).to_string(),
                segs: n.split('.').map(str::to_string).collect(),
                path: None,
            })
            .collect(),
        edges: edges.iter().copied().collect(),
        lang_depth: 0,
        tagged: false,
    }
}

fn cyclic() -> VizGraph {
    toy(
        &["app.main", "app.cli", "core.a", "core.b", "core.c", "util"],
        &[(0, 2), (0, 3), (1, 2), (1, 4), (2, 5), (3, 5), (4, 1)],
    )
}

fn summary(g: &VizGraph, level: usize) -> String {
    let mut out = Vec::new();
    write_summary(&mut out, g, &by_level(g, level), level).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn breaks_are_the_lightest_edges_that_remove_every_cycle() {
    let g = cyclic();
    let c = by_level(&g, 1);
    let f = analysis::facts(&c);
    let title = |i: usize| c.titles[i].as_str();
    assert_eq!(f.cycles.len(), 1);
    assert_eq!(
        f.cycles[0].iter().map(|&i| title(i)).collect::<Vec<_>>(),
        ["app", "core"]
    );
    let breaks: Vec<(&str, &str)> = f
        .breaks
        .iter()
        .map(|&(a, b)| (title(a), title(b)))
        .collect();
    assert_eq!(breaks, [("core", "app")]);
    let layers: Vec<Vec<&str>> = f
        .layers
        .iter()
        .map(|l| l.iter().map(|&i| title(i)).collect())
        .collect();
    assert_eq!(layers, [vec!["util"], vec!["app", "core"]]);
}

#[test]
fn break_set_is_minimal() {
    let g = toy(&["a", "b", "c"], &[(0, 1), (1, 0), (1, 2), (2, 1)]);
    let c = by_level(&g, 1);
    let breaks = analysis::break_edges(&c);
    assert_eq!(breaks.len(), 2, "{breaks:?}");
    let mut kept: std::collections::BTreeSet<(usize, usize)> = c.edges.keys().copied().collect();
    for e in &breaks {
        kept.remove(e);
    }
    assert!(crate::viz_coarsen::cycle_edges(3, kept.iter()).is_empty());
}

#[test]
fn summary_reports_cycles_violations_layers_rankings_and_diagram() {
    let md = summary(&cyclic(), 1);
    assert!(md.starts_with("# Architecture summary (level 1)\n"), "{md}");
    assert!(md.contains("1. `app`, `core` (2 groups)"), "{md}");
    assert!(
        md.contains("- `core → app` (1): `core.c → app.cli`"),
        "{md}"
    );
    assert!(md.contains("| 1 | `app`, `core` |\n| 0 | `util` |"), "{md}");
    assert!(md.contains("| `core` | 4 | 1 |"), "{md}");
    assert!(
        md.contains("| `util` | 2 | 1 |\n") && md.contains("| `util` | 2 |\n"),
        "{md}"
    );
    assert!(md.contains("```mermaid\ngraph LR\n"), "{md}");
    assert!(md.trim_end().ends_with("```"), "{md}");
}

#[test]
fn acyclic_summary_has_no_violation_section() {
    let g = toy(&["a.x", "b.y"], &[(0, 1)]);
    let md = summary(&g, 1);
    assert!(
        md.contains("## Dependency cycles between groups\n\nNone."),
        "{md}"
    );
    assert!(!md.contains("Candidate layering violations"), "{md}");
}

#[test]
fn long_underlying_edge_lists_are_truncated() {
    let names: Vec<String> = (0..8)
        .map(|i| format!("a.m{i}"))
        .chain(["b.t".to_string()])
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut edges: Vec<(usize, usize)> = (0..7).map(|i| (i, 8)).collect();
    edges.push((8, 7));
    let md = summary(&toy(&refs, &edges), 1);
    assert!(md.contains("- `b → a` (1): `b.t → a.m7`"), "{md}");
    let heavy = toy(
        &refs,
        &[
            (0, 8),
            (8, 0),
            (8, 1),
            (8, 2),
            (8, 3),
            (8, 4),
            (8, 5),
            (8, 6),
        ],
    );
    let md = summary(&heavy, 1);
    assert!(md.contains("- `a → b` (1)"), "{md}");
    let mut many: Vec<(usize, usize)> = (0..7).map(|i| (8, i)).collect();
    many.extend((0..7).map(|i| (i, 8)));
    let md = summary(&toy(&refs, &many), 1);
    assert!(md.contains(", +2 more"), "{md}");
}
