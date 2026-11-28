use crate::viz_focus::{Boundary, BoundaryRow};
use std::io::Write;

const SHOWN_ROWS: usize = 10;

fn via(row: &BoundaryRow) -> String {
    row.via
        .iter()
        .map(|(name, n)| format!("`{name}` ({n})"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn write_rows(
    out: &mut dyn Write,
    heading: &str,
    via_col: &str,
    rows: &[BoundaryRow],
) -> std::io::Result<()> {
    writeln!(out, "### {heading}")?;
    writeln!(out)?;
    if rows.is_empty() {
        writeln!(out, "None.")?;
        return writeln!(out);
    }
    writeln!(out, "| Outside group | Module dependencies | {via_col} |")?;
    writeln!(out, "|---|---|---|")?;
    for row in rows.iter().take(SHOWN_ROWS) {
        writeln!(out, "| `{}` | {} | {} |", row.group, row.count, via(row))?;
    }
    if let Some(rest) = rows.get(SHOWN_ROWS..).filter(|r| !r.is_empty()) {
        let deps: usize = rest.iter().map(|r| r.count).sum();
        writeln!(out)?;
        writeln!(
            out,
            "{} more outside groups account for {deps} module dependencies.",
            rest.len()
        )?;
    }
    writeln!(out)
}

pub fn write_boundary(out: &mut dyn Write, b: &Boundary) -> std::io::Result<()> {
    writeln!(out, "## Boundary of `{}`", b.label)?;
    writeln!(out)?;
    write_rows(
        out,
        &format!("Outside groups that use `{}`", b.label),
        "Inside modules they use",
        &b.used_by,
    )?;
    write_rows(
        out,
        &format!("Outside groups that `{}` uses", b.label),
        "Outside modules used",
        &b.uses,
    )
}
