use super::*;
use crate::code_roles::SourceSpan;

fn imports_with(includes: &[(&str, &str)], uses: &[(&str, &str)]) -> RustImports {
    let span = SourceSpan::whole_file("");
    let mut imports = syn::parse_file("")
        .map(|ast| super::super::extract_rust_imports(&ast))
        .unwrap();
    imports.include_spans = includes
        .iter()
        .map(|(suffix, lit)| ((*suffix).to_string(), (*lit).to_string(), span))
        .collect();
    imports.use_spans = uses
        .iter()
        .map(|(suffix, path)| ((*suffix).to_string(), (*path).to_string(), span))
        .collect();
    imports
}

fn tmp_files(names: &[&str]) -> (tempfile::TempDir, Vec<PathBuf>) {
    let tmp = tempfile::TempDir::new().unwrap();
    let src = tmp.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    let paths = names
        .iter()
        .map(|n| {
            let p = src.join(n);
            std::fs::write(&p, "").unwrap();
            p
        })
        .collect();
    (tmp, paths)
}

#[test]
fn nested_include_chain_resolves_to_outermost_includer_and_suffix() {
    let (_tmp, p) = tmp_files(&["a.rs", "b.rs", "c.rs"]);
    let files = vec![
        (p[0].clone(), imports_with(&[("tests", "b.rs")], &[])),
        (p[1].clone(), imports_with(&[("inner", "c.rs")], &[])),
        (p[2].clone(), imports_with(&[], &[("", "crate::x")])),
    ];
    let owners = include_owners(&files);
    assert_eq!(owners.len(), 2);
    let c = &owners[&canonical_path(&p[2])];
    assert_eq!(c.file, p[0]);
    assert_eq!(c.suffix, "tests::inner");
    let view = module_view(&files, &owners);
    assert_eq!(view[2].0, p[0]);
    assert_eq!(view[2].1.use_spans[0].0, "tests::inner");
    assert_eq!(view[0].0, p[0]);
}

#[test]
fn include_cycle_and_unscanned_targets_have_no_owner() {
    let (_tmp, p) = tmp_files(&["a.rs", "b.rs"]);
    let files = vec![
        (p[0].clone(), imports_with(&[("", "b.rs"), ("", "missing.rs")], &[])),
        (p[1].clone(), imports_with(&[("", "a.rs")], &[])),
    ];
    assert!(include_owners(&files).is_empty());
}

#[test]
fn first_includer_in_path_order_owns_shared_fragment() {
    let (_tmp, p) = tmp_files(&["a.rs", "b.rs", "frag.rs"]);
    let files = vec![
        (p[1].clone(), imports_with(&[("", "frag.rs")], &[])),
        (p[0].clone(), imports_with(&[("m", "frag.rs")], &[])),
        (p[2].clone(), imports_with(&[], &[])),
    ];
    let owner = &include_owners(&files)[&canonical_path(&p[2])];
    assert_eq!((owner.file.clone(), owner.suffix.as_str()), (p[0].clone(), "m"));
}

#[test]
fn join_suffix_handles_empty_sides() {
    assert_eq!(join_suffix("", "x"), "x");
    assert_eq!(join_suffix("x", ""), "x");
    assert_eq!(join_suffix("a", "b"), "a::b");
}
