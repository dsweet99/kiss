use crate::viz_facts::FileFacts;
use kiss::DependencyGraph;
use petgraph::visit::EdgeRef;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VizNode {
    pub name: String,
    pub segs: Vec<String>,
    pub path: Option<String>,
    pub facts: Option<FileFacts>,
}

#[derive(Debug, Clone, Default)]
pub struct VizGraph {
    pub nodes: Vec<VizNode>,
    pub edges: BTreeSet<(usize, usize)>,
    pub lang_depth: usize,
    pub tagged: bool,
    pub title_prefix: String,
}

impl VizGraph {
    pub fn attach_facts(&mut self, facts: &std::collections::HashMap<String, FileFacts>) {
        for node in &mut self.nodes {
            node.facts = node.path.as_ref().and_then(|p| facts.get(p)).cloned();
        }
    }
}

#[cfg(test)]
pub(crate) fn toy_graph(names: &[&str], edges: &[(usize, usize)]) -> VizGraph {
    VizGraph {
        nodes: names
            .iter()
            .map(|n| VizNode {
                name: (*n).to_string(),
                segs: n.split('.').map(str::to_string).collect(),
                path: None,
                facts: None,
            })
            .collect(),
        edges: edges.iter().copied().collect(),
        ..VizGraph::default()
    }
}

pub struct LangGraph<'a> {
    pub tag: &'a str,
    pub graph: &'a DependencyGraph,
}

fn graph_node_names(graph: &DependencyGraph) -> (BTreeSet<String>, BTreeSet<(String, String)>) {
    let cycle_graph = graph.cycle_graph();
    let edges: BTreeSet<(String, String)> = cycle_graph
        .edge_references()
        .map(|e| {
            (
                cycle_graph[e.source()].clone(),
                cycle_graph[e.target()].clone(),
            )
        })
        .filter(|(a, b)| a != b)
        .collect();
    let mut names: BTreeSet<String> = graph.nodes.keys().cloned().collect();
    for (a, b) in &edges {
        names.insert(a.clone());
        names.insert(b.clone());
    }
    (names, edges)
}

fn dotted_dir(dir: &Path) -> String {
    dir.components()
        .filter_map(|c| match c {
            Component::Normal(os) => os.to_str(),
            _ => None,
        })
        .filter(|s| *s != "." && !s.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

fn common_segment_prefix(names: &BTreeSet<String>) -> usize {
    let split: Vec<Vec<&str>> = names.iter().map(|n| n.split('.').collect()).collect();
    let Some(first) = split.first() else {
        return 0;
    };
    let mut len = first.len();
    for segs in &split {
        len = len.min(first.iter().zip(segs).take_while(|(a, b)| a == b).count());
    }
    let shortest = split.iter().map(Vec::len).min().unwrap_or(0);
    len.min(shortest.saturating_sub(1))
}

pub(crate) fn short_names(names: &BTreeSet<String>, cwd: &Path) -> BTreeMap<String, String> {
    let cwd_prefix = format!("{}.", dotted_dir(cwd));
    let strip_cwd = |n: &str| -> Option<String> {
        n.strip_prefix(cwd_prefix.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    if cwd_prefix.len() > 1 && names.iter().any(|n| strip_cwd(n).is_some()) {
        return names
            .iter()
            .map(|n| (n.clone(), strip_cwd(n).unwrap_or_else(|| n.clone())))
            .collect();
    }
    let k = common_segment_prefix(names);
    names
        .iter()
        .map(|n| {
            let rest: Vec<&str> = n.split('.').skip(k).collect();
            (n.clone(), rest.join("."))
        })
        .collect()
}

fn name_segments(tag: Option<&str>, name: &str) -> Vec<String> {
    tag.into_iter()
        .chain(name.split(['.', ':']).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect()
}

pub(crate) fn display_path(path: &Path, cwd: &Path) -> String {
    path.strip_prefix(cwd).unwrap_or(path).display().to_string()
}

type RawEdge = ((usize, String), (usize, String));

struct LangNames {
    short: BTreeMap<String, String>,
    edges: BTreeSet<(String, String)>,
}

fn names_collide(per_graph: &[LangNames]) -> bool {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (gi, ln) in per_graph.iter().enumerate() {
        for display in ln.short.values() {
            if *seen.entry(display.as_str()).or_insert(gi) != gi {
                return true;
            }
        }
    }
    false
}

#[must_use]
pub fn build_viz_graph(graphs: &[LangGraph<'_>], cwd: &Path) -> VizGraph {
    let lang_depth = usize::from(graphs.len() > 1);
    let per_graph: Vec<LangNames> = graphs
        .iter()
        .map(|lg| {
            let (names, edges) = graph_node_names(lg.graph);
            LangNames {
                short: short_names(&names, cwd),
                edges,
            }
        })
        .collect();
    let tagged = names_collide(&per_graph);
    let mut nodes: Vec<(VizNode, (usize, String))> = Vec::new();
    let mut raw_edges: Vec<RawEdge> = Vec::new();
    for (gi, (lg, ln)) in graphs.iter().zip(&per_graph).enumerate() {
        let tag = (lang_depth == 1).then_some(lg.tag);
        for (raw, display) in &ln.short {
            let name = match tag {
                Some(t) if tagged => format!("{t}:{display}"),
                _ => display.clone(),
            };
            let node = VizNode {
                name,
                segs: name_segments(tag, display),
                path: lg.graph.paths.get(raw).map(|p| display_path(p, cwd)),
                facts: None,
            };
            nodes.push((node, (gi, raw.clone())));
        }
        raw_edges.extend(
            ln.edges
                .iter()
                .map(|(a, b)| ((gi, a.clone()), (gi, b.clone()))),
        );
    }
    finish_graph(nodes, &raw_edges, lang_depth, tagged)
}

fn finish_graph(
    mut nodes: Vec<(VizNode, (usize, String))>,
    raw_edges: &[RawEdge],
    lang_depth: usize,
    tagged: bool,
) -> VizGraph {
    nodes.sort_by(|a, b| (&a.0.segs, &a.0.name).cmp(&(&b.0.segs, &b.0.name)));
    let index: BTreeMap<&(usize, String), usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, (_, key))| (key, i))
        .collect();
    let edges = raw_edges
        .iter()
        .filter_map(|(a, b)| Some((*index.get(a)?, *index.get(b)?)))
        .collect();
    VizGraph {
        nodes: nodes.into_iter().map(|(n, _)| n).collect(),
        edges,
        lang_depth,
        tagged,
        title_prefix: String::new(),
    }
}
