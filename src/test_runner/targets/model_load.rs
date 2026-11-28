use std::path::Path;

use kiss::Language;

use super::model::SourceModel;
use super::{model_python, model_rust};

pub(crate) fn load_source_model(path: &Path, language: Language) -> Result<SourceModel, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let line_count = u32::try_from(content.lines().count()).unwrap_or(u32::MAX);
    match language {
        Language::Python => model_python::build_python_model(path, content, line_count),
        Language::Rust => model_rust::build_rust_model(path, content, line_count),
    }
}
