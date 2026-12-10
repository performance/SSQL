//! SSQL Style & Linguistic Purity Linter (`--lint`)
//!
//! Enforces SSQL's Devanagari and Pāṇinian stylistic standards beyond core
//! compiler semantics:
//! - `LINT-001 (ascii-numerals)`: Detects ASCII digits (`0-9`) outside SQL
//!   identifier aliases (`"..." इति आख्या`) and recommends Devanagari (`०-९`).
//! - `LINT-002 (legacy-parentheses)`: Detects ASCII parentheses `(` or `)` in
//!   SSQL statements and recommends `यत् ... इति` or clause-level markers.
//! - `LINT-003 (standard-spelling)`, a note: a word written with an anusvāra
//!   where the standard spelling has `म्` or a class nasal (`शीर्षकं` → <!-- lexicon-allow -->
//!   `शीर्षकम्`, `संख्या` → `सङ्ख्या`). The compiler reads both spellings the <!-- lexicon-allow -->
//!   same (internal issue 0002), so this is never a warning.
//! - `LINT-004 (missing-purnadanda)`: Detects statements that do not end with
//!   the Devanagari Pūrṇadaṇḍa (`।`).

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

/// Lint an SSQL source string and return all style/purity diagnostics.
pub fn lint_ssql_source(source: &str) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut has_non_comment_content = false;
    let mut last_non_comment_line = (0usize, String::new());

    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let code_part = strip_line_comment(raw_line).trim();
        if code_part.is_empty() {
            continue;
        }
        has_non_comment_content = true;
        last_non_comment_line = (line_no, code_part.to_string());

        // LINT-001: Check for ASCII digits outside quotes
        let unquoted = strip_quoted_strings(code_part);
        if unquoted.chars().any(|c| c.is_ascii_digit()) {
            let fixed = crate::sql_importer::to_devanagari_numerals(code_part);
            diagnostics.push(LintDiagnostic {
                code: "LINT-001",
                line: line_no,
                message: "ASCII numerals (0-9) found in SSQL code; use Devanagari numerals (०-९)."
                    .to_string(),
                suggestion: fixed,
                severity: LintSeverity::Warning,
                span: None,
            });
        }

        // LINT-002: Check for legacy ASCII parentheses outside quotes
        if unquoted.contains('(') || unquoted.contains(')') {
            diagnostics.push(LintDiagnostic {
                code: "LINT-002",
                line: line_no,
                message: "Legacy ASCII parentheses '(' or ')' found; use native Devanagari grouping 'यत् ... इति' or clause delimiters.".to_string(),
                suggestion: code_part
                    .replace('(', "यत् ")
                    .replace(')', " इति"),
                severity: LintSeverity::Warning,
                span: None,
            });
        }
    }

    // LINT-003: words in a spelling other than the standard one (a note).
    for note in crate::lexicon::nonstandard_spellings(source) {
        diagnostics.push(LintDiagnostic {
            code: "LINT-003",
            line: source[..note.start].matches('\n').count() + 1,
            message: format!(
                "`{}` is written `{}` in the standard spelling; both compile the same.",
                note.typed, note.standard
            ),
            suggestion: note.standard,
            severity: LintSeverity::Note,
            span: Some((note.start, note.end)),
        });
    }

    // LINT-004: Ensure the final statement terminates with Pūrṇadaṇḍa (।)
    if has_non_comment_content && !last_non_comment_line.1.ends_with('।') {
        diagnostics.push(LintDiagnostic {
            code: "LINT-004",
            line: last_non_comment_line.0,
            message: "SSQL statement does not end with Pūrṇadaṇḍa ('।').".to_string(),
            suggestion: format!("{} ।", last_non_comment_line.1),
            severity: LintSeverity::Warning,
            span: None,
        });
    }

    diagnostics
}

fn strip_line_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes
            && i + 1 < bytes.len()
            && ((bytes[i] == b'/' && bytes[i + 1] == b'/') || (bytes[i] == b'-' && bytes[i + 1] == b'-'))
        {
            // `--` and `//` both start a comment (Constitution §4).
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn strip_quoted_strings(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_quotes = false;
    for c in line.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
            out.push(' ');
        } else if !in_quotes {
            out.push(c);
        }
    }
    out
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
