use kiss::{ParsedFile, ParsedRustFile};
use std::collections::HashMap;
use std::path::PathBuf;

mod entries;
mod text;

use entries::canonical;
pub use entries::EntryIndex;
pub use text::readme_line;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileFacts {
    pub lines: usize,
    pub statements: usize,
    pub description: Option<String>,
    pub entry: Option<String>,
}

fn py_facts(parsed: &ParsedFile, entries: &mut EntryIndex) -> FileFacts {
    FileFacts {
        lines: parsed.source.lines().count(),
        statements: kiss::compute_file_metrics(parsed).statements,
        description: text::python_docstring_line(&parsed.source),
        entry: entries.python_entry(&parsed.path, &parsed.source),
    }
}

fn rs_facts(parsed: &ParsedRustFile, entries: &mut EntryIndex) -> FileFacts {
    FileFacts {
        lines: parsed.source.lines().count(),
        statements: kiss::compute_rust_file_metrics(parsed).statements,
        description: text::rust_inner_doc_line(&parsed.source),
        entry: entries.rust_entry(&parsed.path, &parsed.source),
    }
}

#[must_use]
pub fn collect_file_facts(
    py: &[ParsedFile],
    rs: &[ParsedRustFile],
) -> HashMap<PathBuf, FileFacts> {
    let mut entries = EntryIndex::default();
    let mut out = HashMap::new();
    for parsed in py {
        out.insert(canonical(&parsed.path), py_facts(parsed, &mut entries));
    }
    for parsed in rs {
        out.insert(canonical(&parsed.path), rs_facts(parsed, &mut entries));
    }
    out
}
