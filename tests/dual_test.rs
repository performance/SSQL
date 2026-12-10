//! The dual says exactly two. A table names a class of rows, however many it
//! holds, so it is declared and named in the plural; the plural does that even
//! for one (1.2.58 जात्याख्यायामेकस्मिन् बहुवचनमन्यतरस्याम्). Even a word whose
//! sense is a pair is plural here: `दम्पती` is one couple, a table of couples
//! `दम्पतयः`. A column holds one value per row, so it is singular. The dual
//! stays for what is two: two columns, a range's two bounds.

use ssql_compiler::{compile_ssql_with_schema_source, SQLDialect};

const SCHEMA: &str = r#"
दम्पतयः इति पटलम् "couples" इति आख्या दम्पति इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र
    प्राथमिकी सङ्ख्या इति पूर्णाङ्कः "id" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    मूल्यम् इति पूर्णाङ्कः "price" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
  इति पटलम् ।
पुस्तकानि इति पटलम् "books" इति आख्या पुस्तक इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र
    प्राथमिकी सङ्ख्या इति पूर्णाङ्कः "id" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    मूल्यम् इति पूर्णाङ्कः "price" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
  इति पटलम् ।
"#;

fn compile(ssql: &str) -> Result<String, String> {
    compile_ssql_with_schema_source(ssql, SCHEMA, SQLDialect::SQLite)
        .map(|sql| sql.split_whitespace().collect::<Vec<_>>().join(" "))
        .map_err(|e| format!("{:#}", e))
}

#[test]
fn a_table_is_never_declared_dual() {
    let schema = r#"
दम्पती इति पटलम् "couples" इति आख्या दम्पति इति पुंलिङ्गम् द्विवचनम् रच्यताम् यत्र
    प्राथमिकी सङ्ख्या इति पूर्णाङ्कः "id" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    मूल्यम् इति पूर्णाङ्कः "price" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
  इति पटलम् ।
"#;
    let error = format!("{:#}", compile_ssql_with_schema_source("दम्पतिभ्याम् मूल्यम् आह्रियताम् ।", schema, SQLDialect::SQLite).unwrap_err());
    assert!(error.contains("declared dual, but the dual says exactly two"), "{}", error);
    assert!(error.contains("`दम्पतयः … दम्पति इति पुंलिङ्गम् बहुवचनम्`"), "{}", error);
    // Declared in the source itself, as the command line compiles a file.
    let error = compile(&format!("{}\nदम्पतिभ्यः मूल्यम् आह्रियताम् ।", schema.replace("couples", "pairs"))).unwrap_err();
    assert!(error.contains("`दम्पतयः … दम्पति इति पुंलिङ्गम् बहुवचनम्`"), "{}", error);
}

#[test]
fn a_named_query_is_never_declared_dual() {
    let error = compile("मूल्ये इति आख्या मूल्य इति नपुंसकलिङ्गम् द्विवचनम् सञ्ज्ञा पुस्तकेभ्यः मूल्यम् आह्रियताम् । मूल्याभ्याम् मूल्यम् आह्रियताम् ।").unwrap_err();
    assert!(error.contains("declared dual, but the dual says exactly two"), "{}", error);
    assert!(error.contains("`मूल्यानि … मूल्य इति नपुंसकलिङ्गम् बहुवचनम्`"), "{}", error);
}

#[test]
fn a_table_of_pairs_is_plural_in_every_place() {
    let sql = compile("दम्पतिभ्यः मूल्यम् ५ इत्यस्मात् अधिकम् अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।").unwrap();
    assert!(sql.contains("SELECT t1.id FROM couples t1 WHERE t1.price > 5"), "{}", sql);
    // Qualified by its genitive singular, `दम्पतेः`.
    let sql = compile("दम्पतिभ्यः दम्पतेः मूल्यम् आह्रियताम् ।").unwrap();
    assert!(sql.contains("SELECT t1.price FROM couples t1"), "{}", sql);
    let sql = compile("पुस्तकेभ्यः दम्पतिभिः सह पुस्तकस्य सङ्ख्या दम्पतेः सङ्ख्या इत्यनया समा अस्ति इति मेलनेन दम्पतेः मूल्यम् आह्रियताम् ।").unwrap();
    assert!(sql.contains("JOIN couples t2 ON t1.id = t2.id"), "{}", sql);
    let sql = compile("दम्पतिषु सङ्ख्या १ इति च मूल्यम् २ इति च निवेश्येताम् ।").unwrap();
    assert!(sql.contains("INSERT INTO couples (id, price) VALUES (1, 2)"), "{}", sql);
    let sql = compile("दम्पतिषु सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन मूल्यम् १ इति परिवर्त्यताम् ।").unwrap();
    assert!(sql.contains("UPDATE couples SET price = 1 WHERE id > 5"), "{}", sql);
    let sql = compile("दम्पतिभ्यः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन निष्कास्यताम् ।").unwrap();
    assert!(sql.contains("DELETE FROM couples WHERE id > 5"), "{}", sql);
}

/// Each dual form is refused with the form its place takes.
#[test]
fn a_tables_dual_is_refused_with_the_word_for_its_place() {
    for (query, instead) in [
        ("दम्पतिभ्याम् मूल्यम् आह्रियताम् ।", "`दम्पतिभ्यः`"),
        ("दम्पतिभ्याम् दम्पतेः मूल्यम् आह्रियताम् ।", "`दम्पतिभ्यः`"),
        ("दम्पतिभ्यः दम्पत्योः मूल्यम् आह्रियताम् ।", "`दम्पतेः`"),
        ("पुस्तकेभ्यः दम्पतिभ्याम् सह पुस्तकस्य सङ्ख्या दम्पतेः सङ्ख्या इत्यनया समा अस्ति इति मेलनेन दम्पतेः मूल्यम् आह्रियताम् ।", "`दम्पतिभिः सह`"),
        ("दम्पत्योः सङ्ख्या १ इति च मूल्यम् २ इति च निवेश्येताम् ।", "`दम्पतिषु`"),
        ("दम्पत्योः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन मूल्यम् १ इति परिवर्त्यताम् ।", "`दम्पतिषु`"),
        ("दम्पतिभ्याम् सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन निष्कास्यताम् ।", "`दम्पतिभ्यः`"),
        // A named query's dual, likewise.
        ("प्रवाहाः इति आख्या प्रवाह इति पुंलिङ्गम् बहुवचनम् सञ्ज्ञा पुस्तकेभ्यः मूल्यम् आह्रियताम् । प्रवाहाभ्याम् मूल्यम् आह्रियताम् ।", "`प्रवाहेभ्यः`"),
    ] {
        let error = compile(query).unwrap_err();
        assert!(error.contains("and the dual says exactly two"), "{}: {}", query, error);
        assert!(error.contains(&format!("write {}", instead)), "{}: {}", query, error);
    }
}

/// The dual stays for what is two.
#[test]
fn the_dual_is_for_what_is_two() {
    let sql = compile("दम्पतिभ्यः सङ्ख्या च मूल्यम् च आह्रियेताम् ।").unwrap();
    assert!(sql.contains("SELECT t1.id, t1.price FROM couples t1"), "{}", sql);
    let sql = compile("दम्पतिभ्यः मूल्यम् २० च ५० च इत्यनयोः मध्ये अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।").unwrap();
    assert!(sql.contains("WHERE t1.price BETWEEN 20 AND 50"), "{}", sql);
}

#[test]
fn a_column_is_never_dual() {
    let schema = r#"
वस्तूनि इति पटलम् "items" इति आख्या वस्तु इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र
    मूल्ये इति पूर्णाङ्कः "prices" इति आख्या मूल्य इति नपुंसकलिङ्गम् द्विवचनम्
  इति पटलम् ।
"#;
    let error = compile_ssql_with_schema_source("वस्तुभ्यः सर्वम् आह्रियताम् ।", schema, SQLDialect::SQLite).unwrap_err();
    let error = format!("{:#}", error);
    assert!(error.contains("is declared dual"), "{}", error);
    // The error says what to declare instead, for this stem.
    assert!(error.contains("`मूल्यम् … मूल्य इति नपुंसकलिङ्गम् एकवचनम्`"), "{}", error);
    assert!(error.contains("`मूल्यसङ्ख्या … मूल्यसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम्`"), "{}", error);
    assert!(error.contains("a table of their own"), "{}", error);
}

#[test]
fn a_plural_column_of_an_an_stem_is_counted_without_its_final_n() {
    let schema = r#"
वस्तूनि इति पटलम् "items" इति आख्या वस्तु इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र
    नामानि इति वाक्यम् "names" इति आख्या नामन् इति नपुंसकलिङ्गम् बहुवचनम्
  इति पटलम् ।
"#;
    let error = compile_ssql_with_schema_source("वस्तुभ्यः सर्वम् आह्रियताम् ।", schema, SQLDialect::SQLite).unwrap_err();
    let error = format!("{:#}", error);
    assert!(error.contains("is declared plural"), "{}", error);
    assert!(error.contains("`नाम … नामन् इति नपुंसकलिङ्गम् एकवचनम्`"), "{}", error);
    assert!(error.contains("`नामसङ्ख्या …"), "{}", error);
}
