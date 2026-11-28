use super::{Clustering, Group, finish, groups_from_keys, key_title};
use crate::viz_model::VizGraph;
use std::collections::{BTreeMap, BTreeSet};

fn collapse_order(g: &VizGraph) -> Vec<Vec<String>> {
    let mut sizes: BTreeMap<&[String], usize> = BTreeMap::new();
    for n in &g.nodes {
        for len in 0..n.segs.len() {
            *sizes.entry(&n.segs[..len]).or_default() += 1;
        }
    }
    let mut order: Vec<(usize, usize, &[String])> = sizes
        .into_iter()
        .map(|(prefix, size)| (size, usize::MAX - prefix.len(), prefix))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, _, p)| p.to_vec()).collect()
}

fn nodes_under(g: &VizGraph, prefix: &[String]) -> std::ops::Range<usize> {
    let start = g.nodes.partition_point(|n| n.segs.as_slice() < prefix);
    let len = g.nodes[start..]
        .iter()
        .take_while(|n| n.segs.starts_with(prefix))
        .count();
    start..start + len
}

fn child_label(key: &[String], depth: usize, g: &VizGraph, members: &[usize]) -> String {
    key.get(depth).cloned().unwrap_or_else(|| {
        members
            .first()
            .map_or_else(String::new, |&m| g.nodes[m].name.clone())
    })
}

struct Sibling {
    group: Group,
    parts: Vec<(usize, String)>,
}

fn adjacency(g: &VizGraph) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); g.nodes.len()];
    for &(a, b) in &g.edges {
        adj[a].push(b);
        adj[b].push(a);
    }
    adj
}

fn best_partner(sibs: &[Sibling], s: usize, owner: &[usize], adj: &[Vec<usize>]) -> usize {
    let mut weight = vec![0usize; sibs.len()];
    for &m in &sibs[s].group.members {
        for &n in &adj[m] {
            if owner[n] != usize::MAX && owner[n] != s {
                weight[owner[n]] += 1;
            }
        }
    }
    (0..sibs.len())
        .filter(|&i| i != s && !sibs[i].group.members.is_empty())
        .max_by(|&x, &y| {
            let kx = (weight[x], usize::MAX - sibs[x].group.members.len());
            let ky = (weight[y], usize::MAX - sibs[y].group.members.len());
            kx.cmp(&ky)
                .then_with(|| sibs[y].group.key.cmp(&sibs[x].group.key))
        })
        .unwrap_or(s)
}

fn smallest_sibling(sibs: &[Sibling]) -> usize {
    (0..sibs.len())
        .filter(|&i| !sibs[i].group.members.is_empty())
        .min_by(|&x, &y| {
            let (a, b) = (&sibs[x].group, &sibs[y].group);
            (a.members.len(), &a.key).cmp(&(b.members.len(), &b.key))
        })
        .unwrap_or(0)
}

fn merged_title(g: &VizGraph, prefix: &[String], sib: &Sibling) -> String {
    if sib.parts.len() == 1 {
        return sib.group.title.clone();
    }
    let mut parts = sib.parts.clone();
    parts.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let shown: Vec<String> = parts.iter().take(2).map(|p| p.1.clone()).collect();
    let more = parts.len().saturating_sub(2);
    let list = if more > 0 {
        format!("{}, +{more} more", shown.join(", "))
    } else {
        shown.join(", ")
    };
    let base = if prefix.len() > g.lang_depth {
        format!("{}.", key_title(g, prefix))
    } else if prefix.is_empty() || !g.tagged {
        String::new()
    } else {
        format!("{}:", prefix[0])
    };
    format!("{base}{{{list}}}")
}

fn merge_siblings(
    g: &VizGraph,
    groups: Vec<Group>,
    prefix: &[String],
    merges: usize,
) -> Vec<Group> {
    let (under, mut rest): (Vec<Group>, Vec<Group>) = groups
        .into_iter()
        .partition(|gr| gr.key.starts_with(prefix));
    let mut owner = vec![usize::MAX; g.nodes.len()];
    let mut sibs: Vec<Sibling> = Vec::with_capacity(under.len());
    for (i, group) in under.into_iter().enumerate() {
        for &m in &group.members {
            owner[m] = i;
        }
        let label = child_label(&group.key, prefix.len(), g, &group.members);
        sibs.push(Sibling {
            parts: vec![(group.members.len(), label)],
            group,
        });
    }
    let adj = adjacency(g);
    for _ in 0..merges {
        let s = smallest_sibling(&sibs);
        let p = best_partner(&sibs, s, &owner, &adj);
        if p == s {
            break;
        }
        let moved = std::mem::take(&mut sibs[s].group.members);
        let parts = std::mem::take(&mut sibs[s].parts);
        for &m in &moved {
            owner[m] = p;
        }
        sibs[p].group.members.extend(moved);
        sibs[p].group.members.sort_unstable();
        sibs[p].parts.extend(parts);
    }
    for sib in &sibs {
        if !sib.group.members.is_empty() {
            let title = merged_title(g, prefix, sib);
            rest.push(Group {
                title,
                ..sib.group.clone()
            });
        }
    }
    rest.sort_by(|a, b| (&a.key, &a.members).cmp(&(&b.key, &b.members)));
    rest
}

#[must_use]
pub fn to_target(g: &VizGraph, target: usize) -> Clustering {
    let target = target.max(1);
    let mut keys: Vec<Vec<String>> = g.nodes.iter().map(|n| n.segs.clone()).collect();
    let mut count = keys.iter().collect::<BTreeSet<_>>().len();
    for prefix in collapse_order(g) {
        if count <= target {
            break;
        }
        let range = nodes_under(g, &prefix);
        let distinct = keys[range.clone()].iter().collect::<BTreeSet<_>>().len();
        if distinct < 2 {
            continue;
        }
        if count - (distinct - 1) < target {
            let groups = groups_from_keys(g, &keys);
            return finish(g, merge_siblings(g, groups, &prefix, count - target));
        }
        for key in &mut keys[range] {
            key.clone_from(&prefix);
        }
        count -= distinct - 1;
    }
    finish(g, groups_from_keys(g, &keys))
}
