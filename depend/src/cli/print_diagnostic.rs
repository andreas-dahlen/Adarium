use std::path::Path;

use crate::{
    dependencies::Dependency,
    violations::{Violation, describe_violation},
};

pub(super) fn print_violation(violation: &Violation) {
    let description = describe_violation(violation);

    print_diagnostic(
        description.kind,
        &description.message,
        &violation.source,
        &violation.dependency,
    );
}

/// Prints one diagnostic pointing at `dependency` in the file `source`.
pub(super) fn print_diagnostic(code: &str, message: &str, source: &Path, dependency: &Dependency) {
    let location = &dependency.location;
    let excerpt = &dependency.excerpt;

    let line = location.start.line;
    let column = location.start.column;
    let underline_length = location.end.column.saturating_sub(column).max(1);

    println!("  ⚠ depends({code}): {message}");

    println!("     ╭─[{}:{}:{}]", source.display(), line, column);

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
