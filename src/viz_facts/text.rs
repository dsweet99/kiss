use std::path::Path;

const MAX_DESCRIPTION_CHARS: usize = 100;

fn clip(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    if line.chars().count() <= MAX_DESCRIPTION_CHARS {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(MAX_DESCRIPTION_CHARS - 1).collect();
    Some(format!("{}…", cut.trim_end()))
}

#[must_use]
pub fn rust_inner_doc_line(source: &str) -> Option<String> {
    for line in source.lines() {
        let t = line.trim();
        if let Some(doc) = t.strip_prefix("//!") {
            match clip(doc) {
                Some(found) => return Some(found),
                None => continue,
            }
        }
        let skippable = t.is_empty() || t.starts_with("#![") || t.starts_with("//");
        if !skippable {
            return None;
        }
    }
    None
}

fn docstring_open(line: &str) -> Option<(&'static str, &str)> {
    let body = line.trim_start_matches(['r', 'R', 'u', 'U', 'b', 'B']);
    ["\"\"\"", "'''", "\"", "'"]
        .into_iter()
        .find_map(|quote| body.strip_prefix(quote).map(|rest| (quote, rest)))
}

#[must_use]
pub fn python_docstring_line(source: &str) -> Option<String> {
    let mut lines = source.lines().map(str::trim);
    let first = lines.find(|t| !t.is_empty() && !t.starts_with('#'))?;
    let (quote, rest) = docstring_open(first)?;
    let head = rest.split(quote).next().unwrap_or(rest);
    if let Some(found) = clip(head) {
        return Some(found);
    }
    if rest.contains(quote) {
        return None;
    }
    lines
        .map(|t| t.split(quote).next().unwrap_or(t))
        .find_map(clip)
}

fn is_readme_prose(t: &str) -> bool {
    !t.is_empty()
        && !["#", "[", "!", "<", "---", "===", "```", "|", ">"]
            .iter()
            .any(|p| t.starts_with(p))
}

#[must_use]
pub fn readme_line(dir: &Path) -> Option<String> {
    let text = ["README.md", "README.rst", "README.txt", "README"]
        .iter()
        .find_map(|name| std::fs::read_to_string(dir.join(name)).ok())?;
    text.lines()
        .map(str::trim)
        .find(|t| is_readme_prose(t))
        .and_then(clip)
}
