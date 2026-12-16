//! The "What's new" list of an update.

use crate::casing::starts_with_ignore_case;

/// Release notes (Markdown) as plain lines for the update dialog: one per bullet, without Markdown marks. Headings, empty
/// lines and the release page's links are left out.
pub fn release_note_lines(markdown: &str) -> Vec<String> {
    markdown
        .split('\n')
        .map(str::trim)
        .filter(|line| !matches!(*line, "" | "-" | "*") && !line.starts_with('#') && !starts_with_ignore_case(line, "http"))
        .map(|line| line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).unwrap_or(line).trim())
        .map(|line| line.replace("**", "").replace('`', ""))
        .filter(|line| !line.is_empty())
        .collect()
}
