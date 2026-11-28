use crate::viz_coarsen::{Clustering, cycle_edges};
use crate::viz_model::VizGraph;
use std::io::Write;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VizFormat {
    Dot,
    Mermaid,
    MarkdownMermaid,
    Text,
}

pub const MERMAID_MAX_EDGES: usize = 500;
pub const MERMAID_MAX_CHARS: usize = 50_000;

pub(crate) fn dot_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub(crate) fn mermaid_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn label_lines(g: &VizGraph, c: &Clustering, i: usize) -> Vec<String> {
    let members = &c.members[i];
    let mut lines = vec![c.titles[i].clone()];
    match members.as_slice() {
        [only] => lines.extend(g.nodes[*only].path.clone()),
        _ => lines.push(format!("{} modules", members.len())),
    }
    lines
}

fn write_dot(out: &mut dyn Write, g: &VizGraph, c: &Clustering) -> std::io::Result<()> {
    writeln!(out, "digraph kiss {{")?;
    writeln!(out, "  rankdir=LR;")?;
    writeln!(out, "  node [shape=box];")?;
    writeln!(
        out,
        "  // Red edges are inside a dependency cycle. Edge labels count module dependencies."
    )?;
    for i in 0..c.titles.len() {
        let label: Vec<String> = label_lines(g, c, i).iter().map(|l| dot_escape(l)).collect();
        writeln!(out, "  n{i} [label=\"{}\"];", label.join("\\n"))?;
    }
    let cyclic = cycle_edges(c.titles.len(), c.edges.keys());
    for (&(a, b), under) in &c.edges {
        let mut attrs: Vec<String> = Vec::new();
        if under.len() > 1 {
            attrs.push(format!("label=\"{}\"", under.len()));
        }
        if cyclic.contains(&(a, b)) {
            attrs.push("color=red".to_string());
        }
        if attrs.is_empty() {
            writeln!(out, "  n{a} -> n{b};")?;
        } else {
            writeln!(out, "  n{a} -> n{b} [{}];", attrs.join(", "))?;
        }
    }
    writeln!(out, "}}")
}

pub(crate) fn write_mermaid_body(
    out: &mut dyn Write,
    g: &VizGraph,
    c: &Clustering,
) -> std::io::Result<()> {
    writeln!(out, "graph LR")?;
    writeln!(
        out,
        "  %% Thick arrows are inside a dependency cycle. Edge labels count module dependencies."
    )?;
    for i in 0..c.titles.len() {
        let label: Vec<String> = label_lines(g, c, i)
            .iter()
            .map(|l| mermaid_escape(l))
            .collect();
        writeln!(out, "  n{i}[\"{}\"]", label.join("<br/>"))?;
    }
    let cyclic = cycle_edges(c.titles.len(), c.edges.keys());
    for (&(a, b), under) in &c.edges {
        let arrow = if cyclic.contains(&(a, b)) {
            "==>"
        } else {
            "-->"
        };
        let weight = if under.len() > 1 {
            format!("|{}|", under.len())
        } else {
            String::new()
        };
        writeln!(out, "  n{a} {arrow}{weight} n{b}")?;
    }
    Ok(())
}

fn text_key(c: &Clustering, i: usize) -> String {
    match c.members[i].len() {
        1 => c.titles[i].clone(),
        n => format!("{} ({n} modules)", c.titles[i]),
    }
}

fn write_text(out: &mut dyn Write, c: &Clustering) -> std::io::Result<()> {
    let module_edges: usize = c.edges.values().map(Vec::len).sum();
    writeln!(
        out,
        "# kiss viz: {} nodes, {} edges ({module_edges} module dependencies). Line format: `node: dependency dependency(count)`.",
        c.titles.len(),
        c.edges.len()
    )?;
    let mut deps: Vec<Vec<String>> = vec![Vec::new(); c.titles.len()];
    for (&(a, b), under) in &c.edges {
        deps[a].push(match under.len() {
            1 => c.titles[b].clone(),
            n => format!("{}({n})", c.titles[b]),
        });
    }
    for (i, d) in deps.iter().enumerate() {
        if d.is_empty() {
            writeln!(out, "{}:", text_key(c, i))?;
        } else {
            writeln!(out, "{}: {}", text_key(c, i), d.join(" "))?;
        }
    }
    Ok(())
}

pub fn write_clustering(
    out: &mut dyn Write,
    g: &VizGraph,
    c: &Clustering,
    format: VizFormat,
) -> std::io::Result<()> {
    match format {
        VizFormat::Dot => write_dot(out, g, c),
        VizFormat::Mermaid => write_mermaid_body(out, g, c),
        VizFormat::MarkdownMermaid => {
            writeln!(out, "```mermaid")?;
            write_mermaid_body(out, g, c)?;
            writeln!(out, "```")
        }
        VizFormat::Text => write_text(out, c),
    }
}
