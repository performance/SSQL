//! Declaration agreement check.
//!
//! Every table, column and CTE declaration states its name together with an
//! explicit stem, gender and number (`पुस्तकानि इति पटलम् "books" इति आख्या
//! पुस्तक इति नपुंसकलिङ्गम् बहुवचनम्`). The declared name must be exactly the
//! nominative that the morphology engine produces for that stem, gender and
//! number; otherwise the declaration contradicts itself (a plural name declared
//! singular, a missing visarga, a stem typo, a wrong gender, …).

use crate::ast::{AstNode, DdlStatement, Statement};
use crate::lexer::tokenize;
use crate::annotator::{Annotator, TokenType};
use crate::morphology::MorphologyEngine;
use crate::schema::Schema;
use crate::ssql_parser::{convert_vibhakti_tokens, parse};
use crate::types::{Linga, Vachana, Vibhakti};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationKind {
    Table,
    Column,
    Cte,
}

#[derive(Debug, Clone)]
pub struct DeclarationFinding {
    pub kind: DeclarationKind,
    pub name: String,
    pub stem: String,
    pub gender: Linga,
    pub number: Vachana,
    pub problem: String,
}

struct Declaration {
    kind: DeclarationKind,
    name: String,
    stem: String,
    gender: Linga,
    number: Vachana,
}

fn gender_word(word: &str) -> Option<Linga> {
    match word {
        "पुंलिङ्गम्" => Some(Linga::Masculine),
        "स्त्रीलिङ्गम्" => Some(Linga::Feminine),
        "नपुंसकलिङ्गम्" => Some(Linga::Neuter),
        _ => None,
    }
}

fn number_word(word: &str) -> Option<Vachana> {
    match word {
        "एकवचनम्" => Some(Vachana::Eka),
        "द्विवचनम्" => Some(Vachana::Dvi),
        "बहुवचनम्" => Some(Vachana::Bahu),
        _ => None,
    }
}

/// Table and column declarations, read from the parsed DDL.
fn ddl_declarations(source: &str, out: &mut Vec<Declaration>) {
    let Ok(lexer_tokens) = tokenize(source) else { return };
    let Ok(mut annotator) = Annotator::new() else { return };
    let Ok(enriched) = annotator.annotate(lexer_tokens, &Schema::default()) else { return };
    let Ok(ast) = parse(convert_vibhakti_tokens(enriched)) else { return };
    let statements = match ast {
        AstNode::QueryBatch { statements, .. } => statements,
        AstNode::Statement(stmt) => vec![stmt],
    };
    for stmt in statements {
        // A pure function and its parameters, declared like a table and its
        // attributes.
        if let Statement::Ddl(DdlStatement::CreateUdf(udf)) = &stmt {
            out.push(Declaration {
                kind: DeclarationKind::Column,
                name: udf.name.text.clone(),
                stem: udf.decl.stem.clone(),
                gender: udf.decl.gender,
                number: udf.decl.number,
            });
            for param in &udf.params {
                out.push(Declaration {
                    kind: DeclarationKind::Column,
                    name: param.name.text.clone(),
                    stem: param.decl.stem.clone(),
                    gender: param.decl.gender,
                    number: param.decl.number,
                });
            }
            continue;
        }
        let Statement::Ddl(DdlStatement::Create(create)) = stmt else { continue };
        out.push(Declaration {
            kind: DeclarationKind::Table,
            name: create.name.text.clone(),
            stem: create.pratipadika.clone(),
            gender: create.gender,
            number: create.number,
        });
        for col in &create.columns {
            out.push(Declaration {
                kind: DeclarationKind::Column,
                name: col.name.text.clone(),
                stem: col.pratipadika.clone(),
                gender: col.gender,
                number: col.number,
            });
        }
    }
}

/// CTE declarations: `<name> इति आख्या <stem> इति <gender> <number>`, where the
/// name is an identifier (a physical binding would be a quoted string).
fn cte_declarations(source: &str, out: &mut Vec<Declaration>) {
    let Ok(tokens) = tokenize(source) else { return };
    for i in 2..tokens.len().saturating_sub(4) {
        if tokens[i].text != "आख्या" || tokens[i - 1].text != "इति" {
            continue;
        }
        if !matches!(tokens[i - 2].token_type, TokenType::Identifier) {
            continue;
        }
        // A pure function (`… शुद्धम् कार्यम् इति आख्या …`) and its
        // parameters (`… इति वास्तविकः इति आख्या …`) are checked from the
        // parsed declaration.
        if matches!(tokens[i - 2].text.as_str(), "कार्यम्" | "पूर्णाङ्कः" | "वाक्यम्" | "वास्तविकः" | "दिनाङ्कः" | "द्वैतम्") {
            continue;
        }
        if tokens[i + 2].text != "इति" {
            continue;
        }
        let (Some(gender), Some(number)) = (gender_word(&tokens[i + 3].text), number_word(&tokens[i + 4].text)) else {
            continue;
        };
        out.push(Declaration {
            kind: DeclarationKind::Cte,
            name: tokens[i - 2].text.clone(),
            stem: tokens[i + 1].text.clone(),
            gender,
            number,
        });
    }
}

/// A keyword where a declaration needs a name of its own (internal issue
/// 0008): the declared name, the word before the `इति` that leads to
/// `"sql" इति आख्या` (`<name> इति [constraints] <type> [constraints] "sql"
/// इति आख्या`, `<name> इति पटलम् "sql" …`) or before `इति आख्या`; or the stem
/// (`<stem> इति <gender>`).
/// The parser cannot read a keyword as a name and says only "Expected
/// Identifier", so this names the word. It is called only after parsing has
/// failed, so it never refuses a source that parses.
pub fn keyword_used_as_name(source: &str) -> Option<String> {
    let tokens = tokenize(source).ok()?;
    let text = |i: usize| tokens.get(i).map_or("", |t| t.text.as_str());
    let is_keyword = |i: usize| {
        tokens.get(i).map_or(false, |t| {
            !matches!(t.token_type, TokenType::Identifier) && t.text.chars().all(|c| ('\u{0900}'..='\u{0963}').contains(&c) || ('\u{0970}'..='\u{097F}').contains(&c))
        })
    };
    for i in 0..tokens.len() {
        if text(i + 1) != "इति" || !is_keyword(i) {
            continue;
        }
        // The declaration's physical name: the first quoted word after this
        // इति, with nothing between them but words (constraints, the type).
        let leads_to_sql_name = (i + 2..tokens.len())
            .take_while(|&k| text(k) != "इति" && text(k) != "च" && text(k) != "।")
            .any(|k| text(k).starts_with('"') && text(k + 1) == "इति" && text(k + 2) == "आख्या");
        let slot = if gender_word(text(i + 2)).is_some() {
            "a stem"
        } else if text(i + 2) == "आख्या" || leads_to_sql_name {
            "a declared name"
        } else {
            continue;
        };
        return Some(format!(
            "`{}` at byte offset {} is an SSQL word, so it cannot be {}; choose another word for this table or column",
            text(i),
            tokens[i].position,
            slot
        ));
    }
    None
}

/// Why a table or a named query (CTE) is declared plural, and what to declare
/// instead. A table names a collection of rows; the plural names the class
/// itself, which is one (1.2.58 जात्याख्यायामेकस्मिन् बहुवचनमन्यतरस्याम्),
/// so it holds however many rows there are, and it is the one number a
/// collection is read in (owner, 2026-12-10, internal issue 0011). A named
/// query that gives one value is the exception: it is singular, and the
/// validator checks that it gives one (`Validator::single_value_problem`). The singular is one row (the
/// genitive before a column, `पुस्तकस्य शीर्षकम्`); the dual says exactly two
/// (`ग्रन्थौ`, "the two books"; issue 0010). A word whose sense is a pair is no
/// exception: `दम्पती` is one couple, a table of couples `दम्पतयः`. Name a
/// collection by its rows (`उत्तमच्छात्राः`), not by a word for a container
/// (`उत्तमपटलम्`), whose plural would mean several tables.
fn linga_word(gender: Linga) -> &'static str {
    match gender {
        Linga::Masculine => "पुंलिङ्गम्",
        Linga::Feminine => "स्त्रीलिङ्गम्",
        Linga::Neuter => "नपुंसकलिङ्गम्",
    }
}

fn vachana_word(number: Vachana) -> &'static str {
    match number {
        Vachana::Eka => "एकवचनम्",
        Vachana::Dvi => "द्विवचनम्",
        Vachana::Bahu => "बहुवचनम्",
    }
}

pub fn collection_declaration_problem(stem: &str, gender: Linga, number: Vachana, morph: &mut MorphologyEngine) -> String {
    let gender_word = linga_word(gender);
    let instead = match morph
        .decline_with_gender(stem, gender, Vachana::Bahu)
        .ok()
        .and_then(|t| t.forms.get(&Vibhakti::Prathama).cloned())
    {
        Some(plural) => format!("`{} … {} इति {} बहुवचनम्`", plural, stem, gender_word),
        None => "`बहुवचनम्`".to_string(),
    };
    let why = if number == Vachana::Dvi {
        "declared dual, but the dual says exactly two, and a table or named query names a collection of rows, however many it holds"
    } else {
        "declared singular, but a table or named query names a collection of rows, however many it holds (its singular is one row)"
    };
    format!("{}; declare it plural, named by its rows (not by a word for a container, such as `पटलम्` or `सारः`): {}", why, instead)
}

/// Every (stem, gender) pair declared in `source`, for corpus-wide
/// consistency checks.
pub fn declared_stems(source: &str) -> Vec<(String, Linga)> {
    let mut decls = Vec::new();
    ddl_declarations(source, &mut decls);
    cte_declarations(source, &mut decls);
    decls.into_iter().map(|d| (d.stem, d.gender)).collect()
}

/// A word whose last letter is a consonant carrying its inherent अ (no vowel
/// sign, virama, visarga or anusvāra after it).
fn ends_in_inherent_a(word: &str) -> bool {
    word.chars().last().map_or(false, |c| ('\u{0915}'..='\u{0939}').contains(&c) || ('\u{0958}'..='\u{095F}').contains(&c))
}

fn is_devanagari_word(word: &str) -> bool {
    word.chars().all(|c| ('\u{0900}'..='\u{097F}').contains(&c))
}

/// Check every declaration in `source` and return the ones that contradict
/// themselves. An empty result means every declared name is the nominative of
/// its declared stem, gender and number.
pub fn check_declarations(source: &str) -> Vec<DeclarationFinding> {
    let mut decls = Vec::new();
    ddl_declarations(source, &mut decls);
    cte_declarations(source, &mut decls);

    let mut morph = match MorphologyEngine::new() {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };
    let mut findings = Vec::new();
    for d in decls {
        let mut push = |problem: String| {
            findings.push(DeclarationFinding {
                kind: d.kind.clone(),
                name: d.name.clone(),
                stem: d.stem.clone(),
                gender: d.gender,
                number: d.number,
                problem,
            })
        };
        if !is_devanagari_word(&d.name) || !is_devanagari_word(&d.stem) {
            push("name or stem contains non-Devanagari characters (use a compound, not `_`)".to_string());
            continue;
        }
        // A table is plural; a named query is plural, or singular when it
        // names one value (`मूल्यमाध्यम्`), which the validator checks.
        if (d.kind == DeclarationKind::Table && d.number != Vachana::Bahu)
            || (d.kind == DeclarationKind::Cte && d.number == Vachana::Dvi)
        {
            push(collection_declaration_problem(&d.stem, d.gender, d.number, &mut morph));
            continue;
        }
        // There are no feminine अ-stems; the morphology would quietly decline
        // `कक्ष इति स्त्रीलिङ्गम्` as कक्षा, so the stem is written as declined.
        if d.gender == Linga::Feminine && ends_in_inherent_a(&d.stem) {
            push(format!("a feminine stem does not end in अ; write `{}ा`", d.stem));
            continue;
        }
        match morph.decline_with_gender(&d.stem, d.gender, d.number) {
            Ok(table) => match table.forms.get(&Vibhakti::Prathama) {
                Some(nominative) if *nominative == d.name => {}
                Some(nominative) => {
                    let declared = format!("{} इति {} {}", d.stem, linga_word(d.gender), vachana_word(d.number));
                    // The gender whose nominative is the name written, if any.
                    let fits = [Linga::Masculine, Linga::Feminine, Linga::Neuter].into_iter().find(|&g| {
                        g != d.gender
                            && morph.decline_with_gender(&d.stem, g, d.number).ok()
                                .and_then(|t| t.forms.get(&Vibhakti::Prathama).cloned())
                                .is_some_and(|n| n == d.name)
                    });
                    push(match fits {
                        Some(g) => format!(
                            "the nominative of `{}` is `{}`; `{}` is {}: declare `{} इति {} {}`",
                            declared, nominative, d.name, linga_word(g), d.stem, linga_word(g), vachana_word(d.number)
                        ),
                        None => format!(
                            "the nominative of `{}` is `{}`: write `{}`, or declare the stem whose nominative is `{}`",
                            declared, nominative, nominative, d.name
                        ),
                    })
                }
                None => push(format!("morphology produced no nominative for stem `{}`", d.stem)),
            },
            Err(e) => push(format!("morphology cannot decline stem `{}`: {}", d.stem, e)),
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyword_as_a_name_is_named() {
        let column = "सूचीः इति पटलम् \"lists\" इति आख्या पुस्तक इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र \
             सूची इति वाक्यम् \"list\" इति आख्या सूची इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।";
        let found = keyword_used_as_name(column).unwrap();
        assert!(found.starts_with("`सूची` at byte offset"), "{}", found);
        assert!(found.contains("cannot be a declared name"), "{}", found);
        // With constraints after इति, and after the type.
        let constrained = "सूची इति अनिवार्या वाक्यम् \"list\" इति आख्या पुस्तक इति नपुंसकलिङ्गम् एकवचनम्";
        assert!(keyword_used_as_name(constrained).unwrap().contains("cannot be a declared name"));
        let after_type = "सूची इति पूर्णाङ्कः लेखकेषु बद्धा \"list\" इति आख्या पुस्तक इति नपुंसकलिङ्गम् एकवचनम्";
        assert!(keyword_used_as_name(after_type).unwrap().contains("cannot be a declared name"));
        // In the stem slot alone.
        let stem = "क्रमः इति आख्या सूची इति स्त्रीलिङ्गम् एकवचनम्";
        assert!(keyword_used_as_name(stem).unwrap().contains("cannot be a stem"));
        // A compound that contains a keyword is a name of its own.
        assert!(keyword_used_as_name("पुस्तकसूची इति वाक्यम् \"list\" इति आख्या पुस्तकसूची इति स्त्रीलिङ्गम् एकवचनम्").is_none());
    }

    #[test]
    fn feminine_stem_in_a_is_a_finding() {
        let findings = check_declarations(
            "कक्षाः इति पटलम् \"classes\" इति आख्या कक्ष इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र \
             सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।",
        );
        assert_eq!(findings.len(), 1, "{:?}", findings);
        assert!(findings[0].problem.contains("write `कक्षा`"), "{}", findings[0].problem);
    }
}
