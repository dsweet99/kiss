use crate::viz_coarsen::key_title;
use crate::viz_model::{VizGraph, VizNode};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};

#[cfg(test)]
mod tests;

const SHOWN_VIA: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryRow {
    pub group: String,
    pub count: usize,
    pub via: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Boundary {
    pub label: String,
    pub used_by: Vec<BoundaryRow>,
    pub uses: Vec<BoundaryRow>,
}

pub struct Focused {
    pub graph: VizGraph,
    pub boundary: Boundary,
}

fn matched_depth(g: &VizGraph, node: &VizNode, want: &[String]) -> Option<usize> {
    if node.segs.starts_with(want) {
        return Some(want.len());
    }
    let offset = g.lang_depth.min(node.segs.len());
    node.segs[offset..]
        .starts_with(want)
        .then_some(offset + want.len())
}

fn inside_nodes(g: &VizGraph, want: &[String]) -> BTreeMap<usize, usize> {
    g.nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| matched_depth(g, n, want).map(|d| (i, d)))
        .collect()
}

fn outside_title(g: &VizGraph, node: usize, depth: usize) -> String {
    let segs = &g.nodes[node].segs;
    if segs.len() <= depth {
        return g.nodes[node].name.clone();
    }
    key_title(g, &segs[..depth])
}

fn top_via(via: BTreeMap<String, usize>) -> Vec<(String, usize)> {
    let mut via: Vec<(String, usize)> = via.into_iter().collect();
    via.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    via.truncate(SHOWN_VIA);
    via
}

fn rows(entries: BTreeMap<String, BTreeMap<String, usize>>) -> Vec<BoundaryRow> {
    let mut out: Vec<BoundaryRow> = entries
        .into_iter()
        .map(|(group, via)| BoundaryRow {
            group,
            count: via.values().sum(),
            via: top_via(via),
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.group.cmp(&b.group)));
    out
}

fn boundary(g: &VizGraph, inside: &BTreeMap<usize, usize>, depth: usize, label: String) -> Boundary {
    let mut used_by: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut uses: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for &(a, b) in &g.edges {
        match (inside.contains_key(&a), inside.contains_key(&b)) {
            (false, true) => {
                *used_by
                    .entry(outside_title(g, a, depth))
                    .or_default()
                    .entry(g.nodes[b].name.clone())
                    .or_default() += 1;
            }
            (true, false) => {
                *uses
                    .entry(outside_title(g, b, depth))
                    .or_default()
                    .entry(g.nodes[b].name.clone())
                    .or_default() += 1;
            }
            _ => {}
        }
    }
    Boundary {
        label,
        used_by: rows(used_by),
        uses: rows(uses),
    }
}

fn inner_node(node: &VizNode, strip: usize) -> VizNode {
    let segs = match node.segs.get(strip..) {
        Some(rest) if !rest.is_empty() => rest.to_vec(),
        _ => node.segs.last().cloned().into_iter().collect(),
    };
    VizNode {
        segs,
        ..node.clone()
    }
}

pub fn focus(g: &VizGraph, spec: &str) -> std::io::Result<Focused> {
    let want: Vec<String> = spec
        .split(['.', ':'])
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let inside = inside_nodes(g, &want);
    if want.is_empty() || inside.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!("--focus {spec}: no module path starts with '{spec}'"),
        ));
    }
    let depth = inside.values().copied().min().unwrap_or(want.len());
    let label = want.join(".");
    let mut nodes: Vec<(VizNode, usize)> = inside
        .iter()
        .map(|(&i, &strip)| (inner_node(&g.nodes[i], strip), i))
        .collect();
    nodes.sort_by(|a, b| (&a.0.segs, &a.0.name).cmp(&(&b.0.segs, &b.0.name)));
    let renumber: BTreeMap<usize, usize> = nodes.iter().enumerate().map(|(n, (_, o))| (*o, n)).collect();
    let edges = g
        .edges
        .iter()
        .filter(|(a, b)| renumber.contains_key(a) && renumber.contains_key(b))
        .map(|(a, b)| (renumber[a], renumber[b]))
        .collect();
    let graph = VizGraph {
        nodes: nodes.into_iter().map(|(n, _)| n).collect(),
        edges,
        lang_depth: 0,
        tagged: false,
        title_prefix: format!("{label}."),
    };
    Ok(Focused {
        boundary: boundary(g, &inside, depth, label),
        graph,
    })
}
