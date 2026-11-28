use std::path::Path;

use crate::code_roles::{CodeRole, SourceRoleIndex};
use crate::violation::Violation;

pub const COMMENT_METRIC: &str = "comment";
pub const DOC_METRIC: &str = "doc";

pub(super) fn skip_test_only_line(
    roles: Option<&SourceRoleIndex>,
    path: &Path,
    line: usize,
) -> bool {
    roles.is_some_and(|roles| roles.role_at(path, line) == CodeRole::TestOnly)
}

pub(crate) fn comment_violation(file: &Path, line: usize) -> Violation {
    metric_violation(
        file,
        line,
        COMMENT_METRIC,
        "Comment found (threshold: 0)",
        "Remove this comment. Keep documentation in a docstring or doc comment.",
    )
}

pub(crate) fn doc_violation(file: &Path, line: usize) -> Violation {
    metric_violation(
        file,
        line,
        DOC_METRIC,
        "Documentation found outside docs_allowed (threshold: 0)",
        "Move this file under a docs_allowed directory, or remove the docstring / doc comment.",
    )
}

fn metric_violation(
    file: &Path,
    line: usize,
    metric: &'static str,
    message: &'static str,
    suggestion: &'static str,
) -> Violation {
    let unit = file
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file.display().to_string());
    Violation::builder(file)
        .line(line)
        .unit_name(unit)
        .metric(metric)
        .value(1)
        .threshold(0)
        .message(message)
        .suggestion(suggestion)
        .build()
}
