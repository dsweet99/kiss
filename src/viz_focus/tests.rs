use super::*;
use crate::viz_model::toy_graph;

fn sample() -> VizGraph {
    toy_graph(
        &["app", "app.cli", "core", "core.a", "core.b", "core.deep.c", "util"],
        &[(1, 3), (0, 4), (3, 4), (4, 6), (5, 3), (6, 0)],
    )
}

#[test]
fn focus_keeps_inside_modules_and_strips_the_prefix() {
    let f = focus(&sample(), "core").unwrap();
    let names: Vec<&str> = f.graph.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["core.a", "core.b", "core", "core.deep.c"]);
    let segs: Vec<Vec<String>> = f.graph.nodes.iter().map(|n| n.segs.clone()).collect();
    assert_eq!(segs[0], ["a"]);
    assert_eq!(segs[2], ["core"]);
    assert_eq!(segs[3], ["deep", "c"]);
    assert_eq!(f.graph.edges.len(), 2);
    assert_eq!(f.graph.title_prefix, "core.");
}

#[test]
fn boundary_lists_users_and_dependencies_with_the_modules_behind_them() {
    let f = focus(&sample(), "core").unwrap();
    assert_eq!(f.boundary.label, "core");
    assert_eq!(
        f.boundary.used_by,
        vec![BoundaryRow {
            group: "app".into(),
            count: 2,
            via: vec![("core.a".into(), 1), ("core.b".into(), 1)],
        }]
    );
    assert_eq!(
        f.boundary.uses,
        vec![BoundaryRow {
            group: "util".into(),
            count: 1,
            via: vec![("util".into(), 1)],
        }]
    );
}

#[test]
fn unknown_focus_is_an_error() {
    let err = focus(&sample(), "nope").err().unwrap();
    assert!(err.to_string().contains("--focus nope"));
    assert!(focus(&sample(), "").is_err());
}
