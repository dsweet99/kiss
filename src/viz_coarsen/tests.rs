use super::*;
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

fn weights(c: &Clustering) -> Vec<(String, String, usize)> {
    c.edges
        .iter()
        .map(|(&(a, b), u)| (c.titles[a].clone(), c.titles[b].clone(), u.len()))
        .collect()
}

fn s(x: &str) -> String {
    x.to_string()
}

const PKGS: [&str; 8] = ["a", "a.x", "a.y", "b.p", "b.q", "b.r", "b.s", "c"];

#[test]
fn identity_keeps_every_module() {
    let g = toy(&PKGS, &[(1, 3), (2, 3)]);
    let c = identity(&g);
    assert_eq!(c.titles.len(), PKGS.len());
    assert_eq!(
        weights(&c),
        [(s("a.x"), s("b.p"), 1), (s("a.y"), s("b.p"), 1)]
    );
}

#[test]
fn level_groups_by_module_prefix_with_weights() {
    let g = toy(&PKGS, &[(1, 3), (2, 4), (3, 7), (1, 2)]);
    let c = by_level(&g, 1);
    assert_eq!(c.titles, ["a", "b", "c"]);
    assert_eq!(c.members[0], [0, 1, 2]);
    assert_eq!(weights(&c), [(s("a"), s("b"), 2), (s("b"), s("c"), 1)]);
}

#[test]
fn target_collapses_the_smallest_package_first() {
    let g = toy(&PKGS, &[]);
    let c = to_target(&g, 6);
    assert_eq!(c.titles, ["a", "b.p", "b.q", "b.r", "b.s", "c"]);
    assert_eq!(c.members[0].len(), 3);
    let c = to_target(&g, 3);
    assert_eq!(c.titles, ["a", "b", "c"]);
}

#[test]
fn target_is_met_exactly_and_deterministically() {
    let g = toy(&PKGS, &[(0, 7), (3, 4), (5, 6)]);
    for n in 1..=PKGS.len() + 2 {
        let c = to_target(&g, n);
        assert_eq!(c.titles.len(), n.min(PKGS.len()), "target {n}");
        assert_eq!(format!("{:?}", to_target(&g, n)), format!("{c:?}"));
        let mut all: Vec<usize> = c.members.concat();
        all.sort_unstable();
        assert_eq!(all, (0..PKGS.len()).collect::<Vec<_>>());
    }
    assert_eq!(to_target(&g, 1).titles, ["codebase"]);
}

#[test]
fn partial_merge_joins_the_sibling_with_most_dependencies() {
    let g = toy(
        &["p.a", "p.b", "p.c", "p.d.x", "p.d.y"],
        &[(0, 2), (2, 0), (1, 3)],
    );
    let c = to_target(&g, 3);
    assert_eq!(c.titles.len(), 3);
    let merged = c.titles.iter().find(|t| t.starts_with("p.{")).unwrap();
    assert!(merged.contains('a') && merged.contains('c'), "{merged}");
}

#[test]
fn titles_use_the_language_tag_only_when_tagged() {
    let mut g = toy(&["py.a"], &[]);
    g.lang_depth = 1;
    let key = [s("py"), s("a")];
    assert_eq!(key_title(&g, &key), "a");
    g.tagged = true;
    assert_eq!(key_title(&g, &key), "py:a");
    assert_eq!(key_title(&g, &key[..1]), "py");
    assert_eq!(key_title(&g, &[]), "codebase");
}

#[test]
fn zoom_maps_to_a_node_count() {
    assert_eq!(target_node_count(0, 0.5), 1);
    assert_eq!(target_node_count(101, 0.0), 1);
    assert_eq!(target_node_count(101, 0.5), 51);
    assert_eq!(target_node_count(101, 1.0), 101);
}

#[test]
fn cycle_edges_are_the_edges_inside_strong_components() {
    let edges = [(0, 1), (1, 0), (1, 2)];
    assert_eq!(
        cycle_edges(3, edges.iter()),
        BTreeSet::from([(0, 1), (1, 0)])
    );
    assert!(cycle_edges(3, [(0, 1)].iter()).is_empty());
}
