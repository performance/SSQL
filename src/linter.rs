//! SSQL Style Linter (`--lint`)
//!
//! Style that the compiler accepts as written. What the compiler rejects
//! (ASCII digits, parentheses, a missing `।`) it reports itself, with the
//! place; the linter does not repeat it (internal issue 0013, G2).
//! - `LINT-003 (standard-spelling)`, a note: a word written with an anusvāra
//!   where the standard spelling has `म्` or a class nasal (`शीर्षकं` → <!-- lexicon-allow -->
//!   `शीर्षकम्`, `संख्या` → `सङ्ख्या`). The compiler reads both spellings the <!-- lexicon-allow -->
//!   same (internal issue 0002), so this is never a warning.
//! - `LINT-005 (unordered-limit)`, a warning: a query keeps a number of rows
//!   (`५ इति मित्या`) without ordering them (`… इति क्रमेण`), so which rows
//!   it keeps is up to the database and can change from run to run. A query
//!   inside `विद्यते` is exempt: it asks only whether a row exists.
//! - `LINT-006 (structure-word-name)`, a warning: a declared stem is a word
//!   for a part of a database (`स्तम्भ` column, `पङ्क्ति` row, `पटल` or
//!   `सारणी` table), alone or at the end of a compound. A name says what the
//!   data holds (`शीर्षकम्`, `मूल्यम्`). These words have senses of their
//!   own (a pillar, a line), so the compiler accepts them and this is only a
//!   warning (internal issue 0019).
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
    let mut diags = spelling_notes(source);
    diags.extend(unordered_limits(source));
    diags.extend(structure_word_names(source));
    diags.sort_by_key(|d| (d.line, d.span.map_or(0, |s| s.0)));
    diags
}

/// LINT-005: each query that keeps a number of rows without ordering them.
/// Source that does not parse gets none; the compiler reports it.
fn unordered_limits(source: &str) -> Vec<LintDiagnostic> {
    use crate::ssql_parser::{convert_vibhakti_tokens, Token};
    let Ok(lexer_tokens) = crate::lexer::tokenize(source) else { return vec![] };
    let spans: Vec<(usize, usize)> = lexer_tokens.iter().map(|t| (t.position, t.position + t.text.len())).collect();
    let Ok(mut annotator) = crate::annotator::Annotator::new() else { return vec![] };
    let Ok(enriched) = annotator.annotate(lexer_tokens, &crate::schema::Schema::default()) else { return vec![] };
    let tokens = convert_vibhakti_tokens(enriched);
    // The `मित्या` of each limit, in source order.
    let mityas: Vec<usize> = tokens.iter().enumerate().filter(|(_, t)| matches!(t, Token::Mitya)).map(|(i, _)| i).collect();
    if mityas.is_empty() {
        return vec![];
    }
    let Ok(ast) = crate::ssql_parser::parse(tokens) else { return vec![] };
    // Every limit in source order, and whether its query orders its rows.
    let mut limits: Vec<(bool, bool)> = Vec::new(); // (ordered, inside `विद्यते`)
    let statements: Vec<&crate::ast::Statement> = match &ast {
        crate::ast::AstNode::QueryBatch { statements, .. } => statements.iter().collect(),
        crate::ast::AstNode::Statement(s) => vec![s],
    };
    for stmt in statements {
        limits_in_statement(stmt, false, &mut limits);
    }
    if limits.len() != mityas.len() {
        // Every limit has its own `मित्या`; if the two disagree, the source
        // holds a form this walk does not know, and nothing is reported.
        return vec![];
    }
    limits
        .iter()
        .zip(&mityas)
        .filter(|((ordered, in_exists), _)| !ordered && !in_exists)
        .map(|(_, &i)| {
            // `<count> इति मित्या`: the count is the word before `इति`.
            let start = i.checked_sub(2).map_or(spans[i].0, |c| spans[c].0);
            let end = spans[i].1;
            let phrase = &source[start..end];
            LintDiagnostic {
                code: "LINT-005",
                line: source[..start].matches('\n').count() + 1,
                message: format!(
                    "`{}` keeps that many rows, and nothing orders them first, so which rows the database keeps can change from run to run. Order them before `मित्या` to keep the same rows every time.",
                    phrase
                ),
                suggestion: format!("<attribute> आरोहः इति क्रमेण {}", phrase),
                severity: LintSeverity::Warning,
                span: Some((start, end)),
            }
        })
        .collect()
}

fn limits_in_statement(stmt: &crate::ast::Statement, in_exists: bool, out: &mut Vec<(bool, bool)>) {
    use crate::ast::{DmlStatement, Statement};
    match stmt {
        Statement::Dql(dql) => limits_in_query(dql, in_exists, out),
        Statement::SetOp(set_op) => set_op.queries.iter().for_each(|q| limits_in_expression(q, in_exists, out)),
        Statement::VarDecl { value, .. } => limits_in_expression(value, in_exists, out),
        Statement::Explain(inner) => limits_in_statement(inner, in_exists, out),
        Statement::Dml(DmlStatement::InsertSelect { query, .. }) => limits_in_query(query, in_exists, out),
        _ => {}
    }
}

/// A query's parts in the order they are written: the source, the joins,
/// the conditions and grouping, the ordering and the limit, then the
/// select list.
fn limits_in_query(dql: &crate::ast::DqlStatement, in_exists: bool, out: &mut Vec<(bool, bool)>) {
    if let Some(derived) = &dql.source.derived {
        limits_in_query(derived, in_exists, out);
    }
    for join in &dql.joins {
        if let Some(c) = &join.condition {
            limits_in_expression(c, in_exists, out);
        }
    }
    if let Some(w) = &dql.where_clause {
        limits_in_expression(&w.condition, in_exists, out);
    }
    if let Some(g) = &dql.group_by {
        g.expressions.iter().for_each(|e| limits_in_expression(e, in_exists, out));
    }
    if let Some(h) = &dql.having {
        limits_in_expression(&h.condition, in_exists, out);
    }
    if dql.limit.is_some() {
        let ordered = dql.order_by.as_ref().is_some_and(|o| !o.items.is_empty());
        out.push((ordered, in_exists));
    }
    for col in &dql.select.columns {
        limits_in_expression(&col.expr, in_exists, out);
    }
}

fn limits_in_expression(expr: &crate::ast::Expression, in_exists: bool, out: &mut Vec<(bool, bool)>) {
    use crate::ast::Expression as E;
    let mut walk = |e: &E| limits_in_expression(e, in_exists, out);
    match expr {
        E::Subquery(dql) => limits_in_query(dql, in_exists, out),
        E::Exists { subquery, .. } => limits_in_query(subquery, true, out),
        E::SetOp(set_op) => set_op.queries.iter().for_each(walk),
        E::BinaryOp { left, right, .. } | E::LogicalOp { left, right, .. } | E::SanskritComparison { left, right, .. } => {
            walk(left);
            walk(right);
        }
        E::FieldAccess { object, .. } => walk(object),
        E::FunctionCall { args, .. } => args.iter().for_each(walk),
        E::Aggregate { expr, .. } | E::Cast { expr, .. } | E::NamedArg { value: expr, .. } => walk(expr),
        E::Between { expr, low, high, .. } => {
            walk(expr);
            walk(low);
            walk(high);
        }
        E::Case { cases } => {
            for arm in cases {
                if let Some(c) = &arm.condition {
                    walk(c);
                }
                walk(&arm.result);
            }
        }
        _ => {}
    }
}

/// Words for the parts of a database, each with the sense it has otherwise.
const STRUCTURE_WORDS: &[(&str, &str, &str)] = &[
    ("स्तम्भ", "column", "a pillar"),
    ("पङ्क्ति", "row", "a line or a row of things"),
    ("पटल", "table", "a layer or a screen"),
    ("सारणी", "table", "a channel or a list"),
];

/// The source's words with their byte offsets, leaving out comments and
/// quoted text.
fn words_with_offsets(source: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    let mut in_text = false;
    let mut chars = source.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if in_text {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => in_text = false,
                _ => {}
            }
            continue;
        }
        let ends_word = c.is_whitespace() || c == '"' || (c == '/' && chars.peek().is_some_and(|(_, n)| *n == '/'));
        if ends_word {
            if let Some(s) = start.take() {
                words.push((s, &source[s..i]));
            }
            if c == '"' {
                in_text = true;
            } else if c == '/' {
                // A comment runs to the end of the line.
                for (_, n) in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        words.push((s, &source[s..]));
    }
    words
}

/// LINT-006: a declared stem (`<stem> इति <gender>`) that is a word for a
/// part of a database.
fn structure_word_names(source: &str) -> Vec<LintDiagnostic> {
    const GENDERS: [&str; 3] = ["पुंलिङ्गम्", "स्त्रीलिङ्गम्", "नपुंसकलिङ्गम्"];
    let words = words_with_offsets(source);
    words
        .windows(3)
        .filter(|w| w[1].1 == "इति" && GENDERS.contains(&w[2].1))
        .filter_map(|w| {
            let (start, stem) = w[0];
            let (word, part, sense) = STRUCTURE_WORDS.iter().find(|(word, _, _)| stem.ends_with(word))?;
            Some(LintDiagnostic {
                code: "LINT-006",
                line: source[..start].matches('\n').count() + 1,
                message: format!(
                    "the stem `{}` is `{}`, a word for a {} of a database: a name says what the data holds, such as `शीर्षकम्` or `मूल्यम्`. If `{}` means {} here, keep it.",
                    stem, word, part, word, sense
                ),
                suggestion: "<a noun for what the data holds>".to_string(),
                severity: LintSeverity::Warning,
                span: Some((start, start + stem.len())),
            })
        })
        .collect()
}

/// LINT-003: words in a spelling other than the standard one (a note).
fn spelling_notes(source: &str) -> Vec<LintDiagnostic> {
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
        let src = "// संख्या in a comment\nपुस्तकेभ्यः शीर्षकं च मूल्यम् च \"संख्या\" इति आख्या आह्रियेतां ।"; // lexicon-allow
        let notes: Vec<_> = lint_ssql_source(src).into_iter().filter(|d| d.code == "LINT-003").collect();
        let words: Vec<&str> = notes.iter().map(|d| &src[d.span.unwrap().0..d.span.unwrap().1]).collect();
        assert_eq!(words, ["शीर्षकं", "आह्रियेतां"]); // lexicon-allow
        assert!(notes.iter().all(|d| d.severity == LintSeverity::Note && d.line == 2));
        assert_eq!(notes[0].suggestion, "शीर्षकम्");
    }

    fn unordered(src: &str) -> Vec<&str> {
        lint_ssql_source(src)
            .into_iter()
            .filter(|d| d.code == "LINT-005")
            .map(|d| {
                assert_eq!(d.severity, LintSeverity::Warning);
                let (a, b) = d.span.unwrap();
                &src[a..b]
            })
            .collect()
    }

    #[test]
    fn a_limit_without_an_order_is_a_warning() {
        assert_eq!(unordered("पुस्तकेभ्यः ५ इति मित्या शीर्षकम् आह्रियताम् ।"), ["५ इति मित्या"]);
        assert!(unordered("पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण ५ इति मित्या २ इति अपसारेण शीर्षकम् आह्रियताम् ।").is_empty());
    }

    #[test]
    fn a_named_query_and_a_subquery_are_checked_too() {
        let named = "प्रथमपुस्तकानि इति आख्या प्रथमपुस्तक इति नपुंसकलिङ्गम् बहुवचनम् पुस्तकेभ्यः ५ इति मित्या शीर्षकम् आह्रियताम् ।\nप्रथमपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।";
        assert_eq!(unordered(named), ["५ इति मित्या"]);
        // The outer query is ordered; the one in its condition is not.
        let nested = "पुस्तकेभ्यः लेखकसङ्ख्या यत् लेखकेभ्यः १ इति मित्या सङ्ख्या आह्रियताम् इति इत्यनया समा अस्ति इति नियमेन सङ्ख्या आरोहः इति क्रमेण ३ इति मित्या शीर्षकम् आह्रियताम् ।";
        assert_eq!(unordered(nested), ["१ इति मित्या"]);
    }

    #[test]
    fn a_limit_inside_vidyate_is_exempt() {
        // `विद्यते` asks only whether a row exists.
        assert!(unordered("पुस्तकेभ्यः यत् लेखकेभ्यः १ इति मित्या नाम आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।").is_empty());
    }

    fn structure_words(src: &str) -> Vec<&str> {
        lint_ssql_source(src)
            .into_iter()
            .filter(|d| d.code == "LINT-006")
            .map(|d| {
                assert_eq!(d.severity, LintSeverity::Warning);
                let (a, b) = d.span.unwrap();
                &src[a..b]
            })
            .collect()
    }

    #[test]
    fn a_stem_that_names_a_part_of_the_database_is_a_warning() {
        let schema = "विवरणानि इति पटलम् \"t\" इति आख्या विवरण इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र\n    स्तम्भः इति वाक्यम् \"c\" इति आख्या स्तम्भ इति पुंलिङ्गम् एकवचनम् च\n    मूल्यपङ्क्तिः इति वाक्यम् \"r\" इति आख्या मूल्यपङ्क्ति इति स्त्रीलिङ्गम् एकवचनम् च\n    मूल्यम् इति वास्तविकः \"p\" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च\n  इति पटलम् ।";
        assert_eq!(structure_words(schema), ["स्तम्भ", "मूल्यपङ्क्ति"]);
        let named = "स्तम्भाः इति आख्या स्तम्भ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।";
        assert_eq!(structure_words(named), ["स्तम्भ"]);
    }

    #[test]
    fn a_structure_word_in_text_or_a_comment_is_not_a_stem() {
        let src = "// स्तम्भ इति पुंलिङ्गम्\nपुस्तकेभ्यः शीर्षकम् \"स्तम्भ इति पुंलिङ्गम्\" इति आख्या शीर्षकम् आह्रियताम् ।";
        assert!(structure_words(src).is_empty());
    }

    #[test]
    fn a_comment_is_not_linted() {
        let src = "// 20 (old)\nपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।\n// the end";
        assert!(lint_ssql_source(src).is_empty(), "{:?}", lint_ssql_source(src));
    }
}
