use super::*;
use std::path::PathBuf;

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_string()).collect()
}

fn shorts(names: &[&str], cwd: &str) -> Vec<String> {
    short_names(&set(names), Path::new(cwd))
        .into_values()
        .collect()
}

#[test]
fn names_are_relative_to_the_working_directory() {
    let got = shorts(
        &["home.u.proj.ops.evaluate", "home.u.proj.python"],
        "/home/u/proj",
    );
    assert_eq!(got, ["ops.evaluate", "python"]);
}

#[test]
fn working_directory_with_dots_in_its_name_is_stripped() {
    let got = shorts(&["tmp.x.y.pkg.a"], "/tmp/x.y");
    assert_eq!(got, ["pkg.a"]);
}

#[test]
fn names_outside_the_working_directory_lose_their_common_prefix() {
    let got = shorts(&["home.u.proj.pkg.a", "home.u.proj.pkg.b.c"], "/elsewhere");
    assert_eq!(got, ["a", "b.c"]);
    assert_eq!(shorts(&["home.u.a"], "/elsewhere"), ["a"]);
    assert_eq!(shorts(&["pkg", "pkg.a"], "/elsewhere"), ["pkg", "pkg.a"]);
}

fn graph(edges: &[(&str, &str)], paths: &[(&str, &str)]) -> DependencyGraph {
    let mut g = DependencyGraph::new();
    for (a, b) in edges {
        g.add_dependency(a, b);
    }
    for (m, p) in paths {
        g.get_or_create_node(m);
        g.paths.insert((*m).to_string(), PathBuf::from(p));
    }
    g
}

#[test]
fn similar_module_names_stay_distinct_nodes() {
    let g = graph(&[("analyze.cache", "analyze_cache")], &[]);
    let vg = build_viz_graph(
        &[LangGraph {
            tag: "rs",
            graph: &g,
        }],
        Path::new("/"),
    );
    let names: Vec<&str> = vg.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["analyze.cache", "analyze_cache"]);
    assert_eq!(vg.edges, BTreeSet::from([(0, 1)]));
    assert_eq!(vg.lang_depth, 0);
}

#[test]
fn language_tags_appear_only_when_names_collide() {
    let py = graph(&[("a", "b")], &[("a", "/r/a.py")]);
    let rs = graph(&[("c", "d")], &[("c", "/r/src/c.rs")]);
    let both = [
        LangGraph {
            tag: "py",
            graph: &py,
        },
        LangGraph {
            tag: "rs",
            graph: &rs,
        },
    ];
    let vg = build_viz_graph(&both, Path::new("/r"));
    let names: Vec<&str> = vg.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "d"]);
    assert!(!vg.tagged);
    assert_eq!(vg.lang_depth, 1);
    assert_eq!(vg.nodes[0].segs, ["py", "a"]);
    assert_eq!(vg.nodes[0].path.as_deref(), Some("a.py"));
    assert_eq!(vg.edges, BTreeSet::from([(0, 1), (2, 3)]));

    let rs_same = graph(&[("a", "d")], &[]);
    let clash = [
        LangGraph {
            tag: "py",
            graph: &py,
        },
        LangGraph {
            tag: "rs",
            graph: &rs_same,
        },
    ];
    let vg = build_viz_graph(&clash, Path::new("/r"));
    let names: Vec<&str> = vg.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["py:a", "py:b", "rs:a", "rs:d"]);
    assert!(vg.tagged);
}

#[test]
fn rust_inline_module_names_split_into_tree_segments() {
    let g = graph(&[], &[("graph::dependency_graph", "/r/src/graph/mod.rs")]);
    let vg = build_viz_graph(
        &[LangGraph {
            tag: "rs",
            graph: &g,
        }],
        Path::new("/r"),
    );
    assert_eq!(vg.nodes[0].segs, ["graph", "dependency_graph"]);
    assert_eq!(vg.nodes[0].name, "graph::dependency_graph");
}
