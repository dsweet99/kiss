use crate::viz_model::VizGraph;
use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};
use std::collections::{BTreeMap, BTreeSet};

mod auto;
mod tree;

pub use auto::{AUTO_MAX_GROUPS, AUTO_MIN_GROUPS, auto_groups, by_level_capped};
pub use tree::to_target;

#[cfg(test)]
mod tests;

pub type EdgeMap = BTreeMap<(usize, usize), Vec<(usize, usize)>>;

#[derive(Debug, Clone, Default)]
pub struct Clustering {
    pub titles: Vec<String>,
    pub members: Vec<Vec<usize>>,
    pub edges: EdgeMap,
}

#[derive(Debug, Clone)]
pub(crate) struct Group {
    pub key: Vec<String>,
    pub title: String,
    pub members: Vec<usize>,
}

pub(crate) fn key_title(g: &VizGraph, key: &[String]) -> String {
    if key.is_empty() {
        return "codebase".to_string();
    }
    let rest = key[g.lang_depth.min(key.len())..].join(".");
    match (g.lang_depth, rest.is_empty(), g.tagged) {
        (0, _, _) | (_, false, false) => format!("{}{rest}", g.title_prefix),
        (_, true, _) => key[0].clone(),
        (_, false, true) => format!("{}:{rest}", key[0]),
    }
}

pub(crate) fn groups_from_keys(g: &VizGraph, keys: &[Vec<String>]) -> Vec<Group> {
    let mut by_key: BTreeMap<&Vec<String>, Vec<usize>> = BTreeMap::new();
    for (i, key) in keys.iter().enumerate() {
        by_key.entry(key).or_default().push(i);
    }
    by_key
        .into_iter()
        .map(|(key, members)| {
            let title = match members.as_slice() {
                [only] if g.nodes[*only].segs == *key => g.nodes[*only].name.clone(),
                _ => key_title(g, key),
            };
            Group {
                key: key.clone(),
                title,
                members,
            }
        })
        .collect()
}

pub(crate) fn finish(g: &VizGraph, groups: Vec<Group>) -> Clustering {
    let mut node_to_cluster = vec![0; g.nodes.len()];
    for (ci, group) in groups.iter().enumerate() {
        for &m in &group.members {
            node_to_cluster[m] = ci;
        }
    }
    let mut edges: EdgeMap = BTreeMap::new();
    for &(a, b) in &g.edges {
        let (ca, cb) = (node_to_cluster[a], node_to_cluster[b]);
        if ca != cb {
            edges.entry((ca, cb)).or_default().push((a, b));
        }
    }
    let (titles, members) = groups.into_iter().map(|gr| (gr.title, gr.members)).unzip();
    Clustering {
        titles,
        members,
        edges,
    }
}

#[must_use]
pub fn identity(g: &VizGraph) -> Clustering {
    let groups = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| Group {
            key: n.segs.clone(),
            title: n.name.clone(),
            members: vec![i],
        })
        .collect();
    finish(g, groups)
}

#[must_use]
pub fn by_level(g: &VizGraph, level: usize) -> Clustering {
    let depth = g.lang_depth + level;
    let keys: Vec<Vec<String>> = g
        .nodes
        .iter()
        .map(|n| n.segs[..depth.min(n.segs.len())].to_vec())
        .collect();
    finish(g, groups_from_keys(g, &keys))
}

pub(crate) fn target_node_count(node_count: usize, zoom: f64) -> usize {
    if node_count <= 1 || zoom <= 0.0 {
        return 1;
    }
    let z = zoom.clamp(0.0, 1.0);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    {
        let span = (node_count - 1) as f64;
        1 + ((z * span).round() as usize).min(node_count - 1)
    }
}

#[must_use]
pub fn cycle_edges<'a>(
    node_count: usize,
    edges: impl Iterator<Item = &'a (usize, usize)>,
) -> BTreeSet<(usize, usize)> {
    let mut graph: DiGraph<(), ()> = DiGraph::new();
    let ids: Vec<NodeIndex> = (0..node_count).map(|_| graph.add_node(())).collect();
    let edges: Vec<(usize, usize)> = edges.copied().collect();
    for &(a, b) in &edges {
        graph.add_edge(ids[a], ids[b], ());
    }
    let mut component = vec![usize::MAX; node_count];
    for (ci, scc) in tarjan_scc(&graph).into_iter().enumerate() {
        if scc.len() > 1 {
            for idx in scc {
                component[idx.index()] = ci;
            }
        }
    }
    edges
        .into_iter()
        .filter(|&(a, b)| component[a] != usize::MAX && component[a] == component[b])
        .collect()
}
