use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn kiss_stdout(root: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_kiss"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run kiss");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn violations(root: &Path, config: &str, metric: &str) -> Vec<String> {
    write(root, "kiss.toml", config);
    let prefix = format!("VIOLATION:{metric}:");
    kiss_stdout(root, &["check", "--config", "kiss.toml", "."])
        .lines()
        .filter(|l| l.starts_with(&prefix))
        .map(str::to_string)
        .collect()
}

fn python_two_subpackage_project() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let r = tmp.path();
    write(r, "mypkg/__init__.py", "");
    write(r, "mypkg/a/__init__.py", "");
    write(r, "mypkg/a/x.py", "from mypkg.b.y import g\n\ndef f():\n    return g()\n");
    write(r, "mypkg/a/z.py", "def h():\n    return 1\n");
    write(r, "mypkg/b/__init__.py", "");
    write(r, "mypkg/b/y.py", "from mypkg.a.z import h\n\ndef g():\n    return h()\n");
    tmp
}

fn rust_two_module_project() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let r = tmp.path();
    write(r, "Cargo.toml", "[package]\nname = \"toy\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write(r, "src/lib.rs", "pub mod a;\npub mod b;\n");
    write(r, "src/a/mod.rs", "pub mod x;\npub mod z;\n");
    write(r, "src/a/x.rs", "pub fn f() -> u8 { crate::b::y::g() }\n");
    write(r, "src/a/z.rs", "pub fn h() -> u8 { 1 }\n");
    write(r, "src/b/mod.rs", "pub mod y;\n");
    write(r, "src/b/y.rs", "pub fn g() -> u8 { crate::a::z::h() }\n");
    tmp
}

#[test]
fn python_subpackage_cycle_without_file_cycle_is_reported_when_configured() {
    let tmp = python_two_subpackage_project();
    let config = "[python]\ncycle_size = 0\ntop_level_cycle_size = 0\n";
    assert!(violations(tmp.path(), config, "cycle_size").is_empty());
    let found = violations(tmp.path(), config, "top_level_cycle_size");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("(2 top-level modules, threshold: 0)"), "{}", found[0]);
    assert!(found[0].contains("mypkg.a, "), "{}", found[0]);
    assert!(found[0].contains("mypkg.b}"), "{}", found[0]);
    assert!(found[0].contains("mypkg.a.x → "), "{}", found[0]);
    assert!(found[0].contains("mypkg.b.y → "), "{}", found[0]);
    assert!(found[0].ends_with("interface."), "{}", found[0]);
}

#[test]
fn rust_top_level_cycle_is_reported_when_configured_and_unlimited_by_default() {
    let tmp = rust_two_module_project();
    let enforced = "[rust]\ncycle_size = 0\ntop_level_cycle_size = 1\n";
    assert!(violations(tmp.path(), enforced, "cycle_size").is_empty());
    let found = violations(tmp.path(), enforced, "top_level_cycle_size");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("(2 top-level modules, threshold: 1): {a, b}"), "{}", found[0]);
    assert!(found[0].contains("a.x → b.y, b.y → a.z"), "{}", found[0]);
    assert!(violations(tmp.path(), "[rust]\ncycle_size = 0\n", "top_level_cycle_size").is_empty());
    assert!(violations(tmp.path(), "[rust]\ntop_level_cycle_size = 2\n", "top_level_cycle_size").is_empty());
}

#[test]
fn stats_reports_top_level_cycle_size() {
    let tmp = rust_two_module_project();
    let stats = kiss_stats_line(tmp.path());
    let cols: Vec<&str> = stats.split_whitespace().collect();
    assert_eq!(cols.first(), Some(&"top_level_cycle_size"), "{stats}");
    assert_eq!(cols.last(), Some(&"2"), "{stats}");
}

fn kiss_stats_line(root: &Path) -> String {
    kiss_stdout(root, &["stats", "."])
        .lines()
        .find(|l| l.starts_with("top_level_cycle_size"))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn rust_include_fragment_is_part_of_its_includer_in_cycles() {
    let tmp = TempDir::new().unwrap();
    let r = tmp.path();
    write(r, "Cargo.toml", "[package]\nname = \"toy\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write(r, "src/lib.rs", "pub mod p;\npub mod q;\n");
    write(r, "src/p.rs", "include!(\"p_body.rs\");\npub fn h() -> u8 { 1 }\n");
    write(r, "src/p_body.rs", "pub fn f() -> u8 { crate::q::g() }\n");
    write(r, "src/q.rs", "pub fn g() -> u8 { crate::p::h() }\n");
    let found = violations(r, "[rust]\ncycle_size = 0\n", "cycle_size");
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("(2 modules, threshold: 0)"), "{}", found[0]);
    assert!(!found[0].contains("p_body"), "{}", found[0]);
}
