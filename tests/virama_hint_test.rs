//! The missing-virāma hint (owner decision 2026-12-09, internal issue 0002):
//! when compiling fails, a word that would be an SSQL word with a final
//! virāma is named, with the word to write. The hint never decides whether a
//! source compiles, and a word that is not an SSQL word with a virāma either
//! (`पूरक`, `रेचक`) gets none.

use ssql_compiler::{compile_ssql_with_schema_source, SQLDialect};

const SCHEMA: &str = "
पुस्तकानि इति पटलम् \"books\" इति आख्या पुस्तक इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र
    प्राथमिकी क्रमिका सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    शीर्षकम् इति वाक्यम् \"title\" इति आख्या शीर्षक इति नपुंसकलिङ्गम् एकवचनम् च
    मूल्यम् इति वास्तविकः \"price\" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
  इति पटलम् ।
";

fn error(source: &str) -> String {
    match compile_ssql_with_schema_source(source, SCHEMA, SQLDialect::SQLite) {
        Ok(sql) => panic!("expected an error for {}, got {}", source, sql),
        Err(e) => format!("{:#}", e),
    }
}

fn hints(source: &str) -> Vec<String> {
    error(source)
        .lines()
        .filter(|l| l.starts_with("Hint:"))
        .map(str::to_string)
        .collect()
}

#[test]
fn a_word_that_needs_its_virama_is_named() {
    for (source, suggested) in [
        // a column form
        ("पुस्तकेभ्यः शीर्षकम आह्रियताम् ।", "शीर्षकम्"),
        // a verb
        ("पुस्तकेभ्यः शीर्षकम् आह्रियताम ।", "आह्रियताम्"),
        // a keyword
        ("पुस्तकेभ्यः मूल्यम् ५ इत्यस्मात अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", "इत्यस्मात्"),
        // a declared external value
        (
            "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।",
            "लक्ष्यम्",
        ),
    ] {
        let found = hints(source);
        assert_eq!(found.len(), 1, "{}: {:?}", source, found);
        assert!(found[0].contains(&format!("did you mean `{}`", suggested)), "{}", found[0]);
    }
}

#[test]
fn no_hint_where_the_virama_form_is_not_an_ssql_word() {
    // पूरक् and रेचक् are not words: nothing is "corrected".
    assert!(hints("पुस्तकेभ्यः पूरक आह्रियताम् ।").is_empty());
    assert!(hints("पुस्तकेभ्यः रेचक आह्रियताम् ।").is_empty());
}

#[test]
fn quoted_text_is_never_hinted() {
    let found = hints("पुस्तकेभ्यः शीर्षकम् \"शीर्षकम\" इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम ।");
    assert_eq!(found.len(), 1, "{:?}", found);
    assert!(found[0].contains("`आह्रियताम्`"));
}

#[test]
fn a_name_without_a_virama_is_judged_by_its_declaration() {
    // An alias that ends in अ gets no virama hint. Its declaration decides:
    // the nominative of `पूरक इति पुंलिङ्गम् एकवचनम्` is `पूरकः`.
    let source = "पुस्तकेभ्यः शीर्षकम् पूरक इति आख्या पूरक इति पुंलिङ्गम् एकवचनम् आह्रियताम् ।";
    assert!(hints(source).is_empty(), "{:?}", hints(source));
    let err = compile_ssql_with_schema_source(source, SCHEMA, SQLDialect::SQLite).unwrap_err().to_string();
    assert!(err.contains("पूरकः"), "{}", err);
}
