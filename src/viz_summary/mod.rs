use crate::viz_coarsen::{Clustering, identity};
use crate::viz_focus::Boundary;
use crate::viz_model::VizGraph;
use crate::viz_render::write_mermaid_body;
use std::io::Write;

mod analysis;
mod boundary;
mod groups;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    Level(usize),
    Auto { max_groups: usize },
}

pub struct SummaryInfo<'a> {
    pub grouping: Grouping,
    pub max_groups: Option<usize>,
    pub boundary: Option<&'a Boundary>,
}

impl SummaryInfo<'_> {
    #[cfg(test)]
    #[must_use]
    pub fn level(level: usize) -> Self {
        SummaryInfo {
            grouping: Grouping::Level(level),
            max_groups: None,
            boundary: None,
        }
    }

    fn title(&self) -> String {
        let scope = self
            .boundary
            .map(|b| format!(" of `{}`", b.label))
            .unwrap_or_default();
        match self.grouping {
            Grouping::Level(level) => format!("# Architecture summary{scope} (level {level})"),
            Grouping::Auto { .. } => format!("# Architecture summary{scope}"),
        }
    }

    fn grouping_sentence(&self) -> String {
        let cap = |n: usize| {
            format!(
                " If that gives more than {n} groups, the largest are kept and the rest are listed together as \"other modules\"."
            )
        };
        match self.grouping {
            Grouping::Level(level) => format!(
                "Modules are grouped by the first {level} segment(s) of their module path.{}",
                self.max_groups.map(cap).unwrap_or_default()
            ),
            Grouping::Auto { max_groups } => format!(
                "Modules are grouped by crate or package, then by directory: the largest group is split \
                 until there are at least {} groups.{}",
                crate::viz_coarsen::AUTO_MIN_GROUPS.min(max_groups),
                cap(max_groups)
            ),
        }
    }
}

#[cfg(test)]
mod tests;

const TOP_N: usize = 10;
const SHOWN_UNDERLYING: usize = 5;

fn names(c: &Clustering, members: &[usize]) -> String {
    members
        .iter()
        .map(|&i| format!("`{}`", c.titles[i]))
        .collect::<Vec<_>>()
        .join(", ")
}

fn write_overview(
    out: &mut dyn Write,
    g: &VizGraph,
    c: &Clustering,
    info: &SummaryInfo<'_>,
    f: &analysis::Facts,
) -> std::io::Result<()> {
    let module_edges: usize = c.edges.values().map(Vec::len).sum();
    let in_cycles: usize = f.cycles.iter().map(Vec::len).sum();
    writeln!(out, "{}", info.title())?;
    writeln!(out)?;
    writeln!(
        out,
        "{} `A → B (n)` means that n module dependencies run from group A to group B.",
        info.grouping_sentence()
    )?;
    writeln!(out)?;
    writeln!(
        out,
        "- {} modules with {} dependencies form {} groups with {} dependencies ({module_edges} module dependencies cross groups).",
        g.nodes.len(),
        g.edges.len(),
        c.titles.len(),
        c.edges.len()
    )?;
    writeln!(
        out,
        "- {} dependency cycle(s) between groups, involving {in_cycles} groups.",
        f.cycles.len()
    )?;
    writeln!(out, "- {} layer(s).", f.layers.len())?;
    writeln!(out)
}

fn write_cycles(out: &mut dyn Write, c: &Clustering, f: &analysis::Facts) -> std::io::Result<()> {
    writeln!(out, "## Dependency cycles between groups")?;
    writeln!(out)?;
    if f.cycles.is_empty() {
        writeln!(out, "None.")?;
    }
    for (i, cycle) in f.cycles.iter().enumerate() {
        writeln!(
            out,
            "{}. {} ({} groups)",
            i + 1,
            names(c, cycle),
            cycle.len()
        )?;
    }
    writeln!(out)?;
    if f.breaks.is_empty() {
        return Ok(());
    }
    writeln!(out, "## Candidate layering violations")?;
    writeln!(out)?;
    writeln!(
        out,
        "Removing these {} group dependencies, chosen lightest first, would remove every cycle above. \
         Each is followed by the module dependencies behind it.",
        f.breaks.len()
    )?;
    writeln!(out)?;
    Ok(())
}

fn write_breaks(
    out: &mut dyn Write,
    g: &VizGraph,
    c: &Clustering,
    f: &analysis::Facts,
) -> std::io::Result<()> {
    for e in &f.breaks {
        let under = &c.edges[e];
        let shown: Vec<String> = under
            .iter()
            .take(SHOWN_UNDERLYING)
            .map(|&(a, b)| format!("`{} → {}`", g.nodes[a].name, g.nodes[b].name))
            .collect();
        let more = under.len().saturating_sub(SHOWN_UNDERLYING);
        let tail = if more > 0 {
            format!(", +{more} more")
        } else {
            String::new()
        };
        writeln!(
            out,
            "- `{} → {}` ({}): {}{tail}",
            c.titles[e.0],
            c.titles[e.1],
            under.len(),
            shown.join(", ")
        )?;
    }
    if !f.breaks.is_empty() {
        writeln!(out)?;
    }
    Ok(())
}

fn write_layers(out: &mut dyn Write, c: &Clustering, f: &analysis::Facts) -> std::io::Result<()> {
    writeln!(out, "## Layers")?;
    writeln!(out)?;
    writeln!(
        out,
        "Layer 0 depends on no other group. Each group depends only on groups in lower layers, \
         except that groups in one cycle share a layer."
    )?;
    writeln!(out)?;
    writeln!(out, "| Layer | Groups |")?;
    writeln!(out, "|---|---|")?;
    for (i, layer) in f.layers.iter().enumerate().rev() {
        writeln!(out, "| {i} | {} |", names(c, layer))?;
    }
    writeln!(out)
}

fn write_ranking(
    out: &mut dyn Write,
    c: &Clustering,
    incoming: bool,
    heading: &str,
) -> std::io::Result<()> {
    let rows = analysis::ranking(c, incoming, TOP_N);
    let grouped = c.members.iter().any(|m| m.len() > 1);
    let direction = if incoming { "Incoming" } else { "Outgoing" };
    let peer_col = if incoming { "From groups" } else { "To groups" };
    writeln!(out, "## {heading}")?;
    writeln!(out)?;
    if grouped {
        writeln!(
            out,
            "| Name | {direction} module dependencies | {peer_col} |"
        )?;
        writeln!(out, "|---|---|---|")?;
    } else {
        writeln!(out, "| Name | {direction} dependencies |")?;
        writeln!(out, "|---|---|")?;
    }
    for (i, weight, peers) in rows {
        if grouped {
            writeln!(out, "| `{}` | {weight} | {peers} |", c.titles[i])?;
        } else {
            writeln!(out, "| `{}` | {weight} |", c.titles[i])?;
        }
    }
    writeln!(out)
}

pub fn write_summary(
    out: &mut dyn Write,
    g: &VizGraph,
    c: &Clustering,
    info: &SummaryInfo<'_>,
) -> std::io::Result<()> {
    let f = analysis::facts(c);
    write_overview(out, g, c, info, &f)?;
    if let Some(b) = info.boundary {
        boundary::write_boundary(out, b)?;
    }
    groups::write_groups(out, g, c)?;
    groups::write_start_reading(out, g)?;
    write_cycles(out, c, &f)?;
    write_breaks(out, g, c, &f)?;
    write_layers(out, c, &f)?;
    write_ranking(out, c, true, "Most depended-on groups")?;
    write_ranking(out, c, false, "Groups with the most dependencies")?;
    write_ranking(out, &identity(g), true, "Most depended-on modules")?;
    writeln!(out, "## Diagram")?;
    writeln!(out)?;
    writeln!(out, "```mermaid")?;
    write_mermaid_body(out, g, c)?;
    writeln!(out, "```")
}
