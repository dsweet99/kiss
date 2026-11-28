use super::error::RoleBuildError;
use super::index::SourceRoleIndex;
use super::python::classify_python;
use super::rust::{classify_rust, classify_rust_with_known};
use super::rust_walk::WalkOutput;
use crate::parsing::ParsedFile;
use crate::rust_parsing::ParsedRustFile;
use std::path::PathBuf;

pub fn build_source_role_index(
    py_parsed: &[ParsedFile],
    rs_parsed: &[ParsedRustFile],
    py_files: &[PathBuf],
    rs_files: &[PathBuf],
) -> Result<SourceRoleIndex, RoleBuildError> {
    let py_refs: Vec<&ParsedFile> = py_parsed.iter().collect();
    let rs_refs: Vec<&ParsedRustFile> = rs_parsed.iter().collect();
    std::thread::scope(|scope| {
        let py_handle = scope.spawn(|| classify_python(&py_refs, py_files));
        let rust_index = classify_rust(&rs_refs, rs_files)?;
        let mut index = py_handle.join().expect("python roles thread")?;
        index.merge_from(rust_index);
        Ok(index)
    })
}

pub fn classify_rust_skipping_missing(
    rs_parsed: &[&ParsedRustFile],
    rs_files: &[PathBuf],
) -> Result<(SourceRoleIndex, Vec<PathBuf>), RoleBuildError> {
    let mut missing: Vec<PathBuf> = Vec::new();
    let index = classify_rust_with_known(rs_parsed, rs_files, &mut |path, _, _, _| {
        (!path.is_file()).then(|| {
            missing.push(path.to_path_buf());
            Ok(WalkOutput {
                ranges: Vec::new(),
                mods: Vec::new(),
                includes: Vec::new(),
            })
        })
    })?;
    missing.sort();
    missing.dedup();
    Ok((index, missing))
}

#[cfg(test)]
mod build_test {
    use super::*;

    #[test]
    fn empty_inputs_build_empty_index() {
        let index = build_source_role_index(&[], &[], &[], &[]).unwrap();
        assert_eq!(index.file_count(), 0);
    }

    #[test]
    fn missing_path_module_is_skipped_and_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("lib.rs");
        std::fs::write(&lib, "#[path = \"gone.rs\"]\nmod gone;\npub fn f() {}\n").unwrap();
        let parsed = crate::rust_parsing::parse_rust_file(&lib).unwrap();
        assert!(classify_rust(&[&parsed], std::slice::from_ref(&lib)).is_err());
        let (index, missing) =
            classify_rust_skipping_missing(&[&parsed], std::slice::from_ref(&lib)).unwrap();
        assert_eq!(missing.len(), 1);
        assert!(missing[0].ends_with("gone.rs"));
        assert!(index.file_count() >= 1);
    }
}
