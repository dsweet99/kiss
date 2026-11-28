use super::{Clustering, Group, finish, groups_from_keys, key_title};
use crate::viz_model::VizGraph;
use std::collections::BTreeMap;

pub const AUTO_MIN_GROUPS: usize = 8;
pub const AUTO_MAX_GROUPS: usize = 25;
const COMPARABLE_SIZE_RATIO: usize = 4;

#[derive(Clone)]
struct Part {
    key: Vec<String>,
    members: Vec<usize>,
    rest_of: Option<Vec<String>>,
}

fn split_once(g: &VizGraph, key: &[String], members: &[usize]) -> Vec<Part> {
    let depth = key.len() + 1;
    let mut by_key: BTreeMap<Vec<String>, Vec<usize>> = BTreeMap::new();
    for &m in members {
        let segs = &g.nodes[m].segs;
        by_key
            .entry(segs[..depth.min(segs.len())].to_vec())
            .or_default()
            .push(m);
    }
    by_key
        .into_iter()
        .map(|(key, members)| Part {
            key,
            members,
            rest_of: None,
        })
        .collect()
}

fn children(g: &VizGraph, part: &Part) -> Vec<Part> {
    if part.rest_of.is_some() {
        return Vec::new();
    }
    let mut key = part.key.clone();
    loop {
        let kids = split_once(g, &key, &part.members);
        match kids.as_slice() {
            [only] if only.key.len() > key.len() => key.clone_from(&only.key),
            [_] => return Vec::new(),
            _ => return kids,
        }
    }
}

fn lines_of(g: &VizGraph, part: &Part) -> usize {
    part.members
        .iter()
        .filter_map(|&m| g.nodes[m].facts.as_ref())
        .map(|f| f.lines)
        .sum()
}

fn keep_largest(g: &VizGraph, mut kids: Vec<Part>, slots: usize, parent: &[String]) -> Vec<Part> {
    kids.sort_by_cached_key(|p| {
        (
            std::cmp::Reverse(lines_of(g, p)),
            std::cmp::Reverse(p.members.len()),
            p.key.clone(),
        )
    });
    let rest: Vec<usize> = kids
        .split_off(slots - 1)
        .into_iter()
        .flat_map(|p| p.members)
        .collect();
    kids.push(Part {
        key: parent.to_vec(),
        members: rest,
        rest_of: Some(parent.to_vec()),
    });
    kids
}

enum Split {
    Fits(usize, Vec<Part>),
    Overflows(usize, Vec<Part>),
}

fn choose_split(g: &VizGraph, parts: &[Part], slots: usize) -> Option<Split> {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| {
        parts[b]
            .members
            .len()
            .cmp(&parts[a].members.len())
            .then_with(|| parts[a].key.cmp(&parts[b].key))
    });
    let mut overflow: Option<(usize, Vec<Part>)> = None;
    for i in order {
        let size = parts[i].members.len();
        if let Some((big, _)) = &overflow
            && size * COMPARABLE_SIZE_RATIO < parts[*big].members.len()
        {
            break;
        }
        let kids = children(g, &parts[i]);
        if kids.len() < 2 {
            continue;
        }
        if kids.len() <= slots {
            return Some(Split::Fits(i, kids));
        }
        overflow.get_or_insert((i, kids));
    }
    overflow.map(|(i, kids)| Split::Overflows(i, kids))
}

fn rest_title(g: &VizGraph, parent: &[String]) -> String {
    if parent.len() <= g.lang_depth {
        let base = key_title(g, parent);
        if parent.is_empty() || !g.tagged {
            return "other modules".to_string();
        }
        return format!("{base}: other modules");
    }
    format!("{} (other modules)", key_title(g, parent))
}

fn sort_key(part: &Part) -> Vec<String> {
    let mut key = part.key.clone();
    if part.rest_of.is_some() {
        key.push(char::MAX.to_string());
    }
    key
}

fn to_groups(g: &VizGraph, mut parts: Vec<Part>) -> Vec<Group> {
    parts.sort_by_cached_key(sort_key);
    parts
        .into_iter()
        .map(|part| {
            let title = match &part.rest_of {
                Some(parent) => rest_title(g, parent),
                None => match part.members.as_slice() {
                    [only] => g.nodes[*only].name.clone(),
                    _ => key_title(g, &part.key),
                },
            };
            Group {
                key: part.key,
                title,
                members: part.members,
            }
        })
        .collect()
}

#[must_use]
pub fn auto_groups(g: &VizGraph, max_groups: usize) -> Clustering {
    let max_groups = max_groups.max(1);
    let min_groups = AUTO_MIN_GROUPS.min(max_groups);
    let mut parts = vec![Part {
        key: Vec::new(),
        members: (0..g.nodes.len()).collect(),
        rest_of: None,
    }];
    while parts.len() < min_groups {
        let slots = max_groups + 1 - parts.len();
        match choose_split(g, &parts, slots) {
            Some(Split::Fits(i, kids)) => {
                parts.swap_remove(i);
                parts.extend(kids);
            }
            Some(Split::Overflows(i, kids)) if slots >= 2 => {
                let parent = parts.swap_remove(i);
                parts.extend(keep_largest(g, kids, slots, &parent.key));
                break;
            }
            _ => break,
        }
    }
    finish(g, to_groups(g, parts))
}

#[must_use]
pub fn by_level_capped(g: &VizGraph, level: usize, max_groups: usize) -> Clustering {
    let depth = g.lang_depth + level;
    let keys: Vec<Vec<String>> = g
        .nodes
        .iter()
        .map(|n| n.segs[..depth.min(n.segs.len())].to_vec())
        .collect();
    let groups = groups_from_keys(g, &keys);
    if groups.len() <= max_groups.max(1) {
        return finish(g, groups);
    }
    let parts: Vec<Part> = groups
        .into_iter()
        .map(|gr| Part {
            key: gr.key,
            members: gr.members,
            rest_of: None,
        })
        .collect();
    finish(g, to_groups(g, keep_largest(g, parts, max_groups.max(1), &[])))
}
