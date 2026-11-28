use std::path::Path;
use super::entries::canonical;
use super::text::{python_docstring_line, rust_inner_doc_line};
use super::*;

fn write(root: &Path, rel: &str, body: &str) -> PathBuf {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, body).unwrap();
    path
}

#[test]
fn rust_inner_doc_skips_attributes_and_blank_doc_lines() {
    let src = "#![allow(dead_code)]\n// note\n//!\n//! Parses things.\n//! More.\nfn f() {}\n";
    assert_eq!(rust_inner_doc_line(src).as_deref(), Some("Parses things."));
    assert_eq!(rust_inner_doc_line("fn f() {}\n//! late\n"), None);
    assert_eq!(rust_inner_doc_line("/// item doc\nfn f() {}\n"), None);
}

#[test]
fn python_docstring_handles_single_and_multi_line_forms() {
    assert_eq!(
        python_docstring_line("#!/usr/bin/env python\n\"\"\"Run the thing.\"\"\"\n").as_deref(),
        Some("Run the thing.")
    );
    assert_eq!(
        python_docstring_line("r'''\n\n  Second line wins.\n'''\nx = 1\n").as_deref(),
        Some("Second line wins.")
    );
    assert_eq!(python_docstring_line("import os\n\"\"\"not a docstring\"\"\"\n"), None);
    assert_eq!(python_docstring_line("\"\"\"\"\"\"\n"), None);
}

#[test]
fn long_descriptions_are_clipped() {
    let long = format!("//! {}\n", "word ".repeat(40));
    let line = rust_inner_doc_line(&long).unwrap();
    assert!(line.chars().count() <= 100);
    assert!(line.ends_with('…'));
}

#[test]
fn readme_line_skips_headings_badges_and_html() {
    let tmp = tempfile::tempdir().unwrap();
    write(
        tmp.path(),
        "README.md",
        "# Title\n\n[![ci](x)](y)\n<p>\n\nFast neighbors for BO.\n",
    );
    assert_eq!(
        readme_line(tmp.path()).as_deref(),
        Some("Fast neighbors for BO.")
    );
    assert_eq!(readme_line(&tmp.path().join("missing")), None);
}

#[test]
fn rust_entries_cover_lib_main_bin_dir_declared_bins_and_pymodule() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"p\"\n[[bin]]\nname = \"tool\"\npath = \"tools/tool.rs\"\n",
    );
    let mut idx = EntryIndex::default();
    let lib = write(root, "src/lib.rs", "");
    let main = write(root, "src/main.rs", "");
    let extra = write(root, "src/bin/extra.rs", "");
    let tool = write(root, "tools/tool.rs", "");
    let plain = write(root, "src/plain.rs", "");
    assert_eq!(idx.rust_entry(&lib, "").as_deref(), Some("library root"));
    assert_eq!(idx.rust_entry(&main, "").as_deref(), Some("binary"));
    assert_eq!(idx.rust_entry(&extra, "").as_deref(), Some("binary `extra`"));
    assert_eq!(idx.rust_entry(&tool, "").as_deref(), Some("binary `tool`"));
    assert_eq!(idx.rust_entry(&plain, ""), None);
    assert_eq!(
        idx.rust_entry(&plain, "#[pymodule]\nfn m() {}").as_deref(),
        Some("Python extension module")
    );
    assert_eq!(
        idx.rust_entry(&plain, "let s = \"#[pymodule]\";\n"),
        None
    );
}

#[test]
fn python_entries_cover_console_scripts_main_module_and_guard() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "pyproject.toml",
        "[project]\nname = \"p\"\n[project.scripts]\nrunit = \"pkg.cli:main\"\n",
    );
    let mut idx = EntryIndex::default();
    let cli = write(root, "src/pkg/cli.py", "");
    let dunder = write(root, "src/pkg/__main__.py", "");
    let script = write(root, "scripts/go.py", "");
    let plain = write(root, "src/pkg/util.py", "");
    assert_eq!(
        idx.python_entry(&cli, "").as_deref(),
        Some("console script `runit`")
    );
    assert_eq!(
        idx.python_entry(&dunder, "").as_deref(),
        Some("`python -m` entry")
    );
    assert_eq!(
        idx.python_entry(&script, "if __name__ == \"__main__\":\n    pass\n")
            .as_deref(),
        Some("script (`__main__` guard)")
    );
    assert_eq!(idx.python_entry(&plain, "x = 1\n"), None);
    assert_eq!(
        idx.python_entry(&plain, "GUARD = 'if __name__ == \"__main__\"'\n"),
        None
    );
}

#[test]
fn collect_file_facts_counts_lines_and_statements() {
    let tmp = tempfile::tempdir().unwrap();
    let rs = write(tmp.path(), "a.rs", "//! Alpha.\npub fn f() {\n    let x = 1;\n    let _ = x;\n}\n");
    let py = write(tmp.path(), "b.py", "\"\"\"Beta.\"\"\"\nx = 1\ny = 2\n");
    let rs_parsed = kiss::rust_parsing::parse_rust_file(&rs).unwrap();
    let mut parser = kiss::parsing::create_parser().unwrap();
    let py_parsed = kiss::parsing::parse_file(&mut parser, &py).unwrap();
    let facts = collect_file_facts(&[py_parsed], &[rs_parsed]);
    let a = &facts[&canonical(&rs)];
    assert_eq!(a.lines, 5);
    assert!(a.statements >= 2, "{a:?}");
    assert_eq!(a.description.as_deref(), Some("Alpha."));
    let b = &facts[&canonical(&py)];
    assert_eq!(b.lines, 3);
    assert_eq!(b.description.as_deref(), Some("Beta."));
}
