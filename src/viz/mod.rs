use crate::viz_coarsen::{Clustering, by_level, identity, target_node_count, to_target};
use crate::viz_model::{LangGraph, VizGraph, build_viz_graph};
use crate::viz_render::{MERMAID_MAX_CHARS, MERMAID_MAX_EDGES, VizFormat, write_clustering};
use kiss::Language;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy)]
pub enum VizCoarsen {
    Zoom(f64),
    NumNodes(usize),
    Level(usize),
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
        VizCoarsen::NumNodes(0) => Err(invalid("num-nodes must be at least 1")),
        VizCoarsen::Level(0) => Err(invalid("level must be at least 1")),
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
    let py = if py_files.is_empty() {
        None
    } else {
        Some(crate::analyze::build_py_graph_from_files(py_files)?)
    };
    let rs = if rs_files.is_empty() {
        None
    } else {
        Some(crate::analyze::build_rs_graph_from_files(rs_files)?)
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
    Ok(build_viz_graph(&graphs, &cwd))
}

pub(crate) fn cluster(g: &VizGraph, coarsen: VizCoarsen) -> Clustering {
    match coarsen {
        VizCoarsen::Zoom(z) if z >= 1.0 => identity(g),
        VizCoarsen::Zoom(z) => to_target(g, target_node_count(g.nodes.len(), z)),
        VizCoarsen::NumNodes(n) => to_target(g, n),
        VizCoarsen::Level(level) => by_level(g, level),
    }
}

pub(crate) fn render(
    g: &VizGraph,
    coarsen: VizCoarsen,
    format: VizFormat,
) -> std::io::Result<(Vec<u8>, usize)> {
    let c = cluster(g, coarsen);
    let mut buf: Vec<u8> = Vec::new();
    match (coarsen, format) {
        (VizCoarsen::Level(level), VizFormat::MarkdownMermaid) => {
            crate::viz_summary::write_summary(&mut buf, g, &c, level)?;
        }
        _ => write_clustering(&mut buf, g, &c, format)?,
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
    coarsen: VizCoarsen,
    language_tables: kiss::LanguageTablesPresent,
) -> std::io::Result<()> {
    let coarsen = validate_coarsen(coarsen)?;
    let format = viz_format_for_path(out_path)?;
    check_output_dir(out_path)?;
    let (py_files, rs_files) = kiss::discovery::gather_files_by_lang(paths, lang_filter, ignore);
    if let Some(language) = language_tables.missing_language(&py_files, &rs_files) {
        return Err(invalid(kiss::missing_language_table_message(language)));
    }
    if py_files.is_empty() && rs_files.is_empty() {
        return Err(invalid("No source files found."));
    }
    let graph = load_viz_graph(&py_files, &rs_files)?;
    let (buf, edges) = render(&graph, coarsen, format)?;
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
