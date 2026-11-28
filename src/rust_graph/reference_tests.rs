use super::build_rust_dependency_graph;
use crate::graph::DependencyGraph;

fn crate_graph(files: &[(&str, &str)]) -> DependencyGraph {
    let tmp = tempfile::TempDir::new().unwrap();
    for (rel, body) in files {
        let path = tmp.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
    }
    let parsed: Vec<_> = files
        .iter()
        .filter(|(rel, _)| rel.ends_with(".rs"))
        .map(|(rel, _)| crate::rust_parsing::parse_rust_file(&tmp.path().join(rel)).unwrap())
        .collect();
    let refs: Vec<_> = parsed.iter().collect();
    build_rust_dependency_graph(&refs)
}

fn refers(graph: &DependencyGraph, from: &str, to: &str) -> bool {
    graph
        .reference_edges
        .as_ref()
        .is_some_and(|edges| edges.contains(&(from.to_string(), to.to_string())))
}

fn cycle_sizes(graph: &DependencyGraph) -> Vec<usize> {
    let mut sizes: Vec<usize> = graph.find_cycles().cycles.iter().map(Vec::len).collect();
    sizes.sort_unstable();
    sizes
}

#[test]
fn crate_paths_in_use_and_bodies_make_sibling_cycles() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod a;\nmod b;\n"),
        ("src/a.rs", "use crate::b::B;\npub fn f() -> B { B }\n"),
        ("src/b.rs", "pub struct B;\npub fn g() { crate::a::f(); }\n"),
    ]);
    assert!(refers(&g, "a", "b") && refers(&g, "b", "a"));
    assert_eq!(cycle_sizes(&g), vec![2]);
}

#[test]
fn mod_declarations_alone_do_not_make_cycles() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod p;\n"),
        ("src/p/mod.rs", "mod c;\npub fn helper() {}\n"),
        ("src/p/c.rs", "pub fn f() { super::helper(); }\n"),
    ]);
    assert!(g.imports("p", "p.c") && refers(&g, "p.c", "p") && !refers(&g, "p", "p.c"));
    assert!(cycle_sizes(&g).is_empty());
}

#[test]
fn parent_code_using_child_plus_child_using_parent_is_a_cycle() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod p;\n"),
        ("src/p/mod.rs", "mod c;\npub fn helper() {}\npub fn run() { c::f(); }\n"),
        ("src/p/c.rs", "pub fn f() { super::helper(); }\n"),
    ]);
    assert_eq!(cycle_sizes(&g), vec![2]);
}

#[test]
fn reexport_lines_alone_are_not_dependencies() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod p;\n"),
        ("src/p/mod.rs", "mod c;\npub use c::f;\npub fn helper() {}\n"),
        ("src/p/c.rs", "pub fn f() { super::helper(); }\n"),
    ]);
    assert!(cycle_sizes(&g).is_empty());
}

#[test]
fn imported_names_used_as_single_idents_count() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod a;\nmod b;\n"),
        ("src/a.rs", "pub(crate) use crate::b::g;\npub fn f() { g(); }\n"),
        ("src/b.rs", "pub fn g() { crate::a::f(); }\n"),
    ]);
    assert_eq!(cycle_sizes(&g), vec![2]);
}

#[test]
fn reexported_items_resolve_to_the_defining_module() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod a;\nmod b;\npub use a::thing;\n"),
        ("src/a.rs", "pub fn thing() {}\n"),
        ("src/b.rs", "pub fn g() { crate::thing(); }\n"),
    ]);
    assert!(refers(&g, "b", "a"));
    assert!(!refers(&g, "b", "lib"));
}

#[test]
fn glob_reexport_in_inline_facade_resolves_through() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod a;\nmod b;\npub mod facade { pub use crate::a::*; }\n"),
        ("src/a.rs", "pub fn thing() {}\n"),
        ("src/b.rs", "pub fn g() { crate::facade::thing(); }\n"),
    ]);
    assert!(refers(&g, "b", "a"));
}

#[test]
fn path_attribute_children_resolve_super_to_declaring_module() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod out;\n"),
        ("src/out/mod.rs", "mod hook;\n"),
        ("src/out/hook.rs", "#[path = \"hook_exec.rs\"]\nmod exec;\npub fn h() {}\n"),
        ("src/out/hook_exec.rs", "pub fn e() { super::h(); }\n"),
    ]);
    assert!(refers(&g, "out.hook_exec", "out.hook"), "{:?}", g.nodes.keys());
    assert!(!refers(&g, "out.hook_exec", "out"));
}

#[test]
fn visibility_restrictions_add_no_edges() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod a;\npub fn root() {}\n"),
        ("src/a.rs", "pub(crate) fn f() {}\npub(super) fn g() {}\n"),
    ]);
    assert!(!refers(&g, "a", "lib"));
}

#[test]
fn library_crate_name_paths_from_the_binary_resolve() {
    let g = crate_graph(&[
        ("Cargo.toml", "[package]\nname = \"my-lib\"\nversion = \"0.1.0\"\n"),
        ("src/lib.rs", "pub mod a;\n"),
        ("src/a.rs", "pub fn f() {}\n"),
        ("src/main.rs", "fn main() { my_lib::a::f(); }\n"),
    ]);
    assert!(refers(&g, "main", "a"));
}

#[test]
fn same_named_modules_elsewhere_get_no_guessed_edges() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod x;\nmod y;\n"),
        ("src/x/mod.rs", "mod auth;\nuse auth::login;\n"),
        ("src/x/auth.rs", "pub fn login() {}\n"),
        ("src/y/mod.rs", "mod auth;\n"),
        ("src/y/auth.rs", "pub fn login() {}\n"),
    ]);
    assert!(refers(&g, "x", "x.auth"));
    assert!(!refers(&g, "x", "y.auth"));
}

#[test]
fn inline_module_paths_shadow_same_named_crate_modules() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod defaults;\nmod graph;\n"),
        ("src/defaults.rs", "pub mod graph { pub const X: usize = 0; }\npub fn f() -> usize { graph::X }\n"),
        ("src/graph.rs", "pub fn g() -> usize { crate::defaults::f() }\n"),
    ]);
    assert!(!refers(&g, "defaults", "graph"));
    assert!(cycle_sizes(&g).is_empty());
}

#[test]
fn bare_crate_module_paths_still_resolve_without_an_inline_module() {
    let g = crate_graph(&[
        ("src/lib.rs", "mod defaults;\nmod graph;\n"),
        ("src/defaults.rs", "pub fn f() -> usize { graph::X }\n"),
        ("src/graph.rs", "pub const X: usize = 0;\npub fn g() -> usize { crate::defaults::f() }\n"),
    ]);
    assert!(refers(&g, "defaults", "graph"));
    assert_eq!(cycle_sizes(&g), vec![2]);
}
