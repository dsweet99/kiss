use super::*;

fn write_files(root: &Path, files: &[(&str, &str)]) -> Vec<PathBuf> {
    files
        .iter()
        .map(|(rel, body)| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
            path
        })
        .collect()
}

fn toy_cycle_crate() -> (tempfile::TempDir, Vec<PathBuf>) {
    let tmp = tempfile::TempDir::new().unwrap();
    let files = write_files(
        tmp.path(),
        &[
            ("src/lib.rs", "pub mod a;\npub mod b;\n"),
            (
                "src/a.rs",
                "pub fn fa() -> u32 { crate::b::fb() + 1 }\npub fn ga() -> u32 { 2 }\n",
            ),
            ("src/b.rs", "pub fn fb() -> u32 { super::a::ga() }\n"),
        ],
    );
    (tmp, files)
}

fn render_str(g: &VizGraph, coarsen: VizCoarsen, format: VizFormat) -> String {
    String::from_utf8(render(g, coarsen, format).unwrap().0).unwrap()
}

fn run(out: &Path, paths: &[String], selection: VizSelection) -> std::io::Result<()> {
    run_viz(
        out,
        paths,
        None,
        &[],
        &VizRequest {
            selection,
            focus: None,
        },
        kiss::LanguageTablesPresent::both(),
    )
}

fn zoom(z: f64) -> VizSelection {
    VizSelection {
        zoom: Some(z),
        ..VizSelection::default()
    }
}

#[test]
fn format_follows_the_output_extension() {
    let cases = [
        ("a.dot", VizFormat::Dot),
        ("a.mmd", VizFormat::Mermaid),
        ("a.mermaid", VizFormat::Mermaid),
        ("a.md", VizFormat::MarkdownMermaid),
        ("a.txt", VizFormat::Text),
    ];
    for (name, format) in cases {
        assert_eq!(
            viz_format_for_path(Path::new(name)).unwrap(),
            format,
            "{name}"
        );
    }
    let err = viz_format_for_path(Path::new("a.png")).unwrap_err();
    assert!(
        err.to_string()
            .contains("Unsupported output file extension")
    );
    let err = viz_format_for_path(Path::new("a")).unwrap_err();
    assert!(err.to_string().contains("must have an extension"));
}

#[test]
fn coarsen_options_are_validated() {
    assert!(validate_coarsen(VizCoarsen::Zoom(0.5)).is_ok());
    assert!(validate_coarsen(VizCoarsen::NumNodes(3)).is_ok());
    assert!(validate_coarsen(VizCoarsen::Level(2)).is_ok());
    assert!(validate_coarsen(VizCoarsen::Zoom(1.5)).is_err());
    assert!(validate_coarsen(VizCoarsen::Zoom(-0.1)).is_err());
    assert!(validate_coarsen(VizCoarsen::NumNodes(0)).is_err());
    assert!(
        validate_coarsen(VizCoarsen::Level(0))
            .unwrap_err()
            .to_string()
            .contains("level")
    );
}

#[test]
fn missing_output_directory_is_reported_before_analysis() {
    let (_tmp, files) = toy_cycle_crate();
    let paths = vec![files[0].display().to_string()];
    let err = run(
        Path::new("/nonexistent-kiss-dir/x.md"),
        &paths,
        zoom(1.0),
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert!(err.to_string().contains("/nonexistent-kiss-dir"), "{err}");
}

#[test]
fn no_source_files_is_an_error() {
    let err = run(Path::new("x.dot"), &[], zoom(1.0)).unwrap_err();
    assert!(err.to_string().contains("No source files"));
}

#[test]
fn mermaid_warning_only_past_mermaid_limits() {
    assert!(mermaid_warning(VizFormat::Mermaid, 10, 100).is_none());
    assert!(mermaid_warning(VizFormat::Dot, 10_000, 1_000_000).is_none());
    assert!(mermaid_warning(VizFormat::Text, 10_000, 1_000_000).is_none());
    let w = mermaid_warning(VizFormat::MarkdownMermaid, 501, 100).unwrap();
    assert!(w.contains("501 edges") && w.contains("--level"), "{w}");
    assert!(mermaid_warning(VizFormat::Mermaid, 1, 50_001).is_some());
}

#[test]
fn viz_draws_the_edges_kiss_check_uses_for_cycles() {
    let (tmp, files) = toy_cycle_crate();
    let graph = load_viz_graph(&[], &files).unwrap();
    let names: Vec<&str> = graph.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "lib"]);
    assert_eq!(
        graph.edges,
        std::collections::BTreeSet::from([(0, 1), (1, 0)])
    );
    let text = render_str(&graph, VizCoarsen::Zoom(1.0), VizFormat::Text);
    assert!(text.contains("\na: b\nb: a\nlib:\n"), "{text}");
    let mermaid = render_str(&graph, VizCoarsen::Zoom(1.0), VizFormat::Mermaid);
    assert_eq!(mermaid.matches(" ==> ").count(), 2, "{mermaid}");
    drop(tmp);
}

#[test]
fn coarsened_output_is_deterministic_and_uses_the_full_node_set() {
    let tmp = tempfile::TempDir::new().unwrap();
    let mut files = Vec::new();
    for pkg in ["alpha", "beta", "gamma"] {
        for m in ["m1", "m2", "m3"] {
            let body = format!("from {pkg} import m1\nfrom delta import d\n");
            files.extend(write_files(
                tmp.path(),
                &[(&format!("{pkg}/{m}.py"), body.as_str())],
            ));
        }
    }
    files.extend(write_files(tmp.path(), &[("delta/d.py", "x = 1\n")]));
    let graph = load_viz_graph(&files, &[]).unwrap();
    let full = cluster(&graph, VizCoarsen::Zoom(1.0));
    let root = cluster(&graph, VizCoarsen::Zoom(0.0));
    assert_eq!(root.members[0].len(), full.titles.len());
    let first = render_str(&graph, VizCoarsen::Zoom(0.5), VizFormat::Dot);
    for _ in 0..3 {
        assert_eq!(
            render_str(&graph, VizCoarsen::Zoom(0.5), VizFormat::Dot),
            first
        );
    }
    for n in 1..=full.titles.len() {
        assert_eq!(cluster(&graph, VizCoarsen::NumNodes(n)).titles.len(), n);
    }
}

#[test]
fn level_markdown_is_a_summary_and_other_formats_are_graphs() {
    let (_tmp, files) = toy_cycle_crate();
    let graph = load_viz_graph(&[], &files).unwrap();
    let md = render_str(&graph, VizCoarsen::Level(1), VizFormat::MarkdownMermaid);
    assert!(md.starts_with("# Architecture summary (level 1)"), "{md}");
    assert!(md.contains("```mermaid"));
    let dot = render_str(&graph, VizCoarsen::Level(1), VizFormat::Dot);
    assert!(dot.starts_with("digraph kiss {"), "{dot}");
}

#[test]
fn run_viz_writes_the_requested_file() {
    let (tmp, files) = toy_cycle_crate();
    let out = tmp.path().join("graph.txt");
    let paths = vec![
        files[1].display().to_string(),
        files[2].display().to_string(),
    ];
    run(&out, &paths, zoom(1.0)).unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.starts_with("# kiss viz: 2 nodes, 2 edges"), "{text}");
}

#[test]
fn selection_defaults_depend_on_the_output_format() {
    let md = VizFormat::MarkdownMermaid;
    let none = VizSelection::default();
    assert_eq!(none.coarsen(md), VizCoarsen::Auto(AUTO_MAX_GROUPS));
    assert_eq!(none.coarsen(VizFormat::Dot), VizCoarsen::Zoom(1.0));
    let n = VizSelection {
        num_nodes: Some(9),
        ..VizSelection::default()
    };
    assert_eq!(n.coarsen(md), VizCoarsen::Auto(9));
    assert_eq!(n.coarsen(VizFormat::Text), VizCoarsen::NumNodes(9));
    let capped = VizSelection {
        level: Some(2),
        num_nodes: Some(7),
        ..VizSelection::default()
    };
    assert_eq!(
        capped.coarsen(VizFormat::Text),
        VizCoarsen::LevelCapped {
            level: 2,
            max_groups: 7
        }
    );
    assert_eq!(zoom(1.0).coarsen(md), VizCoarsen::Zoom(1.0));
    assert!(validate_coarsen(VizCoarsen::Auto(0)).is_err());
    assert!(
        validate_coarsen(VizCoarsen::LevelCapped {
            level: 0,
            max_groups: 3
        })
        .is_err()
    );
}

#[test]
fn markdown_defaults_to_a_grouped_summary_and_focus_adds_a_boundary() {
    let (tmp, files) = toy_cycle_crate();
    let paths: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
    let out = tmp.path().join("summary.md");
    run(&out, &paths, VizSelection::default()).unwrap();
    let md = std::fs::read_to_string(&out).unwrap();
    assert!(md.starts_with("# Architecture summary\n"), "{md}");
    assert!(md.contains("## Groups"), "{md}");
    let request = VizRequest {
        selection: VizSelection::default(),
        focus: Some("a"),
    };
    run_viz(
        &out,
        &paths,
        None,
        &[],
        &request,
        kiss::LanguageTablesPresent::both(),
    )
    .unwrap();
    let md = std::fs::read_to_string(&out).unwrap();
    assert!(md.contains("## Boundary of `a`"), "{md}");
}
