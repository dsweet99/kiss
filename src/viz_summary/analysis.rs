use crate::viz_coarsen::{Clustering, cycle_edges};
use petgraph::algo::tarjan_scc;
use petgraph::graph::DiGraph;
use std::collections::{BTreeMap, BTreeSet};

pub struct Facts {
    pub cycles: Vec<Vec<usize>>,
    pub breaks: Vec<(usize, usize)>,
    pub layers: Vec<Vec<usize>>,
}

pub fn cycle_groups(c: &Clustering) -> Vec<Vec<usize>> {
    let mut graph: DiGraph<usize, ()> = DiGraph::new();
    let ids: Vec<_> = (0..c.titles.len()).map(|i| graph.add_node(i)).collect();
    for &(a, b) in c.edges.keys() {
        graph.add_edge(ids[a], ids[b], ());
    }
    let mut out: Vec<Vec<usize>> = tarjan_scc(&graph)
        .into_iter()
        .filter(|scc| scc.len() > 1)
        .map(|scc| {
            let mut m: Vec<usize> = scc.into_iter().map(|i| graph[i]).collect();
            m.sort_by(|a, b| c.titles[*a].cmp(&c.titles[*b]));
            m
        })
        .collect();
    out.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    out
}

fn is_acyclic(n: usize, edges: &BTreeSet<(usize, usize)>) -> bool {
    cycle_edges(n, edges.iter()).is_empty()
}

pub fn break_edges(c: &Clustering) -> Vec<(usize, usize)> {
    let n = c.titles.len();
    let weight = |e: &(usize, usize)| c.edges.get(e).map_or(0, Vec::len);
    let rank = |e: &(usize, usize)| (weight(e), c.titles[e.0].clone(), c.titles[e.1].clone());
    let mut kept: BTreeSet<(usize, usize)> = c.edges.keys().copied().collect();
    let mut removed: Vec<(usize, usize)> = Vec::new();
    loop {
        let cyclic = cycle_edges(n, kept.iter());
        let Some(&lightest) = cyclic.iter().min_by_key(|e| rank(e)) else {
            break;
        };
        kept.remove(&lightest);
        removed.push(lightest);
    }
    let mut needed: Vec<(usize, usize)> = Vec::new();
    for e in removed.into_iter().rev() {
        kept.insert(e);
        if !is_acyclic(n, &kept) {
            kept.remove(&e);
            needed.push(e);
        }
    }
    needed.sort_by_key(|e| rank(e));
    needed
}

pub fn layers(c: &Clustering) -> Vec<Vec<usize>> {
    let mut graph = kiss::DependencyGraph::new();
    for title in &c.titles {
        graph.get_or_create_node(title);
    }
    for &(a, b) in c.edges.keys() {
        graph.add_dependency(&c.titles[a], &c.titles[b]);
    }
    let index: BTreeMap<&str, usize> = c
        .titles
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();
    kiss::compute_layers(&graph)
        .layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .filter_map(|t| index.get(t.as_str()).copied())
                .collect()
        })
        .collect()
}

pub fn facts(c: &Clustering) -> Facts {
    Facts {
        cycles: cycle_groups(c),
        breaks: break_edges(c),
        layers: layers(c),
    }
}

pub fn ranking(c: &Clustering, incoming: bool, limit: usize) -> Vec<(usize, usize, usize)> {
    let mut weight = vec![0usize; c.titles.len()];
    let mut peers = vec![0usize; c.titles.len()];
    for (&(a, b), under) in &c.edges {
        let at = if incoming { b } else { a };
        weight[at] += under.len();
        peers[at] += 1;
    }
    let mut rows: Vec<(usize, usize, usize)> = (0..c.titles.len())
        .filter(|&i| weight[i] > 0)
        .map(|i| (i, weight[i], peers[i]))
        .collect();
    rows.sort_by(|x, y| {
        y.1.cmp(&x.1)
            .then_with(|| c.titles[x.0].cmp(&c.titles[y.0]))
    });
    rows.truncate(limit);
    rows
}
