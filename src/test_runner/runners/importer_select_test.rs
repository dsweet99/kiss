use super::importer_files;

#[test]
fn changed_test_fragment_selects_the_file_that_includes_it() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path();
    let src = root.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"toy\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(src.join("lib.rs"), "pub mod mixed;\n").unwrap();
    std::fs::write(
        src.join("mixed.rs"),
        "pub fn f() -> u8 { 1 }\n#[cfg(test)]\nmod tests {\n    include!(\"mixed_test.rs\");\n}\n",
    )
    .unwrap();
    std::fs::write(
        src.join("mixed_test.rs"),
        "#[test]\nfn t() { assert_eq!(super::f(), 1); }\n",
    )
    .unwrap();
    let fragment = kiss::rust_include::canonical_path(&src.join("mixed_test.rs"));
    let extra = importer_files(root, &[], std::slice::from_ref(&fragment)).unwrap();
    let includer = kiss::rust_include::canonical_path(&src.join("mixed.rs"));
    assert!(extra.contains(&includer), "{extra:?}");
    assert!(!extra.contains(&fragment), "{extra:?}");
}
