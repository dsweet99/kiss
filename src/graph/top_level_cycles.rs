use std::collections::{BTreeMap, BTreeSet};

use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

use super::DependencyGraph;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopLevelCycle {
    pub members: Vec<String>,
    pub file_edges: Vec<(String, String)>,
}

fn graph_modules(graph: &DependencyGraph) -> Vec<&String> {
    graph.paths.keys().filter(|m| graph.nodes.contains_key(*m)).collect()
}

#[must_use]
pub fn top_level_cycle_sizes(graph: &DependencyGraph) -> BTreeMap<String, usize> {
    let modules = graph_modules(graph);
    let prefix_len = common_prefix_len(&modules);
    let mut out: BTreeMap<String, usize> = modules
        .iter()
        .map(|m| (top_level_of(m, prefix_len), 0))
        .collect();
    for cycle in top_level_cycles(graph) {
        for member in &cycle.members {
            out.insert(member.clone(), cycle.members.len());
        }
    }
    out
}

#[must_use]
pub fn top_level_cycles(graph: &DependencyGraph) -> Vec<TopLevelCycle> {
    let prefix_len = common_prefix_len(&graph_modules(graph));
    let edges = graph.cycle_graph();
    let mut witness: BTreeMap<(String, String), (String, String)> = BTreeMap::new();
    for e in edges.edge_indices() {
        let Some((a, b)) = edges.edge_endpoints(e) else {
            continue;
        };
        let (from, to) = (&edges[a], &edges[b]);
        if !graph.paths.contains_key(from) || !graph.paths.contains_key(to) {
            continue;
        }
        let key = (top_level_of(from, prefix_len), top_level_of(to, prefix_len));
        if key.0 == key.1 {
            continue;
        }
        let candidate = (from.clone(), to.clone());
        witness
            .entry(key)
            .and_modify(|w| *w = std::cmp::min(w.clone(), candidate.clone()))
            .or_insert(candidate);
    }
    cycles_of(&witness)
}

fn cycles_of(witness: &BTreeMap<(String, String), (String, String)>) -> Vec<TopLevelCycle> {
    let mut contracted: DiGraph<String, ()> = DiGraph::new();
    let mut index: BTreeMap<&str, NodeIndex> = BTreeMap::new();
    for (from, to) in witness.keys() {
        let a = *index.entry(from).or_insert_with(|| contracted.add_node(from.clone()));
        let b = *index.entry(to).or_insert_with(|| contracted.add_node(to.clone()));
        contracted.add_edge(a, b, ());
    }
    let mut out: Vec<TopLevelCycle> = tarjan_scc(&contracted)
        .into_iter()
        .filter(|scc| scc.len() > 1)
        .map(|scc| {
            let members: BTreeSet<String> = scc.iter().map(|&i| contracted[i].clone()).collect();
            let file_edges = witness
                .iter()
                .filter(|((f, t), _)| members.contains(f) && members.contains(t))
                .map(|(_, w)| w.clone())
                .collect();
            TopLevelCycle {
                members: members.into_iter().collect(),
                file_edges,
            }
        })
        .collect();
    out.sort_by(|a, b| a.members.cmp(&b.members));
    out
}

fn segments(module: &str) -> Vec<&str> {
    let file_module = module.split("::").next().unwrap_or(module);
    file_module.split('.').collect()
}

fn common_prefix_len(modules: &[&String]) -> usize {
    let mut iter = modules.iter().map(|m| segments(m));
    let Some(first) = iter.next() else {
        return 0;
    };
    let mut len = first.len();
    for segs in iter {
        len = len.min(first.iter().zip(&segs).take_while(|(a, b)| a == b).count());
    }
    if modules.len() > 1 { len } else { 0 }
}

#[must_use]
pub(crate) fn top_level_of(module: &str, prefix_len: usize) -> String {
    let segs = segments(module);
    let end = (prefix_len + 1).min(segs.len());
    segs[..end].join(".")
}

#[cfg(test)]
#[path = "top_level_cycles_test.rs"]
mod top_level_cycles_test;
