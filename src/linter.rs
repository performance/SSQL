//! SSQL Style Linter (`--lint`)
//!
//! Style that the compiler accepts as written. What the compiler rejects
//! (ASCII digits, parentheses, a missing `।`) it reports itself, with the
//! place; the linter does not repeat it (internal issue 0013, G2).
//! - `LINT-003 (standard-spelling)`, a note: a word written with an anusvāra
//!   where the standard spelling has `म्` or a class nasal (`शीर्षकं` → <!-- lexicon-allow -->
//!   `शीर्षकम्`, `संख्या` → `सङ्ख्या`). The compiler reads both spellings the <!-- lexicon-allow -->
//!   same (internal issue 0002), so this is never a warning.
//!
//! LINT-001, LINT-002 and LINT-004 were retired in 0.5.2; their codes are
//! not reused.

use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LintSeverity {
    /// Something to change.
    Warning,
    /// Information only: the source is fine as it is.
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintDiagnostic {
    pub code: &'static str,
    pub line: usize,
    pub message: String,
    pub suggestion: String,
    pub severity: LintSeverity,
    /// Byte range in the source of exactly what the diagnostic is about,
    /// when it is about one word; `None` means the whole line.
    pub span: Option<(usize, usize)>,
}

impl std::fmt::Display for LintDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{}] line {}: {} (suggestion: {})",
            self.code, self.line, self.message, self.suggestion
        )
    }
}

/// Lint an SSQL file and return all style/purity diagnostics.
pub fn lint_ssql_file(path: &Path) -> Result<Vec<LintDiagnostic>> {
    let source = fs::read_to_string(path)
        .with_context(|| format!("Failed to read SSQL file {:?}", path))?;
    Ok(lint_ssql_source(&source))
}

/// Lint an SSQL source string and return its style diagnostics.
pub fn lint_ssql_source(source: &str) -> Vec<LintDiagnostic> {
    // LINT-003: words in a spelling other than the standard one (a note).
    crate::lexicon::nonstandard_spellings(source)
        .into_iter()
        .map(|note| LintDiagnostic {
            code: "LINT-003",
            line: source[..note.start].matches('\n').count() + 1,
            message: format!(
                "`{}` is written `{}` in the standard spelling; both compile the same.",
                note.typed, note.standard
            ),
            suggestion: note.standard,
            severity: LintSeverity::Note,
            span: Some((note.start, note.end)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_notes_name_each_word_exactly() {
        let src = "-- संख्या in a comment\nपुस्तकेभ्यः शीर्षकं च मूल्यम् च \"संख्या\" इति आख्या आह्रियेतां ।"; // lexicon-allow
        let notes: Vec<_> = lint_ssql_source(src).into_iter().filter(|d| d.code == "LINT-003").collect();
        let words: Vec<&str> = notes.iter().map(|d| &src[d.span.unwrap().0..d.span.unwrap().1]).collect();
        assert_eq!(words, ["शीर्षकं", "आह्रियेतां"]); // lexicon-allow
        assert!(notes.iter().all(|d| d.severity == LintSeverity::Note && d.line == 2));
        assert_eq!(notes[0].suggestion, "शीर्षकम्");
    }

    #[test]
    fn a_double_dash_comment_is_not_linted() {
        let src = "-- 20 (old)\nपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।\n-- the end";
        assert!(lint_ssql_source(src).is_empty(), "{:?}", lint_ssql_source(src));
    }
}
