use super::*;

#[test]
fn test_dot_escape_escapes_backslashes_and_quotes() {
    assert_eq!(dot_escape(r#"a\b"c"#), r#"a\\b\"c"#);
}

#[test]
fn test_node_label_includes_path_when_present() {
    assert_eq!(node_label("name", None), "name");
    let p = PathBuf::from("src/main.rs");
    let label = node_label("name", Some(&p));
    assert!(label.contains("name"));
    assert!(label.contains("src/main.rs"));
}

#[test]
fn test_viz_format_for_path() {
    assert_eq!(
        viz_format_for_path(Path::new("a.dot")).unwrap(),
        VizFormat::Dot
    );
    assert_eq!(
        viz_format_for_path(Path::new("a.mmd")).unwrap(),
        VizFormat::Mermaid
    );
    assert_eq!(
        viz_format_for_path(Path::new("a.mermaid")).unwrap(),
        VizFormat::Mermaid
    );
    assert_eq!(
        viz_format_for_path(Path::new("a.md")).unwrap(),
        VizFormat::MarkdownMermaid
    );

    let err = viz_format_for_path(Path::new("a.txt")).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(
        err.to_string()
            .contains("Unsupported output file extension")
    );

    let err2 = viz_format_for_path(Path::new("a")).unwrap_err();
    assert_eq!(err2.kind(), std::io::ErrorKind::InvalidInput);
    assert!(err2.to_string().contains("must have an extension"));
}

#[test]
fn test_write_graph_dot_writes_stable_nodes_and_edges() {
    let mut g = DependencyGraph::new();
    g.paths.insert("a".to_string(), PathBuf::from("a.py"));
    g.paths.insert("b".to_string(), PathBuf::from("b.py"));
    g.add_dependency("a", "b");

    let mut out: Vec<u8> = Vec::new();
    write_graph_dot(&mut out, &g, "py").unwrap();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("\"py:a\""));
    assert!(s.contains("\"py:b\""));
    assert!(s.contains("\"py:a\" -> \"py:b\";"));
}

#[test]
fn test_write_graph_mermaid_writes_nodes_and_edges() {
    let mut g = DependencyGraph::new();
    g.paths.insert("a".to_string(), PathBuf::from("a.py"));
    g.paths.insert("b".to_string(), PathBuf::from("b.py"));
    g.add_dependency("a", "b");

    let mut out: Vec<u8> = Vec::new();
    write_graph_mermaid(&mut out, &g, "py").unwrap();
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("py__a["));
    assert!(s.contains("py__b["));
    assert!(s.contains("py__a --> py__b"));
}

#[test]
fn test_clamp_zoom() {
    assert!(clamp_zoom(0.0).is_ok());
    assert!(clamp_zoom(1.0).is_ok());
    assert!(clamp_zoom(0.5).is_ok());
    assert!(clamp_zoom(-0.1).is_err());
    assert!(clamp_zoom(1.1).is_err());
}

#[test]
fn test_combined_node_key() {
    assert_eq!(combined_node_key("py", "foo"), "py:foo");
    assert_eq!(combined_node_key("rs", "bar"), "rs:bar");
}

#[test]
fn test_collect_graph_nodes_and_edges() {
    let mut graph = DependencyGraph::new();
    graph.add_dependency("a", "b");
    let (nodes, edges, _) = collect_graph_nodes_and_edges(&graph, "test");
    assert!(nodes.contains("test:a"));
    assert!(nodes.contains("test:b"));
    assert!(edges.contains(&("test:a".to_string(), "test:b".to_string())));
}

#[test]
fn test_mermaid_escape_label() {
    assert_eq!(mermaid_escape_label("a<b>c"), "a&lt;b&gt;c");
    assert_eq!(mermaid_escape_label("a&b"), "a&amp;b");
    assert_eq!(mermaid_escape_label("a\"b"), "a&quot;b");
}

#[test]
fn test_mermaid_node_id() {
    assert_eq!(mermaid_node_id("rs", "Foo"), "rs__foo");
    assert_eq!(mermaid_node_id("py", "bar-baz"), "py__bar_baz");
}

#[test]
fn test_run_viz_errors_on_no_source_files() {
    let out_path = Path::new("does-not-matter.dot");
    let err = run_viz(
        out_path,
        &[],
        None,
        &[],
        VizCoarsen::Zoom(1.0),
        kiss::LanguageTablesPresent::both(),
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(err.to_string().contains("No source files"));
}

#[test]
fn test_run_viz_rejects_zero_num_nodes() {
    let out_path = Path::new("does-not-matter.dot");
    let err = run_viz(
        out_path,
        &[],
        None,
        &[],
        VizCoarsen::NumNodes(0),
        kiss::LanguageTablesPresent::both(),
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(err.to_string().contains("num-nodes"));
}

#[test]
fn test_validate_coarsen_passes_through_valid_inputs() {
    assert!(matches!(
        validate_coarsen(VizCoarsen::Zoom(0.5)).unwrap(),
        VizCoarsen::Zoom(z) if (z - 0.5).abs() < f64::EPSILON
    ));
    assert!(matches!(
        validate_coarsen(VizCoarsen::NumNodes(3)).unwrap(),
        VizCoarsen::NumNodes(3)
    ));
    assert!(validate_coarsen(VizCoarsen::Zoom(1.5)).is_err());
    assert!(validate_coarsen(VizCoarsen::NumNodes(0)).is_err());
}

#[test]
fn test_renders_full_graph_only_for_zoom_one() {
    assert!(renders_full_graph(VizCoarsen::Zoom(1.0)));
    assert!(!renders_full_graph(VizCoarsen::Zoom(0.5)));
    assert!(!renders_full_graph(VizCoarsen::NumNodes(1)));
    assert!(!renders_full_graph(VizCoarsen::NumNodes(100)));
}

#[test]
fn test_write_format_header_footer() {
    let mut buf = Vec::new();
    write_format_header(&mut buf, VizFormat::Mermaid).unwrap();
    assert!(String::from_utf8(buf.clone()).unwrap().contains("graph LR"));
    write_format_footer(&mut buf, VizFormat::Mermaid).unwrap();
}

#[test]
fn test_write_graph_for_format() {
    let mut graph = DependencyGraph::new();
    graph.add_dependency("a", "b");
    let mut buf = Vec::new();
    write_graph_for_format(&mut buf, &graph, "test", VizFormat::Mermaid).unwrap();
    assert!(!buf.is_empty());
}

#[test]
fn test_write_coarsened_for_format() {
    let cg = CoarsenedGraph {
        labels: vec!["x".into()],
        edges: BTreeSet::new(),
    };
    let mut buf = Vec::new();
    write_coarsened_for_format(&mut buf, &cg, VizFormat::Mermaid).unwrap();
    assert!(!buf.is_empty());
}

#[test]
fn test_write_coarsened_mermaid_each_node_is_one_source_line() {
    let cg = CoarsenedGraph {
        labels: vec!["tests (74 nodes)".into(), "analyze (22 nodes)".into()],
        edges: BTreeSet::from([(0usize, 1usize)]),
    };
    let mut buf = Vec::new();
    write_coarsened_mermaid(&mut buf, &cg).unwrap();
    let s = String::from_utf8(buf).unwrap();
    for line in s.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("c")
            && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
            && line.contains("[\"")
        {
            assert!(
                line.contains("\"]"),
                "coarsened mermaid node must be one line ending with \"]; got {line:?}"
            );
        }
    }
}

#[test]
fn test_write_coarsened_mermaid_normalizes_embedded_newlines_in_label() {
    let cg = CoarsenedGraph {
        labels: vec!["bad\nlabel".into()],
        edges: BTreeSet::new(),
    };
    let mut buf = Vec::new();
    write_coarsened_mermaid(&mut buf, &cg).unwrap();
    let s = String::from_utf8(buf).unwrap();
    assert!(
        s.contains("bad — label"),
        "expected newline folded into line for Mermaid; got {s:?}"
    );
    assert_eq!(
        s.lines().filter(|l| l.contains("c0[")).count(),
        1,
        "node definition should not span multiple lines: {s:?}"
    );
}

#[test]
fn test_build_py_graph_empty() {
    let graph = crate::analyze::build_py_graph_from_files(&[]).unwrap();
    assert!(graph.nodes.is_empty());
}

#[test]
fn test_build_rs_graph_empty() {
    let graph = crate::analyze::build_rs_graph_from_files(&[]).unwrap();
    assert!(graph.nodes.is_empty());
}

#[test]
fn test_touch_coarsened_helpers_for_static_touch() {
    let cg = CoarsenedGraph {
        labels: vec!["x".into()],
        edges: BTreeSet::new(),
    };
    let mut out = Vec::new();
    write_coarsened_dot(&mut out, &cg).unwrap();
    out.clear();
    write_coarsened_mermaid(&mut out, &cg).unwrap();

    let coarse = build_coarsened_graph(&[], &[], VizCoarsen::Zoom(0.2)).unwrap();
    assert!(!coarse.labels.is_empty());

    let coarse_n = build_coarsened_graph(&[], &[], VizCoarsen::NumNodes(1)).unwrap();
    assert_eq!(coarse_n.labels.len(), 1);
}

fn toy_cycle_crate_graph() -> (tempfile::TempDir, kiss::DependencyGraph) {
    let tmp = tempfile::TempDir::new().unwrap();
    let files = [
        ("src/lib.rs", "pub mod a;\npub mod b;\n"),
        ("src/a.rs", "pub fn fa() -> u32 { crate::b::fb() + 1 }\npub fn ga() -> u32 { 2 }\n"),
        ("src/b.rs", "pub fn fb() -> u32 { super::a::ga() }\n"),
    ];
    let mut paths = Vec::new();
    for (rel, body) in files {
        let path = tmp.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        paths.push(path);
    }
    let graph = crate::analyze::build_rs_graph_from_files(&paths).unwrap();
    (tmp, graph)
}

#[test]
fn test_viz_draws_the_edges_kiss_check_uses_for_cycles() {
    let (_tmp, graph) = toy_cycle_crate_graph();
    assert_eq!(graph.find_cycles().cycles.len(), 1);
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let edges = dependency_edges(&graph);
    assert!(edges.contains(&pair("a", "b")) && edges.contains(&pair("b", "a")));
    assert!(!edges.contains(&pair("lib", "a")), "mod declarations are not dependencies");

    let mut dot = Vec::new();
    write_graph_for_format(&mut dot, &graph, "rs", VizFormat::Dot).unwrap();
    let dot = String::from_utf8(dot).unwrap();
    assert!(dot.contains("\"rs:a\" -> \"rs:b\"") && dot.contains("\"rs:b\" -> \"rs:a\""));

    let mut mermaid = Vec::new();
    write_graph_for_format(&mut mermaid, &graph, "rs", VizFormat::Mermaid).unwrap();
    let mermaid = String::from_utf8(mermaid).unwrap();
    assert_eq!(mermaid.matches(" --> ").count(), 2, "{mermaid}");

    let (_, combined, _) = collect_graph_nodes_and_edges(&graph, "rs");
    assert!(combined.contains(&pair("rs:a", "rs:b")) && combined.contains(&pair("rs:b", "rs:a")));
}
