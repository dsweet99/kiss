use super::*;
use crate::viz_coarsen::{by_level, identity};
use crate::viz_model::VizNode;

fn toy() -> VizGraph {
    let node = |name: &str, path: Option<&str>| VizNode {
        name: name.to_string(),
        segs: name.split('.').map(str::to_string).collect(),
        path: path.map(str::to_string),
        facts: None,
    };
    VizGraph {
        nodes: vec![
            node("a.x", Some("src/a/x.rs")),
            node("a.y", None),
            node("b", Some("src/b.rs")),
            node("q\"t", None),
        ],
        edges: [(0, 2), (1, 2), (2, 0)].into_iter().collect(),
        ..VizGraph::default()
    }
}

fn render(c: &Clustering, format: VizFormat) -> String {
    let mut out = Vec::new();
    write_clustering(&mut out, &toy(), c, format).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn dot_labels_use_a_real_line_break_escape() {
    let dot = render(&identity(&toy()), VizFormat::Dot);
    assert!(dot.contains("n0 [label=\"a.x\\nsrc/a/x.rs\"];"), "{dot}");
    assert!(!dot.contains("\\\\n"), "{dot}");
    assert!(dot.contains("n3 [label=\"q\\\"t\"];"), "{dot}");
}

#[test]
fn dot_marks_weights_and_cycle_edges() {
    let dot = render(&by_level(&toy(), 1), VizFormat::Dot);
    assert!(dot.contains("n0 [label=\"a\\n2 modules\"];"), "{dot}");
    assert!(dot.contains("n0 -> n1 [label=\"2\", color=red];"), "{dot}");
    assert!(dot.contains("n1 -> n0 [color=red];"), "{dot}");
    assert!(dot.ends_with("}\n"));
}

#[test]
fn mermaid_ids_are_unique_and_cycles_are_thick() {
    let mmd = render(&identity(&toy()), VizFormat::Mermaid);
    assert!(mmd.starts_with("graph LR\n"), "{mmd}");
    for i in 0..4 {
        assert_eq!(mmd.matches(&format!("  n{i}[")).count(), 1, "{mmd}");
    }
    assert!(mmd.contains("n0[\"a.x<br/>src/a/x.rs\"]"), "{mmd}");
    assert!(mmd.contains("n3[\"q&quot;t\"]"), "{mmd}");
    assert!(
        mmd.contains("n0 ==> n2") && mmd.contains("n1 --> n2"),
        "{mmd}"
    );
    let level = render(&by_level(&toy(), 1), VizFormat::MarkdownMermaid);
    assert!(
        level.starts_with("```mermaid\n") && level.ends_with("```\n"),
        "{level}"
    );
    assert!(level.contains("n0 ==>|2| n1"), "{level}");
}

#[test]
fn text_is_a_sorted_adjacency_list() {
    let txt = render(&identity(&toy()), VizFormat::Text);
    let body: Vec<&str> = txt.lines().skip(1).collect();
    assert_eq!(body, ["a.x: b", "a.y: b", "b: a.x", "q\"t:"]);
    assert!(txt.starts_with("# kiss viz: 4 nodes, 3 edges"), "{txt}");
    let level = render(&by_level(&toy(), 1), VizFormat::Text);
    assert!(level.contains("\na (2 modules): b(2)\nb: a\n"), "{level}");
}
