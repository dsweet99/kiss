use kiss::config::Config;
use kiss::rust_graph::build_rust_dependency_graph;
use kiss::rust_parsing::parse_rust_file;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn write(root: &Path, rel: &str, body: &str) -> PathBuf {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, body).unwrap();
    path
}

fn two_crate_workspace() -> (TempDir, Vec<PathBuf>) {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"crates/a\", \"crates/b\"]\n");
    write(root, "crates/a/Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\n");
    write(root, "crates/b/Cargo.toml", "[package]\nname = \"b\"\nversion = \"0.1.0\"\n");
    let files = vec![
        write(root, "crates/a/src/lib.rs", "pub mod error;\npub mod x;\n"),
        write(root, "crates/a/src/error.rs", "pub struct E;\n"),
        write(root, "crates/a/src/x.rs", "use crate::error::E;\npub fn fx() -> E { E }\n"),
        write(root, "crates/b/src/lib.rs", "pub mod error;\npub mod x;\n"),
        write(
            root,
            "crates/b/src/error.rs",
            "use crate::x::fy;\npub struct E;\npub fn fe() { fy() }\n",
        ),
        write(root, "crates/b/src/x.rs", "pub fn fy() -> a::error::E { a::error::E }\n"),
    ];
    (tmp, files)
}

fn workspace_graph() -> (TempDir, kiss::graph::DependencyGraph) {
    let (tmp, files) = two_crate_workspace();
    let parsed: Vec<_> = files.iter().map(|p| parse_rust_file(p).unwrap()).collect();
    let refs: Vec<_> = parsed.iter().collect();
    (tmp, build_rust_dependency_graph(&refs))
}

#[test]
fn same_named_files_in_two_crates_stay_separate_nodes() {
    let (_tmp, graph) = workspace_graph();
    let mut names: Vec<&String> = graph.nodes.keys().collect();
    names.sort();
    assert_eq!(names, ["a.error", "a.lib", "a.x", "b.error", "b.lib", "b.x"]);
}

#[test]
fn crate_local_and_cross_crate_edges_resolve_to_the_right_crate() {
    let (_tmp, graph) = workspace_graph();
    let cycle_graph = graph.cycle_graph();
    let deps = |n: &str| {
        let mut d: Vec<String> = cycle_graph
            .edge_indices()
            .filter_map(|e| cycle_graph.edge_endpoints(e))
            .filter(|(a, _)| cycle_graph[*a] == n)
            .map(|(_, b)| cycle_graph[b].clone())
            .filter(|b| b != n)
            .collect();
        d.sort();
        d.dedup();
        d
    };
    assert_eq!(deps("a.x"), ["a.error"]);
    assert_eq!(deps("b.error"), ["b.x"]);
    assert_eq!(deps("b.x"), ["a.error"]);
    assert!(deps("a.error").is_empty());
}

#[test]
fn no_false_cycle_between_crates() {
    let (_tmp, graph) = workspace_graph();
    let mut config = Config::rust_defaults();
    config.cycle_size = 0;
    let viols = kiss::analyze_graph(&graph, &config);
    assert!(
        viols.iter().all(|v| v.metric != "cycle_size"),
        "{viols:#?}"
    );
}
