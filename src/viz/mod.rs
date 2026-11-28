use crate::viz_coarsen::{
    AUTO_MAX_GROUPS, Clustering, auto_groups, by_level, by_level_capped, identity,
    target_node_count, to_target,
};
use crate::viz_focus::Boundary;
use crate::viz_model::{LangGraph, VizGraph, build_viz_graph};
use crate::viz_render::{MERMAID_MAX_CHARS, MERMAID_MAX_EDGES, VizFormat, write_clustering};
use crate::viz_summary::{Grouping, SummaryInfo};
use kiss::Language;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VizCoarsen {
    Zoom(f64),
    NumNodes(usize),
    Level(usize),
    LevelCapped { level: usize, max_groups: usize },
    Auto(usize),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct VizSelection {
    pub zoom: Option<f64>,
    pub num_nodes: Option<usize>,
    pub level: Option<usize>,
}

impl VizSelection {
    #[must_use]
    pub fn coarsen(self, format: VizFormat) -> VizCoarsen {
        let summary = format == VizFormat::MarkdownMermaid;
        match (self.level, self.num_nodes, self.zoom) {
            (Some(level), Some(max_groups), _) => VizCoarsen::LevelCapped { level, max_groups },
            (Some(level), None, _) => VizCoarsen::Level(level),
            (None, Some(n), _) if summary => VizCoarsen::Auto(n),
            (None, Some(n), _) => VizCoarsen::NumNodes(n),
            (None, None, Some(z)) => VizCoarsen::Zoom(z),
            (None, None, None) if summary => VizCoarsen::Auto(AUTO_MAX_GROUPS),
            (None, None, None) => VizCoarsen::Zoom(1.0),
        }
    }
}

pub struct VizRequest<'a> {
    pub selection: VizSelection,
    pub focus: Option<&'a str>,
}

fn invalid(msg: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidInput, msg.into())
}

pub(crate) fn viz_format_for_path(path: &Path) -> std::io::Result<VizFormat> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .ok_or_else(|| {
            invalid("Output file must have an extension: .md, .mmd/.mermaid, .dot, or .txt")
        })?;
    match ext.as_str() {
        "dot" => Ok(VizFormat::Dot),
        "mmd" | "mermaid" => Ok(VizFormat::Mermaid),
        "md" | "markdown" => Ok(VizFormat::MarkdownMermaid),
        "txt" => Ok(VizFormat::Text),
        _ => Err(invalid(format!(
            "Unsupported output file extension '.{ext}'. Use .md, .mmd/.mermaid, .dot, or .txt"
        ))),
    }
}

fn validate_coarsen(c: VizCoarsen) -> std::io::Result<VizCoarsen> {
    match c {
        VizCoarsen::Zoom(z) if !(0.0..=1.0).contains(&z) => {
            Err(invalid("zoom must be within [0,1]"))
        }
        VizCoarsen::NumNodes(0)
        | VizCoarsen::Auto(0)
        | VizCoarsen::LevelCapped { max_groups: 0, .. } => {
            Err(invalid("num-nodes must be at least 1"))
        }
        VizCoarsen::Level(0) | VizCoarsen::LevelCapped { level: 0, .. } => {
            Err(invalid("level must be at least 1"))
        }
        other => Ok(other),
    }
}

fn check_output_dir(out_path: &Path) -> std::io::Result<()> {
    match out_path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() && !dir.is_dir() => Err(Error::new(
            ErrorKind::NotFound,
            format!("output directory does not exist: {}", dir.display()),
        )),
        _ => Ok(()),
    }
}

fn load_viz_graph(py_files: &[PathBuf], rs_files: &[PathBuf]) -> std::io::Result<VizGraph> {
    let (py, py_parsed) = if py_files.is_empty() {
        (None, Vec::new())
    } else {
        let (graph, parsed) = crate::analyze::build_py_graph_with_parsed(py_files)?;
        (Some(graph), parsed)
    };
    let (rs, rs_parsed) = if rs_files.is_empty() {
        (None, Vec::new())
    } else {
        let (graph, parsed) = crate::analyze::build_rs_graph_with_parsed(rs_files)?;
        (Some(graph), parsed)
    };
    let mut graphs: Vec<LangGraph<'_>> = Vec::new();
    if let Some(graph) = &py {
        graphs.push(LangGraph { tag: "py", graph });
    }
    if let Some(graph) = &rs {
        graphs.push(LangGraph { tag: "rs", graph });
    }
    let cwd = std::env::current_dir()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let mut viz = build_viz_graph(&graphs, &cwd);
    let facts = crate::viz_facts::collect_file_facts(&py_parsed, &rs_parsed)
        .into_iter()
        .map(|(path, facts)| (crate::viz_model::display_path(&path, &cwd), facts))
        .collect();
    viz.attach_facts(&facts);
    Ok(viz)
}

pub(crate) fn cluster(g: &VizGraph, coarsen: VizCoarsen) -> Clustering {
    match coarsen {
        VizCoarsen::Zoom(z) if z >= 1.0 => identity(g),
        VizCoarsen::Zoom(z) => to_target(g, target_node_count(g.nodes.len(), z)),
        VizCoarsen::NumNodes(n) => to_target(g, n),
        VizCoarsen::Level(level) => by_level(g, level),
        VizCoarsen::LevelCapped { level, max_groups } => by_level_capped(g, level, max_groups),
        VizCoarsen::Auto(max_groups) => auto_groups(g, max_groups),
    }
}

fn summary_info(coarsen: VizCoarsen, boundary: Option<&Boundary>) -> Option<SummaryInfo<'_>> {
    let (grouping, max_groups) = match coarsen {
        VizCoarsen::Level(level) => (Grouping::Level(level), None),
        VizCoarsen::LevelCapped { level, max_groups } => {
            (Grouping::Level(level), Some(max_groups))
        }
        VizCoarsen::Auto(max_groups) => (Grouping::Auto { max_groups }, None),
        VizCoarsen::Zoom(_) | VizCoarsen::NumNodes(_) => return None,
    };
    Some(SummaryInfo {
        grouping,
        max_groups,
        boundary,
    })
}

#[cfg(test)]
pub(crate) fn render(
    g: &VizGraph,
    coarsen: VizCoarsen,
    format: VizFormat,
) -> std::io::Result<(Vec<u8>, usize)> {
    render_with(g, coarsen, format, None)
}

pub(crate) fn render_with(
    g: &VizGraph,
    coarsen: VizCoarsen,
    format: VizFormat,
    boundary: Option<&Boundary>,
) -> std::io::Result<(Vec<u8>, usize)> {
    let c = cluster(g, coarsen);
    let mut buf: Vec<u8> = Vec::new();
    match summary_info(coarsen, boundary).filter(|_| format == VizFormat::MarkdownMermaid) {
        Some(info) => crate::viz_summary::write_summary(&mut buf, g, &c, &info)?,
        None => write_clustering(&mut buf, g, &c, format)?,
    }
    Ok((buf, c.edges.len()))
}

pub(crate) fn mermaid_warning(format: VizFormat, edges: usize, chars: usize) -> Option<String> {
    let mermaid = matches!(format, VizFormat::Mermaid | VizFormat::MarkdownMermaid);
    (mermaid && (edges > MERMAID_MAX_EDGES || chars > MERMAID_MAX_CHARS)).then(|| {
        format!(
            "Warning: the diagram has {edges} edges and {chars} characters. Mermaid's default limits are \
             {MERMAID_MAX_EDGES} edges and {MERMAID_MAX_CHARS} characters, so it may not render. \
             Try --level 1 or --num-nodes 50, or write .txt or .dot output."
        )
    })
}

pub fn run_viz(
    out_path: &Path,
    paths: &[String],
    lang_filter: Option<Language>,
    ignore: &[String],
    request: &VizRequest<'_>,
    language_tables: kiss::LanguageTablesPresent,
) -> std::io::Result<()> {
    let format = viz_format_for_path(out_path)?;
    let coarsen = validate_coarsen(request.selection.coarsen(format))?;
    check_output_dir(out_path)?;
    let (py_files, rs_files) = kiss::discovery::gather_files_by_lang(paths, lang_filter, ignore);
    if let Some(language) = language_tables.missing_language(&py_files, &rs_files) {
        return Err(invalid(kiss::missing_language_table_message(language)));
    }
    if py_files.is_empty() && rs_files.is_empty() {
        return Err(invalid("No source files found."));
    }
    let graph = load_viz_graph(&py_files, &rs_files)?;
    let (buf, edges) = match request.focus {
        Some(spec) => {
            let focused = crate::viz_focus::focus(&graph, spec)?;
            render_with(&focused.graph, coarsen, format, Some(&focused.boundary))?
        }
        None => render_with(&graph, coarsen, format, None)?,
    };
    if let Some(warning) = mermaid_warning(
        format,
        edges,
        std::str::from_utf8(&buf).map_or(buf.len(), |s| s.chars().count()),
    ) {
        eprintln!("{warning}");
    }
    std::fs::write(out_path, buf).map_err(|e| {
        Error::new(
            e.kind(),
            format!("could not write {}: {e}", out_path.display()),
        )
    })
}
