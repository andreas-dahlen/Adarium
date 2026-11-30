use std::path::Path;

use crate::{
    dependencies::Dependency,
    violations::{Violation, describe_violation},
};

pub(super) fn print_violation(violation: &Violation) {
    let description = describe_violation(violation);

    print_diagnostic(
        description.code,
        &description.message,
        &violation.source_file,
        &violation.metadata,
    );
}

/// Prints one diagnostic pointing at an import in `source_file`.
pub(super) fn print_diagnostic(code: &str, message: &str, source_file: &Path, import: &Dependency) {
    let location = &import.location;
    let excerpt = &import.excerpt;

    let line = location.start.line;
    let column = location.start.column;
    let underline_length = location.end.column.saturating_sub(column).max(1);

    println!("  ⚠ depends({code}): {message}");

    println!("     ╭─[{}:{}:{}]", source_file.display(), line, column);

    if let Some(before) = &excerpt.before {
        println!("{:>4} │ {}", line - 1, before);
    }

    println!("{:>4} │ {}", line, excerpt.line);
    println!(
        "     · {}{}",
        " ".repeat(column.saturating_sub(1) as usize),
        "─".repeat(underline_length as usize)
    );

    if let Some(after) = &excerpt.after {
        println!("{:>4} │ {}", line + 1, after);
    }

    println!("     ╰────");
}
