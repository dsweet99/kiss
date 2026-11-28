use crate::viz_coarsen::Clustering;
use crate::viz_model::{VizGraph, VizNode};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Component, Path};

const INTERFACE_SHOWN: usize = 3;
const ENTRIES_SHOWN: usize = 3;
const START_ENTRIES: usize = 6;
const START_MODULES: usize = 5;

struct GroupRow {
    files: usize,
    lines: usize,
    statements: usize,
    location: String,
    interface: String,
    entries: String,
    description: String,
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn short_name(title: &str, name: &str) -> String {
    name.strip_prefix(title)
        .and_then(|rest| rest.strip_prefix(['.', ':']))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(name)
        .trim_start_matches(':')
        .to_string()
}

fn common_dir(paths: &[&str]) -> String {
    let dirs: Vec<Vec<Component<'_>>> = paths
        .iter()
        .map(|p| Path::new(p).parent().map_or_else(Vec::new, |d| d.components().collect()))
        .collect();
    let Some(first) = dirs.first() else {
        return String::new();
    };
    let len = dirs
        .iter()
        .map(|d| first.iter().zip(d).take_while(|(a, b)| a == b).count())
        .min()
        .unwrap_or(0);
    let joined: std::path::PathBuf = first[..len].iter().collect();
    let shown = joined.display().to_string();
    if shown.is_empty() { ".".to_string() } else { format!("{shown}/") }
}

fn location(paths: &[&str]) -> String {
    match paths {
        [] => String::new(),
        [only] => (*only).to_string(),
        _ => common_dir(paths),
    }
}

fn interface(g: &VizGraph, c: &Clustering, gi: usize) -> String {
    let mut uses: BTreeMap<usize, usize> = BTreeMap::new();
    for (_, under) in c.edges.iter().filter(|((_, to), _)| *to == gi) {
        for &(_, b) in under {
            *uses.entry(b).or_default() += 1;
        }
    }
    let mut ranked: Vec<(usize, usize)> = uses.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked
        .iter()
        .take(INTERFACE_SHOWN)
        .map(|&(m, n)| format!("`{}` ({n})", short_name(&c.titles[gi], &g.nodes[m].name)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn entries(g: &VizGraph, title: &str, members: &[usize]) -> String {
    let found: Vec<String> = members
        .iter()
        .filter_map(|&m| {
            let node = &g.nodes[m];
            let entry = node.facts.as_ref()?.entry.as_ref()?;
            Some(format!("`{}`: {entry}", short_name(title, &node.name)))
        })
        .collect();
    let more = found.len().saturating_sub(ENTRIES_SHOWN);
    let mut shown = found.into_iter().take(ENTRIES_SHOWN).collect::<Vec<_>>().join(", ");
    if more > 0 {
        shown.push_str(&format!(", +{more} more"));
    }
    shown
}

fn description(g: &VizGraph, members: &[usize], location: &str) -> String {
    let shallowest = members.iter().map(|&m| g.nodes[m].segs.len()).min().unwrap_or(0);
    let head = members
        .iter()
        .map(|&m| &g.nodes[m])
        .filter(|n| n.segs.len() == shallowest)
        .find_map(|n| n.facts.as_ref()?.description.clone());
    let readme = || {
        location
            .strip_suffix('/')
            .and_then(|dir| crate::viz_facts::readme_line(Path::new(dir)))
    };
    head.or_else(readme).unwrap_or_default()
}

fn group_row(g: &VizGraph, c: &Clustering, gi: usize) -> GroupRow {
    let members = &c.members[gi];
    let mut by_path: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for &m in members {
        let node = &g.nodes[m];
        if let Some(path) = node.path.as_deref() {
            let facts = node.facts.clone().unwrap_or_default();
            by_path.insert(path, (facts.lines, facts.statements));
        }
    }
    let paths: Vec<&str> = by_path.keys().copied().collect();
    let location = location(&paths);
    GroupRow {
        files: by_path.len(),
        lines: by_path.values().map(|v| v.0).sum(),
        statements: by_path.values().map(|v| v.1).sum(),
        interface: interface(g, c, gi),
        entries: entries(g, &c.titles[gi], members),
        description: description(g, members, &location),
        location,
    }
}

pub fn write_groups(out: &mut dyn Write, g: &VizGraph, c: &Clustering) -> std::io::Result<()> {
    writeln!(out, "## Groups")?;
    writeln!(out)?;
    writeln!(
        out,
        "Interface lists the group's modules that other groups use most, with the number of module \
         dependencies on each. Description is the first line of the group's top module doc comment, \
         docstring, or README."
    )?;
    writeln!(out)?;
    writeln!(
        out,
        "| Group | Modules | Files | Lines | Statements | Location | Interface | Entry points | Description |"
    )?;
    writeln!(out, "|---|---|---|---|---|---|---|---|---|")?;
    for gi in 0..c.titles.len() {
        let r = group_row(g, c, gi);
        writeln!(
            out,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} |",
            c.titles[gi],
            c.members[gi].len(),
            r.files,
            r.lines,
            r.statements,
            if r.location.is_empty() { String::new() } else { format!("`{}`", r.location) },
            r.interface,
            r.entries,
            cell(&r.description)
        )?;
    }
    writeln!(out)
}

fn start_line(node: &VizNode, note: &str) -> String {
    let path = node.path.as_deref().map(|p| format!(" (`{p}`)")).unwrap_or_default();
    let desc = node
        .facts
        .as_ref()
        .and_then(|f| f.description.as_deref())
        .map(|d| format!(" {d}"))
        .unwrap_or_default();
    format!("- `{}`{path}: {note}.{desc}", node.name)
}

pub fn write_start_reading(out: &mut dyn Write, g: &VizGraph) -> std::io::Result<()> {
    writeln!(out, "## Where to start reading")?;
    writeln!(out)?;
    let mut listed: BTreeSet<usize> = BTreeSet::new();
    let entry_nodes = g
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| Some((i, n.facts.as_ref()?.entry.clone()?)));
    for (i, entry) in entry_nodes.take(START_ENTRIES) {
        listed.insert(i);
        writeln!(out, "{}", start_line(&g.nodes[i], &format!("entry point, {entry}")))?;
    }
    let mut in_degree = vec![0usize; g.nodes.len()];
    for &(_, b) in &g.edges {
        in_degree[b] += 1;
    }
    let mut ranked: Vec<usize> = (0..g.nodes.len())
        .filter(|i| !listed.contains(i) && in_degree[*i] > 0)
        .collect();
    ranked.sort_by(|&a, &b| in_degree[b].cmp(&in_degree[a]).then_with(|| a.cmp(&b)));
    for &i in ranked.iter().take(START_MODULES) {
        let plural = if in_degree[i] == 1 { "" } else { "s" };
        let note = format!("used by {} module{plural}", in_degree[i]);
        writeln!(out, "{}", start_line(&g.nodes[i], &note))?;
    }
    writeln!(out)
}
