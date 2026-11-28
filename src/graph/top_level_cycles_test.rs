use super::*;
use std::path::PathBuf;

fn graph_of(modules: &[&str], deps: &[(&str, &str)]) -> DependencyGraph {
    let mut g = DependencyGraph::new();
    for m in modules {
        g.get_or_create_node(m);
        g.paths.insert((*m).to_string(), PathBuf::from(format!("{m}.rs")));
    }
    for (a, b) in deps {
        g.add_dependency(a, b);
    }
    g
}

#[test]
fn file_acyclic_graph_can_have_top_level_cycle() {
    let g = graph_of(
        &["a.x", "a.y", "b.z", "c"],
        &[("a.x", "b.z"), ("b.z", "a.y"), ("c", "a.x")],
    );
    assert!(g.find_cycles().cycles.is_empty());
    let cycles = top_level_cycles(&g);
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].members, vec!["a", "b"]);
    assert_eq!(
        cycles[0].file_edges,
        vec![("a.x".into(), "b.z".into()), ("b.z".into(), "a.y".into())]
    );
}

#[test]
fn shared_root_package_is_stripped() {
    let g = graph_of(
        &["pkg", "pkg.a.m", "pkg.b.n"],
        &[("pkg.a.m", "pkg.b.n"), ("pkg.b.n", "pkg.a.m"), ("pkg", "pkg.a.m")],
    );
    let cycles = top_level_cycles(&g);
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].members, vec!["pkg.a", "pkg.b"]);
    assert_eq!(top_level_of("pkg", 1), "pkg");
}

#[test]
fn inline_module_suffix_maps_to_its_file_top_level() {
    assert_eq!(top_level_of("graph::dependency_graph", 0), "graph");
    assert_eq!(top_level_of("a.b::inner", 0), "a");
    let g = graph_of(&["a.x::t", "a.y", "b"], &[("a.x::t", "b"), ("b", "a.y")]);
    assert_eq!(top_level_cycles(&g)[0].members, vec!["a", "b"]);
}

#[test]
fn witness_is_smallest_file_edge_and_intra_top_edges_ignored() {
    let g = graph_of(
        &["a.p", "a.q", "b.r"],
        &[("a.q", "b.r"), ("a.p", "b.r"), ("b.r", "a.q"), ("a.p", "a.q")],
    );
    let cycle = &top_level_cycles(&g)[0];
    assert_eq!(cycle.file_edges[0], ("a.p".into(), "b.r".into()));
    assert_eq!(cycle.file_edges.len(), 2);
}

#[test]
fn no_cycles_for_empty_or_single_module_graphs() {
    assert!(top_level_cycles(&DependencyGraph::new()).is_empty());
    assert!(top_level_cycles(&graph_of(&["solo"], &[])).is_empty());
    assert_eq!(common_prefix_len(&[]), 0);
}

#[test]
fn cycle_sizes_cover_every_top_level_module() {
    let g = graph_of(&["a.x", "b.y", "c"], &[("a.x", "b.y"), ("b.y", "a.x")]);
    let sizes = top_level_cycle_sizes(&g);
    assert_eq!(sizes.get("a"), Some(&2));
    assert_eq!(sizes.get("b"), Some(&2));
    assert_eq!(sizes.get("c"), Some(&0));
}
