//! Table-driven language-rules suite.
//!
//! Each case compiles a query against the real `university_bookstore` schema
//! through `compile_ssql_with_schema_source` (the same entry point the CLI,
//! WASM and Python bindings use) and asserts either the exact SQL fragment it
//! must produce or the error it must be rejected with. Accepted queries are
//! also prepared against an in-memory SQLite database built from the compiled
//! schema, so a query that "compiles" to invalid SQL fails here.

use rusqlite::Connection;
use ssql_compiler::{compile_ssql_with_schema_source, SQLDialect};

const SCHEMA: &str = include_str!("../examples/university_bookstore/SAMSQL/schema.सं");

enum Expect {
    /// Compiles, and the whitespace-normalised SQL contains this fragment.
    Compiles(&'static str),
    /// Rejected, and the error message contains this fragment.
    Rejects(&'static str),
}
use Expect::*;

struct Case {
    name: &'static str,
    ssql: &'static str,
    expect: Expect,
}

const CASES: &[Case] = &[
    // --- Projection verb agreement (number of projected columns) ---
    Case { name: "select_one_column_singular", ssql: "पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Compiles("SELECT t1.title FROM books t1") },
    Case { name: "select_two_columns_dual", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title, t1.price FROM books t1") },
    Case { name: "select_three_columns_plural", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च भाषा च आह्रियन्ताम् ।", expect: Compiles("SELECT t1.title, t1.price, t1.language FROM books t1") },
    Case { name: "select_three_columns_rejects_dual", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च भाषा च आह्रियेताम् ।", expect: Rejects("is dual [द्विवचनम्], but 3 columns are selected: the verb is the plural [बहुवचनम्] `आह्रियन्ताम्`") },
    Case { name: "select_requires_verb", ssql: "लेखकेभ्यः नाम ।", expect: Rejects("the statement has no verb: 1 column is selected, so it ends with the singular [एकवचनम्] `आह्रियताम्`") },
    Case { name: "select_requires_verb_dual", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च ।", expect: Rejects("2 columns are selected, so it ends with the dual [द्विवचनम्] `आह्रियेताम्`") },
    Case { name: "statement_requires_purnaviraama", ssql: "लेखकेभ्यः नाम आह्रियताम्", expect: Rejects("the last statement does not end with `।`") },
    Case { name: "select_all_is_singular", ssql: "पुस्तकेभ्यः सर्वम् आह्रियताम् ।", expect: Compiles("SELECT * FROM books t1") },
    Case { name: "select_all_rejects_plural", ssql: "पुस्तकेभ्यः सर्वम् आह्रियन्ताम् ।", expect: Rejects("is plural [बहुवचनम्], but 1 column is selected: the verb is the singular [एकवचनम्] `आह्रियताम्`") },
    // --- Comparisons (ablative standard of comparison, instrumental with सम) ---
    Case { name: "where_greater_than_ablative", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price > 20") },
    // --- BETWEEN: exactly two bounds ---
    Case { name: "between_two_bounds", ssql: "पुस्तकेभ्यः मूल्यम् २० च ५० च इत्यनयोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price BETWEEN 20 AND 50") },
    Case { name: "between_rejects_one_bound", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a range (`… मध्ये`) has two bounds, each with its own `च`, and the dual pronoun") },
    Case { name: "between_rejects_three_bounds", ssql: "पुस्तकेभ्यः मूल्यम् १० च २० च ३० च इत्यनयोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a range (`… मध्ये`) has two bounds, each with its own `च`, and the dual pronoun") },
    // --- A function has the gender of the noun naming it (खण्डः is masculine) ---
    Case { name: "substr_masculine_comparison", ssql: "पुस्तकेभ्यः शीर्षके १ स्थानात् आरभ्य ३ वर्णानाम् खण्डः \"क\" इत्यनेन समः अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE substr(t1.title, 1, 3) = 'क'") },
    // The pre-#56 postfix SUBSTR form is retired (final review).
    Case { name: "substr_postfix_form_retired", ssql: "पुस्तकेभ्यः शीर्षकस्य १ इत्यस्मात् ३ खण्डः आह्रियताम् ।", expect: Rejects("a part of a text is said in the locative") },
    Case { name: "substr_needs_a_start", ssql: "पुस्तकेभ्यः शीर्षकस्य खण्डः आह्रियताम् ।", expect: Rejects("takes 2 values but is given 1") },
    // --- Every value read once per group is grouped or aggregated: the group filter, CASE, a window, the order, a correlated subquery (second review B1) ---
    Case { name: "grouping_having_ungrouped", ssql: "पुस्तकेभ्यः भाषा इति समूहेन मूल्यम् १० इत्यस्मात् अधिकम् अस्ति इति समूहनियमेन भाषा आह्रियताम् ।", expect: Rejects("`मूल्यम्` is neither grouped") },
    Case { name: "grouping_case_ungrouped", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च वरणम् यस्मिन् मूल्यम् १० इत्यस्मात् अधिकम् अस्ति तस्मिन् १ अन्यस्मिन् ० च आह्रियेताम् ।", expect: Rejects("`मूल्यम्` is neither grouped") },
    Case { name: "grouping_window_ungrouped", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च श्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण च आह्रियेताम् ।", expect: Rejects("`मूल्यस्य` is neither grouped") },
    Case { name: "grouping_order_aggregate_beside_column", ssql: "पुस्तकेभ्यः मूल्यस्य योगः अवरोहः इति क्रमेण शीर्षकम् आह्रियताम् ।", expect: Rejects("`शीर्षकम्` is neither grouped") },
    Case { name: "grouping_having_without_grouping", ssql: "पुस्तकेभ्यः मूल्यस्य योगः १० इत्यस्मात् अधिकः अस्ति इति समूहनियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`शीर्षकम्` is neither grouped") },
    Case { name: "grouping_correlated_having_subquery", ssql: "पुस्तकेभ्यः भाषा इति समूहेन यत् लेखकेभ्यः लेखकस्य सङ्ख्या पुस्तकस्य लेखकसङ्ख्या इत्यनया समा अस्ति इति नियमेन नाम आह्रियताम् इति विद्यते इति समूहनियमेन भाषा आह्रियताम् ।", expect: Rejects("`लेखकसङ्ख्या` is neither grouped") },
    Case { name: "grouping_having_on_aggregate", ssql: "पुस्तकेभ्यः भाषा इति समूहेन मूल्यस्य योगः १० इत्यस्मात् अधिकः अस्ति इति समूहनियमेन भाषा आह्रियताम् ।", expect: Compiles("GROUP BY t1.language HAVING SUM(t1.price) > 10") },
    // --- An aggregate is computed per group: never in the row filter, a grouping key, a join, or another aggregate (second review B2) ---
    Case { name: "aggregate_in_row_filter", ssql: "पुस्तकेभ्यः मूल्यस्य योगः १० इत्यस्मात् अधिकः अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a condition on an aggregate is the group filter `… इति समूहनियमेन`") },
    Case { name: "aggregate_as_grouping_key", ssql: "पुस्तकेभ्यः मूल्यस्य योगः इति समूहेन पङ्क्तीनाम् गणना आह्रियताम् ।", expect: Rejects("an aggregate cannot be a grouping key") },
    Case { name: "aggregate_of_aggregate", ssql: "पुस्तकेभ्यः भाषा इति समूहेन यत् मूल्यस्य योगः इति इत्यस्य महत्तमम् आह्रियताम् ।", expect: Rejects("not of another aggregate") },
    Case { name: "aggregate_in_join", ssql: "पुस्तकेभ्यः लेखकैः सह मूल्यस्य योगः लेखकस्य सङ्ख्या इत्यनया समः अस्ति इति मेलनेन लेखकस्य नाम आह्रियताम् ।", expect: Rejects("an aggregate cannot be in a join condition") },
    // --- Distinct rows are ordered by what they hold ---
    Case { name: "distinct_order_unselected", ssql: "पुस्तकेभ्यः मूल्यम् अवरोहः इति क्रमेण पुनरुक्तिम् विना भाषा आह्रियताम् ।", expect: Rejects("`मूल्यम्` is not selected") },
    Case { name: "distinct_order_selected", ssql: "पुस्तकेभ्यः भाषा आरोहः इति क्रमेण पुनरुक्तिम् विना भाषा आह्रियताम् ।", expect: Compiles("SELECT DISTINCT t1.language FROM books t1 ORDER BY") },
    // --- Grouping and plain aggregates ---
    Case { name: "group_by_count", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च सङ्ख्यायाः गणना च आह्रियेताम् ।", expect: Compiles("SELECT t1.language, COUNT(t1.id) FROM books t1 GROUP BY t1.language") },
    Case { name: "group_by_two_columns", ssql: "पुस्तकेभ्यः भाषा च विधा च इति समूहेन भाषा च विधा च आह्रियेताम् ।", expect: Compiles("GROUP BY t1.language, t1.genre") },
    // --- AVG is माध्यम्; the non-Sanskrit सरासरी / औसत are rejected with a hint ---
    Case { name: "avg_maadhyam", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च मूल्यस्य माध्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.language, AVG(t1.price) FROM books t1 GROUP BY t1.language") },
    Case { name: "avg_maadhyam_windowed", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यस्य माध्यम् यत्र भाषायाः आधारेण विभाजनम् भाषामाध्यम् इति आख्या भाषामाध्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("AVG(t1.price) OVER (PARTITION BY t1.language) AS भाषामाध्यम्") },
    Case { name: "avg_rejects_sarasari", ssql: "पुस्तकेभ्यः मूल्यस्य सरासरी आह्रियताम् ।", expect: Rejects("is not Sanskrit: `सरासरी` is Marathi/Hindi") }, // lexicon-allow
    Case { name: "avg_rejects_ausata", ssql: "पुस्तकेभ्यः मूल्यस्य औसतम् आह्रियताम् ।", expect: Rejects("Use `माध्यम्`") }, // lexicon-allow
    // --- Arithmetic grouping survives into SQL ---
    Case { name: "arith_group_right", ssql: "पुस्तकेभ्यः मूल्यम् च यत् २ च ५ च इत्यनयोः योगः इति च इत्यनयोः गुणनम् आह्रियताम् ।", expect: Compiles("SELECT t1.price * (2 + 5) FROM books t1") },
    Case { name: "arith_group_left", ssql: "पुस्तकेभ्यः यत् मूल्यम् च २ च इत्यनयोः योगः इति च ५ च इत्यनयोः गुणनम् आह्रियताम् ।", expect: Compiles("SELECT (t1.price + 2) * 5 FROM books t1") },
    Case { name: "arith_group_subtraction", ssql: "पुस्तकेभ्यः यत् मूल्यतः १० विशोध्य अवशिष्टम् इति च २ च इत्यनयोः गुणनम् आह्रियताम् ।", expect: Compiles("SELECT (t1.price - 10) * 2 FROM books t1") },
    Case { name: "arith_no_needless_parens", ssql: "पुस्तकेभ्यः यत् मूल्यम् च २ च इत्यनयोः गुणनम् इति च ५ च इत्यनयोः योगः आह्रियताम् ।", expect: Compiles("SELECT t1.price * 2 + 5 FROM books t1") },
    // --- Window functions: genitive + आधारेण / अनुसारम्, bare form, single इति ---
    Case { name: "window_rank_bare_genitive", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र भाषायाः आधारेण विभाजनम् मूल्यस्य अनुसारम् अवरोहक्रमेण मूल्यश्रेणी इति आख्या मूल्यश्रेणी इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("RANK() OVER (PARTITION BY t1.language ORDER BY t1.price DESC NULLS LAST) AS मूल्यश्रेणी") },
    Case { name: "window_sum_bare_genitive", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यस्य योगः यत्र भाषायाः आधारेण विभाजनम् भाषायोगः इति आख्या भाषायोग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("SUM(t1.price) OVER (PARTITION BY t1.language) AS भाषायोगः") },
    Case { name: "window_count_is_count", ssql: "पुस्तकेभ्यः शीर्षकम् च सङ्ख्यायाः गणना यत्र भाषायाः आधारेण विभाजनम् भाषागणना इति आख्या भाषागणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("COUNT(t1.id) OVER (PARTITION BY t1.language) AS भाषागणना") },
    Case { name: "window_partition_list", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र भाषायाः च विधायाः च आधारेण विभाजनम् मूल्यस्य अनुसारम् अवरोहक्रमेण मूल्यश्रेणी इति आख्या मूल्यश्रेणी इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("RANK() OVER (PARTITION BY t1.language, t1.genre ORDER BY t1.price DESC NULLS LAST)") },
    Case { name: "window_order_list", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र मूल्यस्य च सङ्ख्यायाः च अनुसारम् अवरोहक्रमेण क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("RANK() OVER (ORDER BY t1.price DESC NULLS LAST, t1.id DESC NULLS LAST) AS क्रमः") },
    Case { name: "window_function_needs_window", ssql: "पुस्तकेभ्यः शीर्षकम् च पूर्वपङ्क्तेः मूल्यम् पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("is computed over a window, given after it with `यत्र`") },
    // --- Windows: genitive keys, explicit direction, LAG/LEAD and NTILE words (expert review F6, approved NTILE forms) ---
    Case { name: "window_alias_kramah_survives", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("RANK() OVER (ORDER BY t1.price DESC NULLS LAST) AS क्रमः") },
    Case { name: "window_key_must_be_genitive", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र भाषा आधारेण विभाजनम् मूल्यस्य अनुसारम् अवरोहक्रमेण क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("take the genitive") },
    Case { name: "window_order_needs_direction", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र मूल्यस्य अनुसारम् क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("a window's ordering names its direction") },
    Case { name: "window_legacy_iti_kramah_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यस्य योगः यत्र मूल्यम् इति क्रमः योगफलम् इति आख्या योगफल इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("expected, after `यत्र`, the window's partition (`भाषायाः आधारेण विभाजनम्`), its ordering (`मूल्यस्य अनुसारम् आरोहक्रमेण`) or its frame") },
    Case { name: "lag_is_purvapankteh", ssql: "पुस्तकेभ्यः शीर्षकम् च पूर्वपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("LAG(t1.price) OVER (ORDER BY t1.price ASC NULLS LAST) AS पूर्वमूल्यम्") },
    Case { name: "lead_is_anantarapankteh", ssql: "पुस्तकेभ्यः शीर्षकम् च अनन्तरपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण अनन्तरमूल्यम् इति आख्या अनन्तरमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("LEAD(t1.price) OVER (ORDER BY t1.price ASC NULLS LAST) AS अनन्तरमूल्यम्") },
    Case { name: "legacy_pashchat_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् च यत् मूल्यम् पश्चात् इति यत्र मूल्यस्य अनुसारम् आरोहक्रमेण पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("पूर्वपङ्क्तेः") },
    Case { name: "ntile_quartile", ssql: "पुस्तकेभ्यः शीर्षकम् च चतुर्थांशाङ्कः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण चतुर्थांशः इति आख्या चतुर्थांश इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("NTILE(4) OVER (ORDER BY t1.price ASC NULLS LAST)") },
    Case { name: "ntile_n_parts", ssql: "पुस्तकेभ्यः शीर्षकम् च ५ भागेषु भागाङ्कः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण भागः इति आख्या भाग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("NTILE(5) OVER (ORDER BY t1.price ASC NULLS LAST)") },
    Case { name: "ntile_two_parts_dual", ssql: "पुस्तकेभ्यः शीर्षकम् च २ भागयोः भागाङ्कः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण भागः इति आख्या भाग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("NTILE(2) OVER") },
    Case { name: "ntile_two_parts_needs_dual", ssql: "पुस्तकेभ्यः शीर्षकम् च २ भागेषु भागाङ्कः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण भागः इति आख्या भाग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("two parts take the dual: `२ भागयोः`; `भागेषु` is for three or more") },
    Case { name: "legacy_uttamachaturthamsha_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् च उत्तमचतुर्थांशः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण भागः इति आख्या भाग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("चतुर्थांशाङ्कः") },
    Case { name: "vibhaga_is_an_ordinary_word_again", ssql: "विभागाः इति पटलम् \"departments\" इति आख्या विभाग इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Compiles("CREATE TABLE departments") },
    Case { name: "rank_needs_window", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("found `क्रमः` where one of `इति` or `यत्र` was expected") },
    Case { name: "window_rejects_compound_partition", ssql: "पुस्तकेभ्यः शीर्षकम् च श्रेणी यत्र भाषाधारेण विभाजनम् मूल्यानुसारम् अवरोहक्रमेण मूल्यश्रेणी इति आख्या मूल्यश्रेणी इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("expected, after `यत्र`, the window's partition (`भाषायाः आधारेण विभाजनम्`), its ordering (`मूल्यस्य अनुसारम् आरोहक्रमेण`) or its frame") },
    // --- CASE (वरणम् यस्मिन् … तस्मिन् … अन्यस्मिन्) ---
    Case { name: "case_bare_single_iti", ssql: "पुस्तकेभ्यः शीर्षकम् च वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति तस्मिन् \"Budget\" अन्यस्मिन् \"Premium\" वर्गः इति आख्या वर्ग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("CASE WHEN t1.price < 20 THEN 'Budget' ELSE 'Premium' END AS वर्गः") },
    Case { name: "case_then_next_column", ssql: "पुस्तकेभ्यः वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति तस्मिन् १ अन्यस्मिन् ० च शीर्षकम् च आह्रियेताम् ।", expect: Compiles("SELECT CASE WHEN t1.price < 20 THEN 1 ELSE 0 END, t1.title FROM books t1") },
    Case { name: "case_grouped_then_aggregated", ssql: "पुस्तकेभ्यः यत् वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति तस्मिन् १ अन्यस्मिन् ० इति इत्यस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(CASE WHEN t1.price < 20 THEN 1 ELSE 0 END) FROM books t1") },
    // --- Boolean grouping with यत् … इति ---
    Case { name: "boolean_group_yat_iti", ssql: "पुस्तकेभ्यः यत् भाषा \"संस्कृतम्\" इत्यनया समा अस्ति वा भाषा \"पालि\" इत्यनया समा अस्ति वा इति च मूल्यम् २० इत्यस्मात् अधिकम् अस्ति च इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE ((t1.language = 'संस्कृतम्' OR t1.language = 'पालि') AND t1.price > 20)") },
    // --- One meaning in every dialect ---
    Case { name: "real_type_is_double", ssql: "मानानि इति पटलम् \"measures\" इति आख्या मान इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र मूल्यम् इति वास्तविकः \"v\" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् इति पटलम् ।", expect: Compiles("v REAL") },
    Case { name: "order_by_nulls_last", ssql: "पुस्तकेभ्यः पुस्तकस्य मूल्यम् अवरोहः इति क्रमेण शीर्षकम् आह्रियताम् ।", expect: Compiles("ORDER BY t1.price DESC NULLS LAST") },
    Case { name: "weekday_number", ssql: "समीक्षाभ्यः समीक्षायाः समीक्षादिनाङ्कस्य वारः समीक्षावारः इति आख्या समीक्षावार इति पुंलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("CAST(strftime('%w', t1.review_date) AS INTEGER) AS समीक्षावारः") },
    // A date part is a number on both dialects: SQLite's strftime text
    // compared with a number was always the greater (`'2023' > 2099`).
    Case { name: "date_part_compares_as_number", ssql: "समीक्षाभ्यः समीक्षायाः समीक्षादिनाङ्कस्य वर्षम् २०९९ इत्यस्मात् अधिकम् अस्ति इति नियमेन मूल्याङ्कनम् आह्रियताम् ।", expect: Compiles("WHERE CAST(strftime('%Y', t1.review_date) AS INTEGER) > 2099") },
    Case { name: "mod_is_real_remainder", ssql: "पुस्तकेभ्यः मूल्यस्य २ इत्यनेन शेषः आह्रियताम् ।", expect: Compiles("mod(t1.price, 2)") },
    // --- Functions: built in, declared, or pure UDF - never an unknown word ---
    Case { name: "unknown_function_rejected", ssql: "लेखकेभ्यः लेखकस्य नाम्नः दीर्घता आह्रियताम् ।", expect: Rejects("`दीर्घता` is not a function") },
    Case { name: "pure_udf_call", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः शीर्षकम् च मूल्यस्य द्विगुणितम् द्विगुणितमूल्यम् इति आख्या द्विगुणितमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("((t1.price) * 2) AS द्विगुणितमूल्यम्") },
    Case { name: "function_binding_is_retired", ssql: "घातः इति क्रिया \"POWER\" इति आख्या रच्यताम् । पुस्तकेभ्यः मूल्यस्य २ इत्यनेन घातः आह्रियताम् ।", expect: Rejects("a function is not bound to a SQL name") },
    Case { name: "builtin_function_by_its_own_name", ssql: "पुस्तकेभ्यः मूल्यस्य २ इत्यनेन घातः आह्रियताम् ।", expect: Compiles("power(t1.price, 2)") },
    // UPPER/LOWER name the letters (वर्ण); दीर्घ/लघु alone is vowel length.
    Case { name: "upper_names_the_letters", ssql: "पुस्तकेभ्यः शीर्षकस्य महावर्णरूपम् आह्रियताम् ।", expect: Compiles("upper(t1.title)") },
    Case { name: "lower_names_the_letters", ssql: "पुस्तकेभ्यः शीर्षकस्य लघुवर्णरूपम् आह्रियताम् ।", expect: Compiles("lower(t1.title)") },
    Case { name: "upper_old_name_retired", ssql: "पुस्तकेभ्यः शीर्षकस्य दीर्घरूपम् आह्रियताम् ।", expect: Rejects("the function is `महावर्णरूपम्`") },
    Case { name: "lower_old_name_retired", ssql: "पुस्तकेभ्यः शीर्षकस्य लघुरूपम् आह्रियताम् ।", expect: Rejects("the function is `लघुवर्णरूपम्`") },
    // --- Formerly playground-only, now core grammar ---
    Case { name: "invisible_format_chars", ssql: "\u{FEFF}पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।\u{200D}", expect: Compiles("SELECT t1.title FROM books t1") },
    Case { name: "comment_double_slash", ssql: "// टिप्पणी\nपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Compiles("SELECT t1.title FROM books t1") },
    Case { name: "comment_double_dash_refused", ssql: "-- टिप्पणी\nपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("a comment is `//`") },
    Case { name: "comment_block_refused", ssql: "/* टिप्पणी */ पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("a comment is `//`") },
    Case { name: "latin_digit_inside_a_word", ssql: "पुस्तकेभ्यः शीर्षकम् शीर्षक1 इति आख्या आह्रियताम् ।", expect: Rejects("contains a Latin digit") },
    Case { name: "devanagari_numeral_inside_a_word", ssql: "पुस्तकेभ्यः शीर्षकम् शीर्षकः१ इति आख्या आह्रियताम् ।", expect: Rejects("a name holds no numerals") },
    // Kinds of value (internal issues 0020, 0030).
    Case { name: "text_compared_with_number", ssql: "पुस्तकेभ्यः भाषा २० इत्यस्याः अधिका अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is text and `२०` is a number: a comparison is between values of one kind") },
    Case { name: "number_compared_with_text", ssql: "पुस्तकेभ्यः मूल्यम् \"20\" इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is a number and `\"20\"` is text") },
    Case { name: "date_compared_with_number", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः २०२३ इत्यस्मात् अधिकः अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।", expect: Rejects("is a date and `२०२३` is a number") },
    Case { name: "date_constant_day_first", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः \"15-06-2023\" इत्यस्मात् अधिकः अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।", expect: Rejects("a date is written year-month-day: `\"2023-06-15\"`") },
    Case { name: "date_constant_not_a_day", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः \"2023-02-30\" इत्यस्मात् अधिकः अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।", expect: Rejects("a date is written year-month-day, as") },
    Case { name: "date_constant_year_first", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः \"2023-06-15\" इत्यस्मात् अधिकः अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।", expect: Compiles("t1.sale_date > '2023-06-15'") },
    Case { name: "arithmetic_on_text", ssql: "पुस्तकेभ्यः शीर्षकम् च २ च इत्यनयोः योगः आह्रियताम् ।", expect: Rejects("is text: arithmetic is of numbers") },
    Case { name: "pattern_on_a_number", ssql: "पुस्तकेभ्यः मूल्यम् \"1%\" इत्यनेन सदृशम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is a number: `सदृश-` matches a pattern in text") },
    Case { name: "insert_text_into_a_number", ssql: "पुस्तकेषु अङ्कः \"978-0-00-000000-1\" इति च शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् \"त्रिंशत्\" इति च निवेश्यन्ताम् ।", expect: Rejects("holds a number and `\"त्रिंशत्\"` is text: the value written to a column is of the column's kind") },
    Case { name: "update_text_into_a_number", ssql: "पुस्तकेषु भाषा \"Sanskrit\" इत्यनया समा अस्ति इति नियमेन मूल्यम् \"पञ्चविंशतिः\" इति परिवर्त्यताम् ।", expect: Rejects("the value written to a column is of the column's kind") },
    Case { name: "union_of_text_and_number", ssql: "ग्राहकेभ्यः सदस्यतास्तरः आह्रियताम् च वस्तुसूचीभ्यः भण्डारः आह्रियताम् च इत्यनयोः सङ्गमः आह्रियताम् ।", expect: Rejects("column 1 of the queries a set operation combines is text in the first and a number in this one") },
    // Silent mistakes found by the 2026-12-17 study (internal issues 0025-0033).
    Case { name: "range_bounds_reversed", ssql: "पुस्तकेभ्यः मूल्यम् ३० च १० च इत्यनयोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("runs from the larger bound to the smaller, so it holds no value: a range names its smaller bound first, `१० च ३० च इत्यनयोः मध्ये`") },
    Case { name: "range_bounds_in_order", ssql: "पुस्तकेभ्यः मूल्यम् १० च ३० च इत्यनयोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("BETWEEN 10 AND 30") },
    // The slip may be the column: the message names the columns that agree with the adjective as written (0024).
    Case { name: "adjective_names_the_columns_it_agrees_with", ssql: "वस्तुसूचीभ्यः विक्रयणवस्तुभिः सह वस्तुसूच्याः पुस्तकसङ्ख्या विक्रयणवस्तुनः पुस्तकसङ्ख्या इत्यनया समा अस्ति इति मेलनेन विक्रयणवस्तुनः परिमाणम् ५ इत्यस्मात् न्यूनः अस्ति इति नियमेन वस्तुसूच्याः पुस्तकसङ्ख्या आह्रियताम् ।", expect: Rejects("write `न्यूनम्`. If another column was meant, this one agrees with `न्यूनः`: `वस्तुसूच्याः भण्डारः`") },
    Case { name: "pattern_compared_with_equals", ssql: "पुस्तकेभ्यः शीर्षकम् \"The%\" इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("holds `%`, which stands for any text in a pattern") },
    Case { name: "outer_join_undone_by_the_rule", ssql: "पुस्तकेभ्यः समीक्षाभिः सह समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति वाममेलनेन समीक्षायाः मूल्याङ्कनम् ४ इत्यस्मात् न्यूनम् नास्ति इति नियमेन पुस्तकस्य शीर्षकम् च समीक्षायाः मूल्याङ्कनम् च आह्रियेताम् ।", expect: Rejects("which a row left unmatched by the `वाममेलनेन` lacks, so the rule keeps only matched rows") },
    Case { name: "outer_join_test_in_its_rule", ssql: "पुस्तकेभ्यः समीक्षाभिः सह समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति च समीक्षायाः मूल्याङ्कनम् ४ इत्यस्मात् न्यूनम् नास्ति च इति वाममेलनेन पुस्तकस्य शीर्षकम् च समीक्षायाः मूल्याङ्कनम् च आह्रियेताम् ।", expect: Compiles("LEFT JOIN reviews t2 ON (t2.book_id = t1.id AND t2.rating >= 4)") },
    Case { name: "outer_join_emptiness_test", ssql: "पुस्तकेभ्यः समीक्षाभिः सह समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति वाममेलनेन समीक्षायाः मूल्याङ्कनम् रिक्तम् अस्ति इति नियमेन पुस्तकस्य शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t2.rating IS NULL") },
    Case { name: "quotient_is_exact", ssql: "विक्रयणवस्तुभ्यः परिमाणम् २ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("CAST(t1.quantity AS REAL) / 2") },
    Case { name: "denied_word_condition", ssql: "पुस्तकेभ्यः शर्तः आह्रियताम् ।", expect: Rejects("शर्त") },
    Case { name: "distinct_feminine", ssql: "पुस्तकेभ्यः विशिष्टायाः भाषायाः गणना आह्रियताम् ।", expect: Compiles("COUNT(DISTINCT t1.language)") },
    Case { name: "distinct_neuter", ssql: "पुस्तकेभ्यः विशिष्टस्य मूल्यस्य गणना आह्रियताम् ।", expect: Compiles("COUNT(DISTINCT t1.price)") },
    Case { name: "distinct_rejects_wrong_gender", ssql: "पुस्तकेभ्यः विशिष्टस्य भाषायाः गणना आह्रियताम् ।", expect: Rejects("must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `विशिष्टायाः`") },
    Case { name: "union_all", ssql: "ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सर्वसङ्गमः आह्रियताम् ।", expect: Compiles("SELECT t1.name FROM customers t1 UNION ALL SELECT t2.name FROM authors t2") },
    Case { name: "row_number", ssql: "पुस्तकेभ्यः शीर्षकम् च पङ्क्तिसङ्ख्या यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण क्रमाङ्कः इति आख्या क्रमाङ्क इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("ROW_NUMBER() OVER (ORDER BY t1.price DESC NULLS LAST) AS क्रमाङ्कः") },
    Case { name: "dense_rank", ssql: "पुस्तकेभ्यः शीर्षकम् च सघनश्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण सघनक्रमः इति आख्या सघनक्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("DENSE_RANK() OVER (ORDER BY t1.price DESC NULLS LAST) AS सघनक्रमः") },
    // --- EXISTS: यत् <query> इति [न] विद्यते ---
    Case { name: "not_exists_correlated", ssql: "पुस्तकेभ्यः यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति नियमेन सर्वम् आह्रियताम् इति न विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE NOT EXISTS (SELECT * FROM sale_items t2 WHERE t2.book_id = t1.id)") },
    Case { name: "exists_correlated", ssql: "पुस्तकेभ्यः यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति नियमेन सर्वम् आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE EXISTS (SELECT * FROM sale_items t2 WHERE t2.book_id = t1.id)") },
    Case { name: "exists_uncorrelated", ssql: "पुस्तकेभ्यः यत् आपणेभ्यः सर्वम् आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE EXISTS (SELECT * FROM stores t2)") },
    Case { name: "exists_needs_subquery", ssql: "पुस्तकेभ्यः मूल्यम् विद्यते चेत् शीर्षकम् आह्रियताम् ।", expect: Rejects("`विद्यते` (EXISTS) is said of a subquery") },
    // --- Derived tables: यत् <query> इति आश्रित्य ---
    Case { name: "derived_table", ssql: "यत् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् इति आश्रित्य मूल्यम् २० इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WITH derived_1 AS ( SELECT t1.title, t1.price FROM books t1 ) SELECT t2.title FROM derived_1 t2 WHERE t2.price > 20;") },
    Case { name: "derived_table_grouped_alias", ssql: "यत् पुस्तकेभ्यः भाषा इति समूहेन भाषा च मूल्यस्य माध्यम् भाषामाध्यम् इति आख्या भाषामाध्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् इति आश्रित्य भाषामाध्यम् २० इत्यस्मात् अधिकम् अस्ति इति नियमेन भाषा आह्रियताम् ।", expect: Compiles("SELECT t2.language FROM derived_1 t2 WHERE t2.भाषामाध्यम् > 20;") },
    Case { name: "derived_table_nested", ssql: "यत् यत् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् इति आश्रित्य शीर्षकम् च मूल्यम् च आह्रियेताम् इति आश्रित्य शीर्षकम् आह्रियताम् ।", expect: Compiles("derived_2 AS ( SELECT t2.title, t2.price FROM derived_1 t2 ) SELECT t3.title FROM derived_2 t3;") },
    // --- यत् … इति subqueries may contain their own इति ---
    Case { name: "subquery_with_inner_where", ssql: "पुस्तकेभ्यः यत् आपणेभ्यः नाम \"x\" इत्यनेन समम् अस्ति इति नियमेन सर्वम् आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE EXISTS (SELECT * FROM stores t2 WHERE t2.name = 'x')") },
    Case { name: "subquery_with_inner_group_by", ssql: "पुस्तकेभ्यः यत् पुस्तकेभ्यः भाषा इति समूहेन भाषा आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE EXISTS (SELECT t2.language FROM books t2 GROUP BY t2.language)") },
    // A query used as a value gives one value (internal issue 0011): a
    // grouped query gives a row per group, which SQLite answered with the
    // first row and PostgreSQL refused at run time.
    Case { name: "subquery_value_grouped_rejected", ssql: "पुस्तकेभ्यः मूल्यम् यत् पुस्तकेभ्यः भाषा इति समूहेन मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a query used as a value must give one value, but this one is grouped") },
    Case { name: "subquery_value_rows_rejected", ssql: "पुस्तकेभ्यः मूल्यम् यत् पुस्तकेभ्यः मूल्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("gives a row for each row it reads") },
    Case { name: "subquery_value_aggregate", ssql: "पुस्तकेभ्यः मूल्यम् यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("t1.price > (SELECT AVG(t2.price) FROM books t2)") },
    // Inside a subquery, the enclosing row is named with its genitive; a
    // bare name is the subquery's own (internal issue 0021, rule A+).
    Case { name: "outer_row_named_alone", ssql: "पुस्तकेभ्यः लेखकसङ्ख्या यत् लेखकेभ्यः नाम \"K%\" इत्यनेन सदृशम् अस्ति इति नियमेन लेखकसङ्ख्या आह्रियताम् इति इत्यासु अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is a column of `पुस्तक`, which the enclosing query reads; this subquery reads `लेखक`. A subquery names the enclosing query's row with its genitive: `पुस्तकस्य लेखकसङ्ख्या`") },
    Case { name: "outer_row_named_with_its_genitive", ssql: "पुस्तकेभ्यः यत् लेखकेभ्यः लेखकस्य सङ्ख्या पुस्तकस्य लेखकसङ्ख्या इत्यनया समा अस्ति इति नियमेन सर्वम् आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("EXISTS (SELECT * FROM authors t2 WHERE t2.id = t1.author_id)") },
    Case { name: "outer_row_of_the_same_table", ssql: "पुस्तकेभ्यः मूल्यम् यत् पुस्तकेभ्यः भाषा पुस्तकस्य भाषा इत्यनया समा अस्ति इति नियमेन मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("could name a row of `पुस्तक` in this subquery or in the enclosing query, since both read `पुस्तक`") },
    Case { name: "outer_row_of_the_same_table_named", ssql: "ग्रन्थाः इति आख्या ग्रन्थ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च भाषा च मूल्यम् च आह्रियन्ताम् । ग्रन्थेभ्यः मूल्यम् यत् पुस्तकेभ्यः भाषा ग्रन्थस्य भाषा इत्यनया समा अस्ति इति नियमेन मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t2.price > (SELECT AVG(t3.price) FROM books t3 WHERE t3.language = t2.language)") },
    // A subquery reads the table it names, also under a named query made from it.
    Case { name: "subquery_reads_its_own_table_under_a_named_query", ssql: "सस्तानि इति आख्या सस्त इति नपुंसकलिङ्गम् बहुवचनम् पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति इति नियमेन शीर्षकम् च मूल्यम् च आह्रियेताम् । सस्तेभ्यः मूल्यम् यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t2.price > (SELECT AVG(t3.price) FROM books t3)") },
    // Slips whose parse error pointed elsewhere (internal issue 0023).
    Case { name: "list_item_without_cha", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् भाषा च आह्रियन्ताम् ।", expect: Rejects("`मूल्यम्` and `भाषा` at byte offset 85 follow each other with nothing between them: every item of a `च` list takes its own `च`, the last one too: `मूल्यम् च भाषा च`") },
    Case { name: "join_without_its_rule", ssql: "पुस्तकेभ्यः लेखकैः सह पुस्तकस्य शीर्षकम् च लेखकस्य नाम च आह्रियेताम् ।", expect: Rejects("the join with `लेखकैः` at byte offset 34 states how its rows meet, and ends with its join word") },
    Case { name: "two_tables_to_read_from", ssql: "पुस्तकेभ्यः लेखकेभ्यः पुस्तकस्य शीर्षकम् च लेखकस्य नाम च आह्रियेताम् ।", expect: Rejects("both name a table to read from, and a sentence reads from one table: join the second with `लेखकैः सह … इति मेलनेन`") },
    Case { name: "empty_compared_with_a_pronoun", ssql: "विक्रयणेभ्यः विक्रयाधिकारिसङ्ख्या रिक्ता इत्यनया समा अस्ति इति नियमेन सङ्ख्या आह्रियताम् ।", expect: Rejects("an empty value is said with `रिक्त-`, agreeing with the attribute, and `अस्ति` or `नास्ति`: `विक्रयाधिकारिसङ्ख्या रिक्ता अस्ति`") },
    Case { name: "misplaced_group_one_message", ssql: "पुस्तकेभ्यः भाषा \"Sanskrit\" इत्यनया समा अस्ति वा यत् भाषा \"Hindi\" इत्यनया समा अस्ति वा मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति च इति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a list mixes `च` (and) with `वा` (or)") },
    // A join that repeats each source row: its sum counts them again (0026, rule F).
    Case { name: "fan_out_sum_refused", ssql: "विक्रयणेभ्यः विक्रयणवस्तुभिः सह विक्रयणवस्तुनः विक्रयणसङ्ख्या विक्रयणस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन विक्रयणस्य सकलमूल्यस्य योगः आह्रियताम् ।", expect: Rejects("`विक्रयणस्य सकलमूल्यस्य योगः` at byte offset 337 counts each row of `विक्रयण` once for every row of `विक्रयणवस्तु` joined to it") },
    Case { name: "fan_out_largest_kept", ssql: "विक्रयणेभ्यः विक्रयणवस्तुभिः सह विक्रयणवस्तुनः विक्रयणसङ्ख्या विक्रयणस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन विक्रयणस्य सकलमूल्यस्य महत्तमम् आह्रियताम् ।", expect: Compiles("SELECT MAX(t1.total_amount)") },
    Case { name: "fan_out_joined_side_summed", ssql: "विक्रयणेभ्यः विक्रयणवस्तुभिः सह विक्रयणवस्तुनः विक्रयणसङ्ख्या विक्रयणस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन विक्रयणवस्तुनः परिमाणस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(t2.quantity)") },
    Case { name: "lookup_join_sum_kept", ssql: "विक्रयणवस्तुभ्यः पुस्तकैः सह विक्रयणवस्तुनः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन पुस्तकस्य मूल्यस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(t2.price)") },
    // A join key compared with an attribute that names another table (0032, rule K).
    Case { name: "join_key_of_another_table", ssql: "पुस्तकेभ्यः लेखकैः सह पुस्तकस्य प्रकाशकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन पुस्तकस्य शीर्षकम् च लेखकस्य नाम च आह्रियेताम् ।", expect: Rejects("`पुस्तकस्य प्रकाशकसङ्ख्या` at byte offset 88 names a `प्रकाशक`, and is compared with `लेखकस्य सङ्ख्या`, the key of `लेखक`") },
    // A plural ablative is never a genitive, so it cannot qualify a column.
    Case { name: "plural_ablative_is_not_a_qualifier", ssql: "पुस्तकेभ्यः आपणेभ्यः नाम आह्रियताम् ।", expect: Rejects("a column's table is named in the genitive singular (`आपणस्य नाम`); the plural ablative names only the table read from") },
    // --- DELETE: filtered, or explicitly everything ---
    Case { name: "delete_filtered", ssql: "ग्राहकेभ्यः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन निष्कास्यताम् ।", expect: Compiles("DELETE FROM customers WHERE id > 5;") },
    Case { name: "delete_everything_explicit", ssql: "ग्राहकेभ्यः सर्वम् निष्कास्यताम् ।", expect: Compiles("DELETE FROM customers;") },
    Case { name: "delete_needs_filter_or_sarvam", ssql: "ग्राहकेभ्यः निष्कास्यताम् ।", expect: Rejects("a DELETE names the rows it removes") },
    // --- One list, one connective: mixing च and वा needs a यत् … इति group ---
    Case { name: "mixed_connectives_rejected", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति च भाषा \"संस्कृतम्\" इत्यनया समा अस्ति वा भाषा \"पालि\" इत्यनया समा अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a list mixes `च` (and) with `वा` (or)") },
    Case { name: "grouped_or_inside_and", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति च यत् भाषा \"संस्कृतम्\" इत्यनया समा अस्ति वा भाषा \"पालि\" इत्यनया समा अस्ति वा इति च इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE (t1.price > 20 AND (t1.language = 'संस्कृतम्' OR t1.language = 'पालि'))") },
    // A group around a one-connective list is redundant (expert review Q7);
    // around a select list it used to compile to `title AND price`.
    Case { name: "redundant_group_select_list", ssql: "पुस्तकेभ्यः यत् शीर्षकम् च मूल्यम् च इति आह्रियताम् ।", expect: Rejects("group around a च-list is needed only as an item of a वा-list") },
    Case { name: "redundant_group_whole_filter", ssql: "पुस्तकेभ्यः यत् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति वा भाषा \"पालि\" इत्यनया समा अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("group around a वा-list is needed only as an item of a च-list") },
    // A group that changes nothing is an error (approved decision
    // "Grouping"); one around an embedded statement is always kept.
    Case { name: "redundant_group_single_column", ssql: "पुस्तकेभ्यः यत् मूल्यम् इति आह्रियताम् ।", expect: Rejects("group changes nothing") },
    Case { name: "redundant_group_sum_item", ssql: "पुस्तकेभ्यः यत् मूल्यम् च २ च इत्यनयोः योगः इति आह्रियताम् ।", expect: Rejects("group changes nothing") },
    Case { name: "redundant_group_product_aggregated", ssql: "पुस्तकेभ्यः यत् मूल्यम् च २ च इत्यनयोः गुणनम् इति इत्यस्य योगः आह्रियताम् ।", expect: Rejects("group changes nothing") },
    Case { name: "redundant_group_having", ssql: "पुस्तकेभ्यः भाषा इति समूहेन यत् मूल्यस्य योगः १० इत्यस्मात् अधिकः अस्ति इति इति समूहनियमेन भाषा आह्रियताम् ।", expect: Rejects("group changes nothing") },
    Case { name: "redundant_group_limit", ssql: "पुस्तकेभ्यः यत् ५ इति इति मित्या शीर्षकम् आह्रियताम् ।", expect: Rejects("group changes nothing") },
    Case { name: "needed_group_sum_operand", ssql: "पुस्तकेभ्यः प्रकाशनवर्षम् च यत् मूल्यम् च २ च ३ च इत्येषाम् योगः इति च आह्रियेताम् ।", expect: Compiles("SELECT t1.publication_year, t1.price + 2 + 3 FROM books t1") },
    // A second group around a subquery that has its own turned INSERT…SELECT
    // into VALUES ((SELECT …)).
    Case { name: "doubled_group_around_subquery", ssql: "प्रकाशकेषु नाम यत् यत् लेखकेभ्यः नाम आह्रियताम् इति इति निवेश्यताम् ।", expect: Rejects("already has its `यत् … इति`") },
    // DISTINCT is said of an aggregate's values; elsewhere it was dropped.
    Case { name: "distinct_aggregate_kept", ssql: "पुस्तकेभ्यः विशिष्टायाः भाषायाः गणना आह्रियताम् ।", expect: Compiles("COUNT(DISTINCT t1.language)") },
    Case { name: "distinct_window_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् च विशिष्टायाः भाषायाः गणना यत्र विधायाः आधारेण विभाजनम् भाषागणना इति आख्या भाषागणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("not of a windowed aggregate") },
    Case { name: "distinct_row_count_rejected", ssql: "पुस्तकेभ्यः विशिष्टानाम् पङ्क्तीनाम् गणना आह्रियताम् ।", expect: Rejects("`विशिष्ट-` (DISTINCT) is said of an aggregate's values") },
    Case { name: "distinct_function_rejected", ssql: "पुस्तकेभ्यः विशिष्टायाः भाषायाः दैर्घ्यम् आह्रियताम् ।", expect: Rejects("not of a function or date part") },
    // Built-ins said of a column, by their inflected names.
    Case { name: "trim_of_column", ssql: "पुस्तकेभ्यः शीर्षकस्य मार्जनम् आह्रियताम् ।", expect: Compiles("SELECT trim(t1.title) FROM books t1") },
    Case { name: "random_alone", ssql: "पुस्तकेभ्यः यादृच्छिकः आह्रियताम् ।", expect: Compiles("random()") },
    // Pronoun number: an IN list by its count of values, arithmetic by its operands.
    Case { name: "in_list_three_values_dual_rejected", ssql: "पुस्तकेभ्यः मूल्यम् १ च २ च ३ च इत्यनयोः अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("the list has 3 values, so its pronoun is the locative `इत्येषु`") },
    Case { name: "two_operands_plural_rejected", ssql: "पुस्तकेभ्यः मूल्यम् च ५० च इत्येषाम् योगः आह्रियताम् ।", expect: Rejects("two operands take the dual pronoun `इत्यनयोः`") },
    // The object of a gerund is accusative (a masculine column shows it).
    Case { name: "division_object_accusative", ssql: "वस्तुसूचीभ्यः भण्डारम् २ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.quantity AS REAL) / 2 FROM inventory t1") },
    Case { name: "division_object_nominative_rejected", ssql: "वस्तुसूचीभ्यः भण्डारः २ विभज्य लब्धम् आह्रियताम् ।", expect: Rejects("write `भण्डारम्`, not `भण्डारः`") },
    // A date part has its noun's gender: मासः is masculine.
    Case { name: "date_part_agreement", ssql: "समीक्षाभ्यः समीक्षायाः समीक्षादिनाङ्कस्य मासः ९ इत्यनेन समम् अस्ति इति नियमेन मूल्याङ्कनम् आह्रियताम् ।", expect: Rejects("Grammar error") },
    // SQL no database accepts is a compile error (final review, parser).
    Case { name: "window_in_filter_rejected", ssql: "पुस्तकेभ्यः श्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण ३ इत्यस्याः न्यूना अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("cannot be used in them") },
    Case { name: "in_subquery_two_columns_rejected", ssql: "पुस्तकेभ्यः सङ्ख्या यत् विक्रयणवस्तुभ्यः पुस्तकसङ्ख्या च परिमाणम् च आह्रियेताम् इति इत्यासु अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("gives one column; this one gives 2") },
    Case { name: "update_same_column_twice_rejected", ssql: "पुस्तकेषु सर्वत्र मूल्यम् १ इति च मूल्यम् २ इति च परिवर्त्येताम् ।", expect: Rejects("`मूल्यम्` is changed twice") },
    Case { name: "insert_same_column_twice_rejected", ssql: "पुस्तकेषु शीर्षकम् \"क\" इति च शीर्षकम् \"ख\" इति च निवेश्येताम् ।", expect: Rejects("`शीर्षकम्` is inserted twice") },
    // LIMIT and OFFSET each take `इति`, and either may be an external value
    // (owner decision 2026-12-07).
    Case { name: "limit_offset_with_iti", ssql: "पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण ५ इति मित्या २ इति अपसारेण शीर्षकम् आह्रियताम् ।", expect: Compiles("LIMIT 5 OFFSET 2") },
    Case { name: "offset_without_iti_rejected", ssql: "पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण ५ इति मित्या २ अपसारेण शीर्षकम् आह्रियताम् ।", expect: Rejects("an OFFSET is given as a LIMIT is, with `इति`") },
    Case { name: "limit_offset_external_values", ssql: "पृष्ठपरिमाणम् इति बाह्या सञ्ज्ञा । पृष्ठारम्भः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण पृष्ठपरिमाणम् इति मित्या पृष्ठारम्भः इति अपसारेण शीर्षकम् आह्रियताम् ।", expect: Compiles("LIMIT ?1 OFFSET ?2;") },
    Case { name: "limit_column_rejected", ssql: "पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण शीर्षकम् इति मित्या शीर्षकम् आह्रियताम् ।", expect: Rejects("takes a whole number of rows, or an external value") },
    Case { name: "limit_fraction_rejected", ssql: "पुस्तकेभ्यः २.५ इति मित्या शीर्षकम् आह्रियताम् ।", expect: Rejects("takes a whole number of rows") },
    Case { name: "set_op_branch_limit_rejected", ssql: "ग्राहकेभ्यः नाम आरोहः इति क्रमेण २ इति मित्या नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सङ्गमः आह्रियताम् ।", expect: Rejects("cannot be ordered or limited on its own") },
    Case { name: "frame_reversed_rejected", ssql: "विक्रयणेभ्यः सकलमूल्यम् च सकलमूल्यस्य योगः यत्र विक्रयणदिनाङ्कस्य अनुसारम् आरोहक्रमेण पङ्क्तयः २ अनुवर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम् चलयोगः इति आख्या चलयोग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("starts after it ends") },
    Case { name: "cte_belongs_to_one_statement", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभेभ्यः शीर्षकम् आह्रियताम् । सुलभेभ्यः पङ्क्तीनाम् गणना आह्रियताम् ।", expect: Rejects("declare it again here") },
    Case { name: "two_primary_keys_rejected", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च प्राथमिकः अङ्कः इति पूर्णाङ्कः \"k\" इति आख्या अङ्क इति पुंलिङ्गम् एकवचनम् च इति पटलम् ।", expect: Rejects("is a second primary key (`प्राथमिक`): a table has one") },
    Case { name: "ungrouped_column_rejected", ssql: "पुस्तकेभ्यः भाषा इति समूहेन शीर्षकम् च मूल्यस्य योगः च आह्रियेताम् ।", expect: Rejects("`शीर्षकम्` is neither grouped") },
    Case { name: "grouped_column_kept", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च मूल्यस्य योगः च आह्रियेताम् ।", expect: Compiles("SELECT t1.language, SUM(t1.price) FROM books t1 GROUP BY t1.language") },
    // A compound operand of a subtraction or division is named by its result
    // noun in the slot's case (expert review, grouped operands).
    Case { name: "sum_as_minuend", ssql: "पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः योगात् १ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price + 2 - 1 FROM books t1") },
    Case { name: "sum_as_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् मूल्यम् च २ च इत्यनयोः योगम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - (t1.price + 2) FROM books t1") },
    Case { name: "subtrahend_list", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षम् च १ च विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - t1.publication_year - 1 FROM books t1") },
    Case { name: "subtraction_chain", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षम् विशोध्य अवशिष्टात् १ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - t1.publication_year - 1 FROM books t1") },
    Case { name: "sum_as_dividend", ssql: "पुस्तकेभ्यः मूल्यम् च प्रकाशनवर्षम् च इत्यनयोः योगम् २ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST((t1.price + t1.publication_year) AS REAL) / 2 FROM books t1") },
    Case { name: "sum_as_divisor", ssql: "पुस्तकेभ्यः मूल्यम् प्रकाशनवर्षम् च १ च इत्यनयोः योगेन विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.price AS REAL) / (t1.publication_year + 1) FROM books t1") },
    Case { name: "remainder_as_dividend", ssql: "पुस्तकेभ्यः मूल्यात् ५ विशोध्य अवशिष्टम् २ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST((t1.price - 5) AS REAL) / 2 FROM books t1") },
    Case { name: "division_chain", ssql: "पुस्तकेभ्यः मूल्यम् २ विभज्य लब्धम् ३ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.price AS REAL) / 2 / 3 FROM books t1") },
    Case { name: "subtrahend_list_needs_last_cha", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षम् च १ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("add `च` after `१`") },
    // A column is read in its declared (singular) number; the genitive
    // plural is its aggregate's argument (expert review, final).
    Case { name: "aggregate_of_genitive_plural", ssql: "पुस्तकेभ्यः मूल्यानाम् योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(t1.price) FROM books t1") },
    Case { name: "column_in_plural_rejected", ssql: "पुस्तकेभ्यः मूल्यानि आह्रियताम् ।", expect: Rejects("मूल्यानि") },
    Case { name: "plural_column_declaration_rejected", ssql: "लेखाः इति पटलम् \"posts\" इति आख्या लेख इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च दृष्टयः इति पूर्णाङ्कः \"views\" इति आख्या दृष्टि इति स्त्रीलिङ्गम् बहुवचनम् च इति पटलम् ।", expect: Rejects("is declared plural") },
    // A view's columns are its query's, so a later statement reads them.
    Case { name: "view_is_queryable", ssql: "भाषागणनाः इति दृश्यम् \"language_counts\" इति आख्या भाषागणना इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत् पुस्तकेभ्यः भाषा इति समूहेन भाषा च पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् । इति दृश्यम् । भाषागणनाभ्यः पुस्तकगणना आह्रियताम् ।", expect: Compiles("SELECT t2.पुस्तकगणना FROM language_counts t2") },
    // UPDATE empties a column with the adjective that agrees with it.
    Case { name: "update_sets_null", ssql: "पुस्तकेषु सङ्ख्या १ इत्यनया समा अस्ति इति नियमेन विधा रिक्ता इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET genre = NULL WHERE id = 1;") },
    Case { name: "update_null_agreement", ssql: "पुस्तकेषु सर्वत्र विधा रिक्तम् इति परिवर्त्यताम् ।", expect: Rejects("the emptied column `विधा` takes `रिक्ता`") },
    // A required or key column always holds a value; an UPDATE or DELETE reads only its own table (second review B3, B5).
    // A CTE's alias column agrees in its own gender (`पुस्तकगणना` feminine), not always neuter (second review B4).
    Case { name: "cte_alias_feminine_agrees", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः भाषा इति समूहेन भाषा च पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् । सुलभेभ्यः पुस्तकगणना २ इत्यस्याः अधिका अस्ति इति नियमेन भाषा आह्रियताम् ।", expect: Compiles("WHERE t2.पुस्तकगणना > 2") },
    Case { name: "cte_alias_feminine_rejects_neuter", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः भाषा इति समूहेन भाषा च पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् । सुलभेभ्यः पुस्तकगणना २ इत्यस्मात् अधिकम् अस्ति इति नियमेन भाषा आह्रियताम् ।", expect: Rejects("write `अधिका`") },
    Case { name: "update_null_required_column", ssql: "पुस्तकेषु सर्वत्र शीर्षकम् रिक्तम् इति परिवर्त्यताम् ।", expect: Rejects("is declared required (`अनिवार्य`)") },
    Case { name: "update_null_key_column", ssql: "पुस्तकेषु सर्वत्र सङ्ख्या रिक्ता इति परिवर्त्यताम् ।", expect: Rejects("is declared required (`अनिवार्य`) or a key") },
    Case { name: "update_value_of_other_table", ssql: "पुस्तकेषु सर्वत्र मूल्यम् भण्डारः इति परिवर्त्यताम् ।", expect: Rejects("is a column of `वस्तुसूची`, which this statement does not read (it reads `पुस्तक`)") },
    Case { name: "update_filter_on_other_table", ssql: "पुस्तकेषु भण्डारः ५ इत्यस्मात् अधिकः अस्ति इति नियमेन मूल्यम् ५ इति परिवर्त्यताम् ।", expect: Rejects("is a column of `वस्तुसूची`, which this statement does not read") },
    Case { name: "delete_filter_on_other_table", ssql: "पुस्तकेभ्यः भण्डारः ५ इत्यस्मात् अधिकः अस्ति इति नियमेन निष्कास्यताम् ।", expect: Rejects("is a column of `वस्तुसूची`, which this statement does not read") },
    // A CTE's columns are those it selects; another table's is an error.
    Case { name: "cte_unselected_column_rejected", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभेभ्यः मूल्यम् आह्रियताम् ।", expect: Rejects("is a column of `पुस्तक`, which this statement does not read (it reads `सुलभ`)") },
    Case { name: "cte_qualified_unselected_column_rejected", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभेभ्यः सुलभस्य मूल्यम् आह्रियताम् ।", expect: Rejects("is not a column of `सुलभ`; it is a column of `पुस्तक`") },
    Case { name: "quotient_as_minuend", ssql: "पुस्तकेभ्यः मूल्यम् २ विभज्य लब्धात् ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.price AS REAL) / 2 - 5 FROM books t1") },
    Case { name: "remainder_as_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् यत् प्रकाशनवर्षात् १ विशोध्य अवशिष्टम् इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - (t1.publication_year - 1) FROM books t1") },
    // `इतीमम्` and `इतीमाम्` are gone: what has an accusative of its own takes it,
    // so only `इतीदम्` remains, and a group around anything else is redundant.
    Case { name: "grouped_subtrahend_only_itidam", ssql: "पुस्तकेभ्यः मूल्यात् यत् प्रकाशनवर्षात् १ विशोध्य अवशिष्टम् इति इतीमम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`इतीमम्`") },
    Case { name: "grouped_column_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् प्रकाशनवर्षम् इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("group is redundant") },
    Case { name: "grouped_number_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् १ इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("group is redundant") },
    Case { name: "grouped_sum_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् मूल्यम् च २ च इत्यनयोः योगः इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`योगम्`") },
    Case { name: "grouped_product_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् मूल्यम् च २ च इत्यनयोः गुणनम् इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`गुणनम्`") },
    Case { name: "grouped_quotient_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् मूल्यम् २ विभज्य लब्धम् इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`लब्धम्`") },
    Case { name: "grouped_aggregate_subtrahend_redundant", ssql: "पुस्तकेभ्यः मूल्यात् यत् मूल्यस्य योगः इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`मूल्यस्य योगम्`") },
    Case { name: "subquery_as_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - (") },
    // The ablative singular is spelled like the genitive outside the a-stems.
    Case { name: "feminine_ablative_minuend", ssql: "पुस्तकेभ्यः सङ्ख्यायाः ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.id - 5 FROM books t1") },
    Case { name: "qualified_feminine_ablative_minuend", ssql: "पुस्तकेभ्यः पुस्तकस्य सङ्ख्यायाः ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.id - 5 FROM books t1") },
    Case { name: "a_stem_genitive_is_no_minuend", ssql: "पुस्तकेभ्यः मूल्यस्य ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("what is subtracted from is in the ablative") },
    // A result noun has its genitive, as the operand of an aggregate or function.
    Case { name: "remainder_genitive_of_aggregate", ssql: "पुस्तकेभ्यः मूल्यात् १ विशोध्य अवशिष्टस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(t1.price - 1) FROM books t1") },
    Case { name: "sum_genitive_of_aggregate", ssql: "पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः योगस्य माध्यम् आह्रियताम् ।", expect: Compiles("AVG(t1.price + 2)") },
    Case { name: "product_genitive_of_aggregate", ssql: "पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः गुणनस्य योगः आह्रियताम् ।", expect: Compiles("SUM(t1.price * 2)") },
    Case { name: "quotient_genitive_of_aggregate", ssql: "पुस्तकेभ्यः मूल्यम् २ विभज्य लब्धस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(CAST(t1.price AS REAL) / 2) FROM books t1") },
    Case { name: "quotient_genitive_of_function", ssql: "पुस्तकेभ्यः मूल्यम् २ विभज्य लब्धस्य निरपेक्षमानम् आह्रियताम् ।", expect: Compiles("SELECT abs(CAST(t1.price AS REAL) / 2) FROM books t1") },
    Case { name: "genitive_result_takes_no_pronoun", ssql: "पुस्तकेभ्यः मूल्यात् १ विशोध्य अवशिष्टस्य इत्यस्य योगः आह्रियताम् ।", expect: Rejects("a result in the genitive is an aggregate's argument as it stands, with no pronoun") },
    Case { name: "nominative_result_keeps_pronoun", ssql: "पुस्तकेभ्यः मूल्यात् १ विशोध्य अवशिष्टम् इत्यस्य योगः आह्रियताम् ।", expect: Compiles("SELECT SUM(t1.price - 1) FROM books t1") },
    // An aggregate is an operand by its noun's case, with or without a window.
    Case { name: "aggregates_as_minuend_and_subtrahend", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च मूल्यस्य महत्तमात् मूल्यस्य लघुतमम् विशोध्य अवशिष्टम् च आह्रियेताम् ।", expect: Compiles("MAX(t1.price) - MIN(t1.price)") },
    Case { name: "aggregates_as_dividend_and_divisor", ssql: "पुस्तकेभ्यः मूल्यस्य योगम् पङ्क्तीनाम् गणनया विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(SUM(t1.price) AS REAL) / COUNT(*) FROM books t1") },
    Case { name: "count_distinct_as_divisor", ssql: "पुस्तकेभ्यः मूल्यस्य योगम् विशिष्टायाः भाषायाः गणनया विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("COUNT(DISTINCT t1.language)") },
    Case { name: "count_as_minuend", ssql: "पुस्तकेभ्यः पङ्क्तीनाम् गणनायाः १ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("COUNT(*) - 1") },
    Case { name: "windowed_aggregate_as_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् मूल्यस्य माध्यम् यत्र भाषायाः आधारेण विभाजनम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("t1.price - AVG(t1.price) OVER (PARTITION BY t1.language)") },
    Case { name: "aggregate_subtrahend_in_a_filter_rejected", ssql: "पुस्तकेभ्यः मूल्यात् मूल्यस्य माध्यम् विशोध्य अवशिष्टम् १ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("Grammar error: an aggregate is computed per group, after the row filter (`… इति नियमेन`) has run, so it cannot be in it; a condition on an aggregate is the group filter `… इति समूहनियमेन`") },
    Case { name: "quotient_as_divisor", ssql: "पुस्तकेभ्यः मूल्यम् प्रकाशनवर्षम् २ विभज्य लब्धेन विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.price AS REAL) / (CAST(t1.publication_year AS REAL) / 2) FROM books t1") },
    // A function's further operand is an instrumental agreeing with the first.
    Case { name: "function_operand_pronoun_gender", ssql: "पुस्तकेभ्यः मूल्यस्य २ इत्यनया पूर्णलब्धिः आह्रियताम् ।", expect: Rejects("`इत्यनया` must agree with the column, which is neuter singular [नपुंसकलिङ्गम्, एकवचनम्]: write `इत्यनेन`") },
    Case { name: "function_operand_feminine", ssql: "पुस्तकेभ्यः सङ्ख्यायाः ३ इत्यनया शेषः आह्रियताम् ।", expect: Compiles("mod(t1.id, 3)") },
    Case { name: "function_operand_feminine_needs_inaya", ssql: "पुस्तकेभ्यः सङ्ख्यायाः ३ इत्यनेन शेषः आह्रियताम् ।", expect: Rejects("`इत्यनेन` must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `इत्यनया`") },
    Case { name: "function_operand_not_genitive", ssql: "पुस्तकेभ्यः सङ्ख्यायाः ३ इत्यस्य शेषः आह्रियताम् ।", expect: Rejects("further operand is in the instrumental") },
    Case { name: "function_operand_needs_a_case", ssql: "पुस्तकेभ्यः मूल्यस्य २ शेषः आह्रियताम् ।", expect: Rejects("further operand is in the instrumental") },
    Case { name: "function_operand_column_instrumental", ssql: "पुस्तकेभ्यः मूल्यस्य सङ्ख्यया शेषः आह्रियताम् ।", expect: Compiles("mod(t1.price, t1.id)") },
    Case { name: "replace_takes_a_genitive", ssql: "पुस्तकेभ्यः शीर्षकस्य \"a\" इत्यनेन \"o\" इत्यनेन प्रतिस्थापनम् आह्रियताम् ।", expect: Rejects("is in the genitive") },
    // Mistakes named in plain words, not by some alternative's expectation.
    Case { name: "says_remainder_is_grouped", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षात् १ विशोध्य अवशिष्टम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("a remainder as a subtrahend is grouped") },
    Case { name: "says_compound_operand_is_grouped", ssql: "पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः योगः च ३ च इत्यनयोः गुणनम् आह्रियताम् ।", expect: Rejects("as an operand of a sum or product is grouped") },
    Case { name: "says_aggregate_operand_is_grouped", ssql: "पुस्तकेभ्यः मूल्यस्य योगः च २ च इत्यनयोः योगः आह्रियताम् ।", expect: Rejects("as an operand of a sum or product is grouped") },
    Case { name: "says_case_branch_arithmetic_is_grouped", ssql: "पुस्तकेभ्यः वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति तस्मिन् मूल्यात् ५ विशोध्य अवशिष्टम् अन्यस्मिन् मूल्यम् आह्रियताम् ।", expect: Rejects("arithmetic there is grouped") },
    Case { name: "says_case_division_is_grouped", ssql: "पुस्तकेभ्यः वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति तस्मिन् मूल्यम् २ विभज्य लब्धम् अन्यस्मिन् मूल्यम् आह्रियताम् ।", expect: Rejects("arithmetic there is grouped") },
    Case { name: "says_case_condition_mixes_cha_va", ssql: "पुस्तकेभ्यः वरणम् यस्मिन् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति वा भाषा \"Sanskrit\" इत्यनया समा अस्ति वा च प्रकाशनवर्षम् २००० इत्यस्मात् न्यूनम् अस्ति च तस्मिन् १ अन्यस्मिन् ० आह्रियताम् ।", expect: Rejects("mixes `च` (and) with `वा` (or)") },
    Case { name: "says_distinct_goes_first", ssql: "पुस्तकेभ्यः भाषा पुनरुक्तिम् विना आह्रियताम् ।", expect: Rejects("before the first selected item") },
    Case { name: "says_distinct_goes_first_in_a_list", ssql: "पुस्तकेभ्यः भाषा च पुनरुक्तिम् विना विधा च आह्रियेताम् ।", expect: Rejects("before the first selected item") },
    Case { name: "says_divisor_is_instrumental", ssql: "पुस्तकेभ्यः मूल्यम् सङ्ख्या विभज्य लब्धम् आह्रियताम् ।", expect: Rejects("what divides is in the instrumental") },
    Case { name: "says_minuend_is_ablative", ssql: "पुस्तकेभ्यः मूल्यम् ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("what is subtracted from is in the ablative") },
    Case { name: "says_genitive_is_no_minuend", ssql: "पुस्तकेभ्यः मूल्यस्य ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("what is subtracted from is in the ablative") },
    Case { name: "says_itidam_follows_a_group", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षात् १ विशोध्य अवशिष्टम् इतीदम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("`इतीदम्` follows a group") },
    Case { name: "says_compared_column_takes_the_pronoun", ssql: "पुस्तकेभ्यः पुस्तकस्य प्रकाशनवर्षेण समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a compared column is named with the pronoun, not in its own instrumental") },
    Case { name: "subtrahend_list_with_a_sum", ssql: "पुस्तकेभ्यः मूल्यात् प्रकाशनवर्षम् च मूल्यम् च २ च इत्यनयोः योगम् च विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("t1.price - t1.publication_year - (t1.price + 2)") },
    // A function of several operands over an aggregate or arithmetic result.
    Case { name: "round_of_an_average", ssql: "पुस्तकेभ्यः मूल्यस्य माध्यस्य २ इत्यनेन सन्निकटनम् आह्रियताम् ।", expect: Compiles("round(AVG(t1.price), 2)") },
    Case { name: "round_of_a_quotient", ssql: "पुस्तकेभ्यः मूल्यम् ३ विभज्य लब्धस्य २ इत्यनेन सन्निकटनम् आह्रियताम् ।", expect: Compiles("SELECT round(CAST(t1.price AS REAL) / 3, 2) FROM books t1") },
    Case { name: "window_key_of_an_aggregate_unaffected", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च श्रेणी यत्र मूल्यस्य योगस्य अनुसारम् अवरोहक्रमेण च आह्रियेताम् ।", expect: Compiles("RANK() OVER (ORDER BY SUM(t1.price) DESC") },
    // A date is no number.
    Case { name: "date_arithmetic_rejected", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः च ७ च इत्यनयोः योगः आह्रियताम् ।", expect: Rejects("arithmetic on a date") },
    Case { name: "sum_of_text_rejected", ssql: "पुस्तकेभ्यः शीर्षकस्य योगः आह्रियताम् ।", expect: Rejects("`योगः` is of numbers, and this column holds text") },
    Case { name: "average_of_date_rejected", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य माध्यम् आह्रियताम् ।", expect: Rejects("`माध्यम्` is of numbers, and this column holds a date") },
    Case { name: "maximum_of_text_compiles", ssql: "पुस्तकेभ्यः शीर्षकस्य महत्तमम् आह्रियताम् ।", expect: Compiles("MAX(t1.title)") },
    // A negative constant is `-५`; a negative column follows `ऋणात्मक`, which
    // agrees with it. Nothing else takes either.
    Case { name: "negative_constant_in_a_comparison", ssql: "पुस्तकेभ्यः मूल्यम् -५ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("t1.price > -5") },
    Case { name: "negative_constant_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् -५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("t1.price - -5") },
    Case { name: "negative_constant_sum_operand", ssql: "पुस्तकेभ्यः मूल्यम् च -५ च इत्यनयोः योगः आह्रियताम् ।", expect: Compiles("t1.price + -5") },
    Case { name: "negative_constant_divisor", ssql: "पुस्तकेभ्यः मूल्यम् -२ विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("/ -2") },
    Case { name: "negative_constant_update_value", ssql: "पुस्तकेषु सर्वत्र मूल्यम् -५ इति परिवर्त्यताम् ।", expect: Compiles("SET price = -5") },
    Case { name: "negative_constant_in_a_case", ssql: "पुस्तकेभ्यः वरणम् यस्मिन् मूल्यम् ५ इत्यस्मात् अधिकम् अस्ति तस्मिन् ऋणात्मकम् मूल्यम् अन्यस्मिन् -१ आह्रियताम् ।", expect: Compiles("THEN (-(t1.price)) ELSE -1") },
    Case { name: "sign_apart_from_digits_rejected", ssql: "पुस्तकेभ्यः मूल्यम् - ५ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("against its digits") },
    Case { name: "sign_as_subtraction_of_a_word_rejected", ssql: "पुस्तकेभ्यः मूल्यम्-५ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("against its digits") },
    Case { name: "sign_as_subtraction_of_digits_rejected", ssql: "पुस्तकेभ्यः मूल्यम् ५-३ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("against its digits") },
    Case { name: "sign_on_a_column_rejected", ssql: "पुस्तकेभ्यः -मूल्यम् आह्रियताम् ।", expect: Rejects("against its digits") },
    Case { name: "negative_column_selected", ssql: "पुस्तकेभ्यः ऋणात्मकम् मूल्यम् आह्रियताम् ।", expect: Compiles("SELECT (-(t1.price)) FROM") },
    Case { name: "negative_qualified_column", ssql: "पुस्तकेभ्यः ऋणात्मकम् पुस्तकस्य मूल्यम् आह्रियताम् ।", expect: Compiles("SELECT (-(t1.price)) FROM") },
    Case { name: "negative_feminine_column", ssql: "पुस्तकेभ्यः ऋणात्मिका लेखकसङ्ख्या आह्रियताम् ।", expect: Compiles("SELECT (-(t1.author_id)) FROM") },
    Case { name: "negative_column_compared_agrees", ssql: "पुस्तकेभ्यः ऋणात्मकम् मूल्यम् ३ इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("(-(t1.price)) > 3") },
    Case { name: "negative_column_compared_disagrees", ssql: "पुस्तकेभ्यः ऋणात्मकम् मूल्यम् ३ इत्यस्मात् अधिकः अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("must agree with the column, which is neuter singular [नपुंसकलिङ्गम्, एकवचनम्]: write `अधिकम्`") },
    Case { name: "negative_of_a_named_value", ssql: "सकलाः इति आख्या सकल इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् । सकलेभ्यः ऋणात्मकम् सकलमूल्यम् आह्रियताम् ।", expect: Compiles("(-(t2.सकलमूल्यम्))") },
    Case { name: "negative_of_a_named_value_agrees", ssql: "सकलाः इति आख्या सकल इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः मूल्यम् च २ च इत्यनयोः योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् । सकलेभ्यः ऋणात्मकः सकलमूल्यम् आह्रियताम् ।", expect: Rejects("write `ऋणात्मकम्`") },
    Case { name: "negative_minuend", ssql: "पुस्तकेभ्यः ऋणात्मकात् मूल्यात् ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("(-(t1.price)) - 5") },
    Case { name: "negative_subtrahend", ssql: "पुस्तकेभ्यः मूल्यात् ऋणात्मकम् प्रकाशनवर्षम् विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("t1.price - (-(t1.publication_year))") },
    Case { name: "negative_divisor", ssql: "पुस्तकेभ्यः मूल्यम् ऋणात्मकेन प्रकाशनवर्षेण विभज्य लब्धम् आह्रियताम् ।", expect: Compiles("SELECT CAST(t1.price AS REAL) / (-(t1.publication_year)) FROM books t1") },
    Case { name: "negative_wrong_gender", ssql: "पुस्तकेभ्यः ऋणात्मकः मूल्यम् आह्रियताम् ।", expect: Rejects("write `ऋणात्मकम्`") },
    Case { name: "negative_wrong_gender_feminine", ssql: "पुस्तकेभ्यः ऋणात्मकम् लेखकसङ्ख्या आह्रियताम् ।", expect: Rejects("write `ऋणात्मिका`") },
    Case { name: "negative_wrong_case", ssql: "पुस्तकेभ्यः ऋणात्मकम् मूल्यात् ५ विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("write `ऋणात्मकात्`") },
    Case { name: "negative_bare_stem_rejected", ssql: "पुस्तकेभ्यः ऋणात्मक मूल्यम् आह्रियताम् ।", expect: Rejects("Use `ऋणात्मकम्`") },
    Case { name: "negative_word_before_a_constant_rejected", ssql: "पुस्तकेभ्यः ऋणात्मकम् ५ आह्रियताम् ।", expect: Rejects("written with its sign") },
    Case { name: "negative_word_before_a_group_rejected", ssql: "पुस्तकेभ्यः ऋणात्मकम् यत् मूल्यम् च २ च इत्यनयोः योगः इति आह्रियताम् ।", expect: Rejects("name a longer value first") },
    Case { name: "negative_of_text_rejected", ssql: "पुस्तकेभ्यः ऋणात्मकम् शीर्षकम् आह्रियताम् ।", expect: Rejects("does not hold numbers") },
    // The genitive plural is only an aggregate's argument.
    Case { name: "genitive_plural_of_function_rejected", ssql: "पुस्तकेभ्यः शीर्षकाणाम् महावर्णरूपम् आह्रियताम् ।", expect: Rejects("genitive plural") },
    Case { name: "genitive_plural_partition_rejected", ssql: "पुस्तकेभ्यः पङ्क्तिसङ्ख्या यत्र भाषाणाम् आधारेण विभाजनम् मूल्यस्य अनुसारम् आरोहक्रमेण आह्रियताम् ।", expect: Rejects("genitive plural") },
    Case { name: "genitive_plural_window_order_rejected", ssql: "पुस्तकेभ्यः पङ्क्तिसङ्ख्या यत्र मूल्यानाम् अनुसारम् आरोहक्रमेण आह्रियताम् ।", expect: Rejects("genitive plural") },
    Case { name: "genitive_plural_group_key_rejected", ssql: "पुस्तकेभ्यः भाषाणाम् इति समूहेन पङ्क्तीनाम् गणना आह्रियताम् ।", expect: Rejects("genitive plural") },
    Case { name: "genitive_plural_windowed_aggregate", ssql: "पुस्तकेभ्यः मूल्यानाम् योगः यत्र भाषायाः आधारेण विभाजनम् आह्रियताम् ।", expect: Compiles("SUM(t1.price) OVER (PARTITION BY t1.language)") },
    Case { name: "count_distinct_of_genitive_plural", ssql: "पुस्तकेभ्यः विशिष्टानाम् भाषाणाम् गणना आह्रियताम् ।", expect: Compiles("COUNT(DISTINCT t1.language)") },
    Case { name: "distinct_agrees_with_the_word_it_qualifies", ssql: "पुस्तकेभ्यः विशिष्टायाः भाषाणाम् गणना आह्रियताम् ।", expect: Rejects("which is feminine plural [स्त्रीलिङ्गम्, बहुवचनम्]: write `विशिष्टानाम्`") },
    // Messages and checks from the post-review batch.
    Case { name: "order_key_needs_direction", ssql: "लेखकेभ्यः नाम इति क्रमेण नाम आह्रियताम् ।", expect: Rejects("an ordering key names its direction") },
    Case { name: "bare_stem_current_row_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यस्य योगः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण पङ्क्तयः अपरिमितपूर्ववर्तितः आरभ्य वर्तमानपङ्क्ति पर्यन्तम् चलयोगः इति आख्या चलयोग इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Rejects("it is a bare stem") },
    Case { name: "mixed_list_in_filter_says_so", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति च भाषा \"क\" इत्यनया समा अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a list mixes `च` (and) with `वा` (or)") },
    Case { name: "set_op_pronoun_number", ssql: "ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्येषाम् सङ्गमः आह्रियताम् ।", expect: Rejects("these are 2, so write 'इत्यनयोः'") },
    Case { name: "reserved_word_physical_name_rejected", ssql: "आदेशाः इति पटलम् \"order\" इति आख्या आदेश इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("is an SQL reserved word") },
    Case { name: "system_column_physical_name_rejected", ssql: "आदेशाः इति पटलम् \"orders\" इति आख्या आदेश इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"ctid\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("is an SQL reserved word") },
    Case { name: "name_reserved_but_allowed_as_function_rejected", ssql: "आदेशाः इति पटलम् \"verbose\" इति आख्या आदेश इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("is an SQL reserved word") },
    Case { name: "digit_first_physical_name_rejected", ssql: "आदेशाः इति पटलम् \"2nd\" इति आख्या आदेश इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("starts with a digit") },
    Case { name: "punctuated_physical_name_rejected", ssql: "आदेशाः इति पटलम् \"a-b\" इति आख्या आदेश इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("holds only letters, digits and `_`") },
    // A declared column is declined; the इति-pronoun is for an alias (pcf.md item 28).
    Case { name: "declared_column_takes_genitive", ssql: "पुस्तकेभ्यः मूल्यम् इत्यस्य योगः आह्रियताम् ।", expect: Rejects("is declined, `मूल्यस्य`") },
    // LAG / LEAD by n rows, by ordinal compounds (pcf.md item 6).
    Case { name: "lag_two_rows", ssql: "पुस्तकेभ्यः शीर्षकम् च द्वितीयपूर्वपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("LAG(t1.price, 2) OVER (ORDER BY t1.price ASC NULLS LAST)") },
    Case { name: "lead_three_rows", ssql: "पुस्तकेभ्यः शीर्षकम् च तृतीयानन्तरपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण अग्रमूल्यम् इति आख्या अग्रमूल्य इति नपुंसकलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("LEAD(t1.price, 3) OVER (ORDER BY t1.price ASC NULLS LAST)") },
    Case { name: "redundant_group_same_connective", ssql: "पुस्तकेभ्यः यत् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति च भाषा \"पालि\" इत्यनया समा अस्ति च इति च शीर्षकम् \"क\" इत्यनेन समम् अस्ति च इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("group around a च-list is needed only as an item of a वा-list") },
    // --- Nested set operations keep their grouping ---
    Case { name: "setop_nested_left", ssql: "यत् ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सङ्गमः इति च प्रकाशकेभ्यः नाम आह्रियताम् च इत्यनयोः प्रतिच्छेदः आह्रियताम् ।", expect: Compiles("SELECT * FROM (SELECT t1.name FROM customers t1 UNION SELECT t2.name FROM authors t2) AS t3 INTERSECT SELECT t4.name FROM publishers t4") },
    // --- INSERT (locative target) ---
    Case { name: "insert_one_column_singular", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति निवेश्यताम् ।", expect: Compiles("INSERT INTO books (title) VALUES ('नवग्रन्थः')") },
    // A particle joins items, so a single item takes none (keywords.md).
    Case { name: "insert_one_column_rejects_lone_cha", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च निवेश्यताम् ।", expect: Rejects("a single item takes no च") },
    Case { name: "select_one_column_rejects_lone_cha", ssql: "पुस्तकेभ्यः शीर्षकम् च आह्रियताम् ।", expect: Rejects("a single item takes no च") },
    Case { name: "filter_one_condition_rejects_lone_va", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a single item takes no वा") },
    Case { name: "insert_two_columns_dual", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् ३० इति च निवेश्येताम् ।", expect: Compiles("INSERT INTO books (title, price) VALUES ('नवग्रन्थः', 30)") },
    Case { name: "insert_three_columns_plural", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् ३० इति च अङ्कः \"९७८\" इति च निवेश्यन्ताम् ।", expect: Compiles("INSERT INTO books (title, price, isbn) VALUES") },
    Case { name: "insert_three_columns_rejects_singular", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् ३० इति च अङ्कः \"९७८\" इति च निवेश्यताम् ।", expect: Rejects("but 3 columns are inserted: the verb is the plural [बहुवचनम्] `निवेश्यन्ताम्`") },
    // An INSERT pair is UPDATE's: the column, its value, `इति`. The bare pair
    // (once the INSERT form), a locative column and a column after its value
    // are each rejected with that form (owner ruling 2026-12-07).
    Case { name: "insert_null_value", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च भाषा रिक्ता इति च निवेश्येताम् ।", expect: Compiles("INSERT INTO books (title, language) VALUES ('नवग्रन्थः', NULL)") },
    Case { name: "insert_negative_value", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् -५ इति च निवेश्येताम् ।", expect: Compiles("VALUES ('नवग्रन्थः', -5)") },
    Case { name: "insert_bare_pairs_rejected", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" च मूल्यम् ३० च निवेश्येताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "insert_bare_pair_rejected", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" निवेश्यताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "insert_locative_column_rejected", ssql: "पुस्तकेषु शीर्षके \"नवग्रन्थः\" इति च मूल्ये ३० इति च निवेश्येताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "insert_locative_column_bare_rejected", ssql: "पुस्तकेषु शीर्षके \"नवग्रन्थः\" च मूल्ये ३० च निवेश्येताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "insert_value_before_column_rejected", ssql: "पुस्तकेषु \"नवग्रन्थः\" इति शीर्षकम् च ३० इति मूल्यम् च निवेश्येताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "insert_value_before_locative_rejected", ssql: "पुस्तकेषु \"नवग्रन्थः\" शीर्षके च ३० मूल्ये च निवेश्येताम् ।", expect: Rejects("an inserted value is given as UPDATE gives a changed one") },
    Case { name: "update_one_column_rejects_lone_cha", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० इति च परिवर्त्यताम् ।", expect: Rejects("a single item takes no च") },
    Case { name: "update_last_pair_needs_cha", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० इति च भाषा \"पालि\" इति परिवर्त्येताम् ।", expect: Rejects("each with its own च, the last one too") },
    Case { name: "insert_last_pair_needs_cha", ssql: "पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् ३० इति निवेश्येताम् ।", expect: Rejects("each with its own च, the last one too") },
    Case { name: "insert_sum_value_counts_one_column", ssql: "पुस्तकेषु शीर्षकम् \"क\" इति च मूल्यम् ३ च ४ च इत्यनयोः योगः इति च निवेश्येताम् ।", expect: Compiles("INSERT INTO books (title, price) VALUES ('क', 3 + 4)") },
    Case { name: "update_sum_of_constants", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ३ च ४ च इत्यनयोः योगः इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET price = 3 + 4;") },
    Case { name: "insert_subquery_value", ssql: "पुस्तकेषु मूल्यम् यत् पुस्तकेभ्यः मूल्यस्य योगः आह्रियताम् इति इति निवेश्यताम् ।", expect: Compiles("INSERT INTO books (price) VALUES ((SELECT") },
    Case { name: "insert_column_value_rejected", ssql: "पुस्तकेषु शीर्षकम् अङ्कः इति निवेश्यताम् ।", expect: Rejects("names a column, which has no value in a row that is being inserted") },
    Case { name: "insert_column_in_value_rejected", ssql: "पुस्तकेषु मूल्यम् मूल्यम् च २ च इत्यनयोः योगः इति निवेश्यताम् ।", expect: Rejects("names a column, which has no value") },
    Case { name: "update_two_columns_dual", ssql: "पुस्तकेषु सङ्ख्या १ इत्यनया समा अस्ति इति नियमेन मूल्यम् ६० इति च भाषा \"पालि\" इति च परिवर्त्येताम् ।", expect: Compiles("UPDATE books SET price = 60, language = 'पालि' WHERE id = 1;") },
    // --- One verb per statement kind: former synonyms are rejected with the canonical form ---
    Case { name: "active_ahara_is_not_a_verb", ssql: "पुस्तकेभ्यः शीर्षकम् आहर ।", expect: Rejects("Use `आह्रियताम्`") },
    Case { name: "chiyatam_is_not_a_verb", ssql: "पुस्तकेभ्यः शीर्षकम् चियताम् ।", expect: Rejects("Use `आह्रियताम्`") },
    Case { name: "navikriyatam_is_not_a_verb", ssql: "पुस्तकेषु सङ्ख्या १ इत्यनया समा अस्ति इति नियमेन मूल्यम् ६० इति नवीक्रियताम् ।", expect: Rejects("Use `परिवर्त्यताम्`") },
    // --- An UPDATE or DELETE filter agrees like a query's ---
    Case { name: "update_filter_agrees", ssql: "पुस्तकेषु भाषा \"पालि\" इत्यनया समा अस्ति इति नियमेन मूल्यम् १० इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET price = 10 WHERE language = 'पालि';") },
    Case { name: "update_filter_pronoun_gender_checked", ssql: "पुस्तकेषु भाषा \"पालि\" इत्यनेन समा अस्ति इति नियमेन मूल्यम् १० इति परिवर्त्यताम् ।", expect: Rejects("must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `इत्यनया`") },
    Case { name: "delete_filter_pronoun_gender_checked", ssql: "पुस्तकेभ्यः भाषा \"पालि\" इत्यनेन समा अस्ति इति नियमेन निष्कास्यताम् ।", expect: Rejects("must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `इत्यनया`") },
    // --- A feminine subject of अधिका/न्यूना takes the feminine ablative इत्यस्याः (HAVING and DML too) ---
    Case { name: "feminine_greater_takes_ityasyah", ssql: "पुस्तकेभ्यः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.id > 5") },
    Case { name: "feminine_greater_rejects_ityasmat", ssql: "पुस्तकेभ्यः सङ्ख्या ५ इत्यस्मात् अधिका अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `इत्यस्याः`") },
    Case { name: "having_count_takes_ityasyah", ssql: "पुस्तकेभ्यः भाषा इति समूहेन सङ्ख्यायाः गणना १ इत्यस्याः अधिका अस्ति इति समूहनियमेन भाषा च सङ्ख्यायाः गणना च आह्रियेताम् ।", expect: Compiles("HAVING COUNT(t1.id) > 1") },
    Case { name: "having_count_rejects_ityasmat", ssql: "पुस्तकेभ्यः भाषा इति समूहेन सङ्ख्यायाः गणना १ इत्यस्मात् अधिका अस्ति इति समूहनियमेन भाषा च सङ्ख्यायाः गणना च आह्रियेताम् ।", expect: Rejects("write `इत्यस्याः`") },
    Case { name: "delete_feminine_rejects_ityasmat", ssql: "ग्राहकेभ्यः सङ्ख्या ५ इत्यस्मात् अधिका अस्ति इति नियमेन निष्कास्यताम् ।", expect: Rejects("write `इत्यस्याः`") },
    // --- A comparison states its predicate; nothing defaults to `=` (expert review F4) ---
    Case { name: "comparison_without_adjective_rejected", ssql: "पुस्तकेभ्यः मूल्यम् ५ इत्यस्मात् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("a comparison names how it compares, before `अस्ति`") },
    Case { name: "comparison_never_chains_equalities", ssql: "पुस्तकेभ्यः भाषा \"x\" इत्यनया विधा अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("after the pronoun comes how it compares (`समम्`, `समा` …); one comparison compares two values") },
    Case { name: "delete_comparison_never_chains", ssql: "ग्राहकेभ्यः नाम \"x\" इत्यनेन विद्युत्पत्रम् अस्ति इति नियमेन निष्कास्यताम् ।", expect: Rejects("after the pronoun comes how it compares (`समम्`, `समा` …); one comparison compares two values") },
    Case { name: "greater_takes_ablative_not_instrumental", ssql: "पुस्तकेभ्यः मूल्यम् ५ इत्यनेन अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`अधिक-` and `न्यून-` take the ablative") },
    Case { name: "comparison_requires_asti", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("") },
    Case { name: "bare_equality_retired", ssql: "पुस्तकेभ्यः अङ्कः \"978\" अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("an equality is said with the pronoun and `सम-`") },
    Case { name: "bhinna_retired", ssql: "पुस्तकेभ्यः सङ्ख्या ५ इत्यस्याः भिन्ना अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `इत्यनया समा नास्ति`") },
    Case { name: "antarbhavati_retired", ssql: "पुस्तकेभ्यः भाषा \"English\" च \"Sanskrit\" च अन्तर्भवति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("no longer SSQL") },
    Case { name: "not_less_is_greater_equal", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् न्यूनम् नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price >= 20") },
    Case { name: "not_greater_is_less_equal", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price <= 20") },
    Case { name: "not_equal_is_negated_sama", ssql: "पुस्तकेभ्यः सङ्ख्या ५ इत्यनया समा नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.id <> 5") },
    Case { name: "like_feminine_is_sadrushi", ssql: "पुस्तकेभ्यः भाषा \"S%\" इत्यनया सदृशी अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.language LIKE 'S%'") },
    Case { name: "like_gender_checked", ssql: "पुस्तकेभ्यः भाषा \"S%\" इत्यनया सदृशम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("must agree with the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]: write `सदृशी`") },
    Case { name: "not_like", ssql: "पुस्तकेभ्यः भाषा \"S%\" इत्यनया सदृशी नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.language NOT LIKE 'S%'") },
    Case { name: "not_between", ssql: "पुस्तकेभ्यः मूल्यम् २० च ५० च इत्यनयोः मध्ये नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price NOT BETWEEN 20 AND 50") },
    Case { name: "not_in", ssql: "पुस्तकेभ्यः भाषा \"English\" च \"Hindi\" च इत्यनयोः नास्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.language NOT IN ('English', 'Hindi')") },
    // --- A grouped right operand keeps its grouping (integer division) ---
    Case { name: "grouped_division_right_operand", ssql: "पुस्तकेभ्यः ३ च यत् प्रकाशनवर्षम् २ विभज्य लब्धम् इति च इत्यनयोः गुणनम् आह्रियताम् ।", expect: Compiles("SELECT 3 * (CAST(t1.publication_year AS REAL) / 2) FROM books t1") },
    // --- A view whose query filters (it used to panic in codegen) ---
    Case { name: "create_view_with_filter", ssql: "महार्घाणि इति दृश्यम् \"pricey\" इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत् पुस्तकेभ्यः भाषा \"x\" इत्यनया समा अस्ति इति नियमेन शीर्षकम् आह्रियताम् इति दृश्यम् ।", expect: Compiles("WHERE t1.language = 'x'") },
    // --- Pronouns are the इदम् forms; a list's pronoun agrees with the column (expert review Q2) ---
    Case { name: "dual_pronoun_is_ityanayoh", ssql: "पुस्तकेभ्यः मूल्यम् २० च ५० च इत्यनयोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price BETWEEN 20 AND 50") },
    Case { name: "ityayoh_retired", ssql: "पुस्तकेभ्यः मूल्यम् २० च ५० च इत्ययोः मध्ये अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `इत्यनयोः`") },
    Case { name: "feminine_in_list_is_ityasu", ssql: "पुस्तकेभ्यः भाषा \"a\" च \"b\" च \"c\" च इत्यासु अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.language IN ('a', 'b', 'c')") },
    Case { name: "feminine_in_list_rejects_ityeshu", ssql: "पुस्तकेभ्यः भाषा \"a\" च \"b\" च \"c\" च इत्येषु अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("the column is feminine [स्त्रीलिङ्गम्], so the list's pronoun is `इत्यासु`") },
    Case { name: "neuter_in_list_is_ityeshu", ssql: "पुस्तकेभ्यः मूल्यम् १० च २० च ३० च इत्येषु अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price IN (10, 20, 30)") },
    // --- A row filter is `इति नियमेन`; चेत् conditions a whole statement (expert review Q3) ---
    Case { name: "where_chet_rejected", ssql: "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति चेत् शीर्षकम् आह्रियताम् ।", expect: Rejects("Grammar error: a condition ends with `इति नियमेन` (or joins the next with `च` / `वा`), but `चेत्` follows `अस्ति`") },
    // --- One form per construct (expert review Q4) ---
    Case { name: "delete_synonym_retired", ssql: "ग्राहकेभ्यः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन विलोप्यताम् ।", expect: Rejects("Use `निष्कास्यताम्`") },
    Case { name: "nivarya_retired", ssql: "पुस्तकेभ्यः मूल्यात् १० निवार्य अवशिष्टम् आह्रियताम् ।", expect: Rejects("Use `विशोध्य`") },
    // Both spellings of a nasal are accepted and read as the standard one
    // (owner decision 2026-12-09, internal issue 0002).
    Case { name: "keyword_anusvara_spelling_accepted", ssql: "लक्ष्यम् इति बाह्या संज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम् इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price = ?1") },
    Case { name: "udf_passive_params", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("((t1.price) * 2) AS द्विगुणम्") },
    Case { name: "udf_named_call_missing_parameter", ssql: "न्यूनीकृतम् इति शुद्धम् कार्यम् इति आख्या न्यूनीकृत इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च मूल्यह्रासः इति वास्तविकः इति आख्या मूल्यह्रास इति पुंलिङ्गम् एकवचनम् च दीयेते मूल्यात् मूल्यह्रासम् विशोध्य अवशिष्टम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः न्यूनीकृतम् प्रदाय मूल्यह्रासः इत्यस्य मूल्यम् १० इति लघुमूल्यम् इति आख्या लघुमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("is called without a value for its parameter with the stem `मूल्य`") },
    Case { name: "udf_body_reads_the_clock", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते अद्यतनक्षणः इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("reads the clock (`अद्यतनक्षणः`)") },
    Case { name: "udf_body_draws_a_random_number", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते यादृच्छिकः इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("draws a random number") },
    Case { name: "udf_body_combines_rows", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते मूल्यस्य योगः इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("combines rows (`योगः`)") },
    Case { name: "udf_body_without_its_parameter", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते ५ इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("(5) AS द्विगुणम्") },
    Case { name: "udf_given_the_clock_by_name", ssql: "वर्षफलम् इति शुद्धम् कार्यम् इति आख्या वर्षफल इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र पूर्णाङ्कः प्रतिदीयते च वेला इति दिनाङ्कः इति आख्या वेला इति स्त्रीलिङ्गम् एकवचनम् दीयते वेलायाः वर्षम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः वर्षफलम् प्रदाय वेला इत्यस्य मूल्यम् अद्यतनक्षणः इति वर्षसङ्ख्या इति आख्या वर्षसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("strftime('%Y', (datetime('now')))") },
    Case { name: "udf_given_the_clock_by_position", ssql: "वर्षफलम् इति शुद्धम् कार्यम् इति आख्या वर्षफल इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र पूर्णाङ्कः प्रतिदीयते च वेला इति दिनाङ्कः इति आख्या वेला इति स्त्रीलिङ्गम् एकवचनम् दीयते वेलायाः वर्षम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः अद्यतनदिनाङ्कः प्रदाय वर्षफलम् वर्षसङ्ख्या इति आख्या वर्षसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("strftime('%Y', (date('now')))") },
    Case { name: "udf_given_the_clock_in_a_list", ssql: "वर्षयोगः इति शुद्धम् कार्यम् इति आख्या वर्षयोग इति पुंलिङ्गम् एकवचनम् रच्यताम् यत्र पूर्णाङ्कः प्रतिदीयते च पूर्ववर्षम् इति पूर्णाङ्कः इति आख्या पूर्ववर्ष इति नपुंसकलिङ्गम् एकवचनम् च वेला इति दिनाङ्कः इति आख्या वेला इति स्त्रीलिङ्गम् एकवचनम् च दीयेते पूर्ववर्षम् च वेलायाः वर्षम् च इत्यनयोः योगः इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः प्रकाशनवर्षम् च अद्यतनक्षणः च प्रदाय वर्षयोगः आयुः इति आख्या आयुस् इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("((t1.publication_year) + CAST(strftime('%Y', (datetime('now'))) AS INTEGER)) AS आयुः") },
    Case { name: "declared_feminine_alias_agrees", ssql: "भाषागणनाः इति आख्या भाषागणना इति स्त्रीलिङ्गम् बहुवचनम् पुस्तकेभ्यः भाषा इति समूहेन भाषा च पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् । भाषागणनाभ्यः पुस्तकगणना २ इत्यस्याः अधिका अस्ति इति नियमेन भाषा आह्रियताम् ।", expect: Compiles("WHERE t2.पुस्तकगणना > 2") },
    Case { name: "declared_feminine_alias_disagrees", ssql: "भाषागणनाः इति आख्या भाषागणना इति स्त्रीलिङ्गम् बहुवचनम् पुस्तकेभ्यः भाषा इति समूहेन भाषा च पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् । भाषागणनाभ्यः पुस्तकगणना २ इत्यस्मात् अधिकः अस्ति इति नियमेन भाषा आह्रियताम् ।", expect: Rejects("write `इत्यस्याः`") },
    Case { name: "named_value_compared_takes_its_declared_gender", ssql: "लेखकमाध्यम् इति आख्या लेखकमाध्य इति नपुंसकलिङ्गम् एकवचनम् पुस्तकेभ्यः लेखकसङ्ख्यायाः माध्यम् आह्रियताम् । पुस्तकेभ्यः लेखकसङ्ख्या लेखकमाध्यम् इत्यस्मात् अधिका अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("t2.author_id > (SELECT * FROM लेखकमाध्य)") },
    Case { name: "named_value_used_in_another_named_query", ssql: "माध्यमूल्यम् इति आख्या माध्यमूल्य इति नपुंसकलिङ्गम् एकवचनम् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् । महार्घाणि इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम् पुस्तकेभ्यः मूल्यम् माध्यमूल्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् । महार्घेभ्यः शीर्षकम् आह्रियताम् ।", expect: Compiles("t2.price > (SELECT * FROM माध्यमूल्य)") },
    Case { name: "formatted_date_takes_its_format_first", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य \"%Y-%m\" इत्यनेन प्ररूपितकालः आह्रियताम् ।", expect: Compiles("SELECT strftime('%Y-%m', t1.sale_date) FROM sales t1") },
    Case { name: "left_of_a_text", ssql: "पुस्तकेभ्यः शीर्षकस्य ३ इत्यनेन आदिखण्डः आह्रियताम् ।", expect: Compiles("SELECT substr(t1.title, 1, 3) FROM books t1") },
    Case { name: "right_of_a_text", ssql: "पुस्तकेभ्यः शीर्षकस्य ३ इत्यनेन अन्त्यखण्डः आह्रियताम् ।", expect: Compiles("SELECT substr(t1.title, -(3)) FROM books t1") },
    Case { name: "nullif_of_a_value", ssql: "पुस्तकेभ्यः मूल्यस्य ० इत्यनेन अनावृत्तम् आह्रियताम् ।", expect: Compiles("SELECT nullif(t1.price, 0) FROM books t1") },
    Case { name: "ceiling_of_a_value", ssql: "पुस्तकेभ्यः मूल्यस्य ऊर्ध्वपूर्णाङ्कः आह्रियताम् ।", expect: Compiles("SELECT ceil(t1.price) FROM books t1") },
    Case { name: "left_trim_of_a_text", ssql: "पुस्तकेभ्यः शीर्षकस्य वाममार्जनम् आह्रियताम् ।", expect: Compiles("SELECT ltrim(t1.title) FROM books t1") },
    Case { name: "day_of_a_date", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य दिनम् आह्रियताम् ।", expect: Compiles("SELECT CAST(strftime('%d', t1.sale_date) AS INTEGER) FROM sales t1") },
    Case { name: "hour_of_a_date", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य होरा आह्रियताम् ।", expect: Compiles("SELECT CAST(strftime('%H', t1.sale_date) AS INTEGER) FROM sales t1") },
    Case { name: "position_in_a_text", ssql: "पुस्तकेभ्यः शीर्षके \"a\" इत्यस्य स्थानम् आह्रियताम् ।", expect: Compiles("SELECT instr(t1.title, 'a') FROM books t1") },
    Case { name: "concatenation_of_two_attributes", ssql: "पुस्तकेभ्यः शीर्षकस्य भाषया संयोजनम् आह्रियताम् ।", expect: Compiles("SELECT concat(t1.title, t1.language) FROM books t1") },
    Case { name: "alias_undeclared", ssql: "पुस्तकेभ्यः मूल्यस्य योगः सकलमूल्यम् इति आख्या आह्रियताम् ।", expect: Rejects("declares its stem, gender and number") },
    Case { name: "alias_declared_with_a_wrong_stem", ssql: "पुस्तकेभ्यः मूल्यस्य योगः सकलमूल्यम् इति आख्या सकलमूल्य इति पुंलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("`सकलमूल्यम्` is नपुंसकलिङ्गम्") },
    Case { name: "alias_quoted_declares_nothing", ssql: "पुस्तकेभ्यः मूल्यस्य योगः \"total\" इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("a quoted name is the database's own name") },
    Case { name: "alias_s_stem", ssql: "पुस्तकेभ्यः शीर्षकम् मुख्यस्रोतः इति आख्या मुख्यस्रोतस् इति नपुंसकलिङ्गम् एकवचनम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title AS मुख्यस्रोतः, t1.price FROM books t1") },
    Case { name: "udf_name_undeclared", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणितमूल्यम् इति आख्या द्विगुणितमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("a pure function declares its stem, gender and number") },
    Case { name: "udf_parameter_undeclared", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणितमूल्यम् इति आख्या द्विगुणितमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("a parameter declares its stem, gender and number") },
    Case { name: "udf_parameter_plural_refused", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् बहुवचनम् दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणितमूल्यम् इति आख्या द्विगुणितमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("singular") },
    Case { name: "udf_absolutive_params_retired", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् आदाय मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः मूल्यस्य द्विगुणितम् द्विगुणम् इति आख्या द्विगुण इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Rejects("Use `दीयते / दीयेते / दीयन्ते`") },
    Case { name: "udf_old_return_verb_retired", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिददाति च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् । पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `प्रतिदीयते`") },
    // --- A subquery whose own filter starts with a qualified column (it was read as a group ending at its own इति) ---
    Case { name: "subquery_filter_with_qualified_column", ssql: "पुस्तकेभ्यः यत् आपणेभ्यः आपणस्य नाम \"x\" इत्यनेन समम् अस्ति इति नियमेन सर्वम् आह्रियताम् इति विद्यते इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE EXISTS (SELECT * FROM stores t2 WHERE t2.name = 'x')") },
    Case { name: "derived_table_with_qualified_filter", ssql: "यत् आपणेभ्यः आपणस्य नाम \"x\" इत्यनेन समम् अस्ति इति नियमेन सर्वम् आह्रियताम् इति आश्रित्य सर्वम् आह्रियताम् ।", expect: Compiles("WHERE t1.name = 'x'") },
    // --- UPDATE: `<col> <value> इति`, a filter or सर्वत्र (expert review F3, Q5) ---
    Case { name: "update_every_row_is_sarvatra", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET price = 60;") },
    Case { name: "update_needs_filter_or_sarvatra", ssql: "पुस्तकेषु मूल्यम् ६० इति परिवर्त्यताम् ।", expect: Rejects("an UPDATE names the rows it changes: those of a filter (`… इति नियमेन`), or all of them, `पुस्तकेषु सर्वत्र मूल्यम् ६० इति परिवर्त्यताम्`") },
    Case { name: "update_pair_needs_iti", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० परिवर्त्यताम् ।", expect: Rejects("a changed column is given with its value and `इति`") },
    Case { name: "update_parivartanena_retired", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० इति परिवर्तनेन परिवर्त्यताम् ।", expect: Rejects("no longer SSQL") },
    Case { name: "update_list_needs_each_cha", ssql: "पुस्तकेषु सर्वत्र मूल्यम् ६० इति भाषा \"पालि\" इति च परिवर्त्येताम् ।", expect: Rejects("Several pairs form a च-list, each with its own च, the last one too") },
    Case { name: "update_filter_may_hold_subquery", ssql: "पुस्तकेषु सङ्ख्या यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या आह्रियताम् इति इत्यासु नास्ति इति नियमेन मूल्यम् १० इति परिवर्त्यताम् ।", expect: Compiles("WHERE id NOT IN (SELECT") },
    Case { name: "delete_filter_may_hold_subquery", ssql: "पुस्तकेभ्यः सङ्ख्या यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या आह्रियताम् इति इत्यासु नास्ति इति नियमेन निष्कास्यताम् ।", expect: Compiles("DELETE FROM books WHERE id NOT IN (SELECT") },
    // --- COUNT(*) is `पङ्क्तीनाम् गणना` (expert review F5) ---
    Case { name: "count_rows", ssql: "पुस्तकेभ्यः पङ्क्तीनाम् गणना आह्रियताम् ।", expect: Compiles("SELECT COUNT(*) FROM books t1;") },
    Case { name: "count_rows_windowed", ssql: "पुस्तकेभ्यः शीर्षकम् च पङ्क्तीनाम् गणना यत्र भाषायाः आधारेण विभाजनम् भाषागणना इति आख्या भाषागणना इति स्त्रीलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("COUNT(*) OVER (PARTITION BY t1.language) AS भाषागणना") },
    Case { name: "count_rows_having", ssql: "पुस्तकेभ्यः भाषा इति समूहेन पङ्क्तीनाम् गणना २ इत्यस्याः अधिका अस्ति इति समूहनियमेन भाषा आह्रियताम् ।", expect: Compiles("HAVING COUNT(*) > 2") },
    Case { name: "count_sarvam_retired", ssql: "पुस्तकेभ्यः सर्वम् इत्यस्य गणना आह्रियताम् ।", expect: Rejects("पङ्क्तीनाम् गणना") },
    // --- Alias `<alias> इति आख्या` (G1); aggregate window keys decline (G2); ORDER/LIMIT before the select list (H1) ---
    Case { name: "alias_is_name_iti_akhya", ssql: "पुस्तकेभ्यः मूल्यस्य योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("SELECT SUM(t1.price) AS सकलमूल्यम्") },
    Case { name: "alias_iti_name_retired", ssql: "पुस्तकेभ्यः मूल्यस्य योगः इति सकलमूल्यम् आह्रियताम् ।", expect: Rejects("a result is named with `आख्या`: `मूल्यस्य योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम्`") },
    Case { name: "window_key_declined_aggregate", ssql: "पुस्तकेभ्यः भाषा इति समूहेन भाषा च श्रेणी यत्र मूल्यस्य योगस्य अनुसारम् अवरोहक्रमेण क्रमः इति आख्या क्रम इति पुंलिङ्गम् एकवचनम् च आह्रियेताम् ।", expect: Compiles("RANK() OVER (ORDER BY SUM(t1.price) DESC NULLS LAST) AS क्रमः") },
    Case { name: "order_limit_before_select", ssql: "पुस्तकेभ्यः मूल्यम् अवरोहः इति क्रमेण ३ इति मित्या शीर्षकम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("ORDER BY t1.price DESC NULLS LAST LIMIT 3") },
    Case { name: "order_after_select_retired", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च यत् मूल्यम् अवरोहः इति क्रमेण आह्रियेताम् ।", expect: Rejects("the ordering (`… इति क्रमेण`) comes before what is selected") },
    // --- No parentheses; native forms for what only parentheses could say (expert review Q6, Q7) ---
    Case { name: "parentheses_rejected", ssql: "पुस्तकेभ्यः ( शीर्षकम् ) आह्रियताम् ।", expect: Rejects("parentheses are not used") },
    // CAST: the operand in the genitive, the type as its form (pcf.md item 4).
    Case { name: "cast_native", ssql: "पुस्तकेभ्यः मूल्यस्य पूर्णाङ्करूपेण परिणामः पूर्णमूल्यम् इति आख्या पूर्णमूल्य इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", expect: Compiles("CAST(t1.price AS INTEGER) AS पूर्णमूल्यम्") },
    Case { name: "cast_literal_by_pronoun", ssql: "पुस्तकेभ्यः \"५\" इत्यस्य पूर्णाङ्करूपेण परिणामः आह्रियताम् ।", expect: Compiles("CAST('५' AS INTEGER)") },
    Case { name: "cast_previous_form_retired", ssql: "पुस्तकेभ्यः मूल्यम् इत्यस्य पूर्णाङ्कः इति परिणामः आह्रियताम् ।", expect: Rejects("a cast is now written with the operand in the genitive") },
    Case { name: "cast_old_keyword_retired", ssql: "पुस्तकेभ्यः मूल्यम् इति पूर्णाङ्कः परिवर्तनम् आह्रियताम् ।", expect: Rejects("परिणामः") },
    // --- DDL on what is not declared; SQLite's ALTER TABLE limits ---
    Case { name: "alter_undeclared_table_rejected", ssql: "पुस्तिकाः इति पटलम् अनिवार्यम् पृष्ठम् इति पूर्णाङ्कः \"pages\" इति आख्या पृष्ठ इति नपुंसकलिङ्गम् एकवचनम् योज्यताम् ।", expect: Rejects("Name error: `पुस्तिकाः` at byte offset 0 is no declared table; did you mean `पुस्तकानि`?") },
    Case { name: "alter_add_required_column_sqlite_rejected", ssql: "पुस्तकानि इति पटलम् अनिवार्यम् पृष्ठम् इति पूर्णाङ्कः \"pages\" इति आख्या पृष्ठ इति नपुंसकलिङ्गम् एकवचनम् योज्यताम् ।", expect: Rejects("is marked `अनिवार्य`, and SQLite cannot add such a column to a table that already exists") },
    Case { name: "alter_drop_undeclared_column_rejected", ssql: "पुस्तकानि इति पटलम् पृष्ठम् इति लुप्यताम् ।", expect: Rejects("is not a column of `पुस्तकानि`; its columns are") },
    Case { name: "alter_rename_undeclared_column_rejected", ssql: "पुस्तकानि इति पटलम् पृष्ठम् इति तस्मात् पत्रम् इति अभिधीयताम् ।", expect: Rejects("is not a column of `पुस्तकानि`") },
    Case { name: "index_undeclared_column_rejected", ssql: "पुस्तकानाम् पृष्ठम् आरोहः इत्यस्य आधारे \"idx_x\" इति सूची रच्यताम् ।", expect: Rejects("is not a column of `पुस्तकानाम्`") },
    Case { name: "index_undeclared_table_rejected", ssql: "पुस्तिकानाम् मूल्यम् आरोहः इत्यस्य आधारे \"idx_x\" इति सूची रच्यताम् ।", expect: Rejects("is no declared table; did you mean `पुस्तकानाम्`?") },
    Case { name: "udf_parameter_verb_number_rejected", ssql: "द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयेते मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम् इति कार्यम् ।", expect: Rejects("is given 1 parameter, so its verb is the singular [एकवचनम्] `दीयते`, not `दीयेते`") },
    Case { name: "index_two_columns", ssql: "पुस्तकानाम् शीर्षकम् आरोहः च मूल्यम् अवरोहः च इत्यनयोः आधारे \"idx_tp\" इति सूची रच्यताम् ।", expect: Compiles("CREATE INDEX idx_tp ON books (title ASC, price DESC)") },
    Case { name: "index_one_directed_column", ssql: "पुस्तकानाम् मूल्यम् अवरोहः इत्यस्य आधारे \"idx_p\" इति सूची रच्यताम् ।", expect: Compiles("CREATE INDEX idx_p ON books (price DESC)") },
    Case { name: "index_list_pronoun_must_match", ssql: "पुस्तकानाम् शीर्षकम् आरोहः च मूल्यम् अवरोहः च इत्येषाम् आधारे \"idx_tp\" इति सूची रच्यताम् ।", expect: Rejects("two index columns are closed by `इत्यनयोः`, three or more by `इत्येषाम्`") },
    Case { name: "intersect_is_praticchedah", ssql: "ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः प्रतिच्छेदः आह्रियताम् ।", expect: Compiles("INTERSECT") },
    Case { name: "intersect_old_word_retired", ssql: "ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सम्मिलनम् आह्रियताम् ।", expect: Rejects("प्रतिच्छेदः") },
    Case { name: "ambiguous_join_column_rejected", ssql: "पुस्तकेभ्यः लेखकैः सह सर्वमेलनेन सङ्ख्या आह्रियताम् ।", expect: Rejects("is a column of both `पुस्तक` and `लेखक`, which this statement joins: say whose with a row's genitive, as `पुस्तकस्य सङ्ख्या` or `लेखकस्य सङ्ख्या`") },
    Case { name: "ambiguous_join_column_qualified", ssql: "पुस्तकेभ्यः लेखकैः सह सर्वमेलनेन पुस्तकस्य सङ्ख्या आह्रियताम् ।", expect: Compiles("SELECT t1.id FROM books t1 CROSS JOIN authors t2") },
    Case { name: "reverse_has_no_sqlite_equivalent", ssql: "पुस्तकेभ्यः शीर्षकस्य विपरीतम् आह्रियताम् ।", expect: Rejects("Target database error: `विपरीतम्` has no equivalent in SQLite") },
    Case { name: "unknown_table_lists_declared", ssql: "अज्ञातेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("but no table or named query is declared with it; the declared tables are `आपणाः`, `ग्राहकाः`, `पुस्तकानि`") },
    Case { name: "unknown_table_rejected", ssql: "पुस्तिकाभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("has the stem `पुस्तिका`, but no table or named query is declared with it; did you mean `पुस्तक`?") },
    Case { name: "cross_join_no_condition", ssql: "विक्रयाधिकारिभ्यः आपणैः सह सर्वमेलनेन विक्रयाधिकारिणः नाम आह्रियताम् ।", expect: Compiles("CROSS JOIN stores t2") },
    Case { name: "left_join_marker", ssql: "विक्रयाधिकारिभ्यः आपणैः सह विक्रयाधिकारिणः आपणसङ्ख्या आपणस्य सङ्ख्या इत्यनया समा अस्ति इति वाममेलनेन विक्रयाधिकारिणः नाम आह्रियताम् ।", expect: Compiles("LEFT JOIN stores t2 ON") },
    Case { name: "insert_select_grouped", ssql: "प्रकाशकेषु नाम यत् लेखकेभ्यः नाम आह्रियताम् इति निवेश्यताम् ।", expect: Compiles("INSERT INTO publishers (name) SELECT t1.name FROM authors t1;") },
    // --- Names match their declined forms exactly (B18/B19) ---
    Case { name: "bare_stem_is_not_a_word", ssql: "पुस्तकेभ्यः शीर्षक आह्रियताम् ।", expect: Rejects("is the bare stem of `शीर्षक`, not a word: a word in a sentence is declined, e.g. the singular nominative [एकवचनम्, प्रथमा विभक्तिः] `शीर्षकम्`") },
    Case { name: "final_anusvara_read_as_m", ssql: "पुस्तकेभ्यः मूल्यं आह्रियतां ।", expect: Compiles("SELECT t1.price FROM books t1") },
    Case { name: "missed_natva_is_not_a_form", ssql: "पुस्तकेभ्यः लेखकैः सह पुस्तकस्य लेखकसङ्ख्या लेखकाणाम् सङ्ख्या इत्यनया समा अस्ति इति मेलनेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is not a form of") },
    // --- An aggregate / date part takes a genitive or the genitive pronoun, never a bare nominative ---
    Case { name: "aggregate_nominative_argument_rejected", ssql: "पुस्तकेभ्यः मूल्यम् योगः आह्रियताम् ।", expect: Rejects("an aggregate's argument is in the genitive") },
    Case { name: "date_part_nominative_argument_rejected", ssql: "विक्रयणेभ्यः विक्रयणदिनाङ्कः वर्षम् आह्रियताम् ।", expect: Rejects("a date part's date is in the genitive") },
    // An anusvāra before a stop is read as the class nasal (issue 0002); a bare stem is not a word (P1b).
    Case { name: "anusvara_before_stop_read_as_class_nasal", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । पुस्तकेभ्यः संख्या आह्रियताम् ।", expect: Compiles("SELECT t2.id FROM books t2") },
    Case { name: "anusvara_spellings_throughout", ssql: "पुस्तकेभ्यः भाषा इति समूहेन पंक्तीनां गणना २ इत्यस्याः अधिका अस्ति इति समूहनियमेन भाषा च पंक्तीनां गणना च आह्रियेतां ।", expect: Compiles("HAVING COUNT(*) > 2") },
    Case { name: "anusvara_in_quoted_text_is_data", ssql: "पुस्तकेभ्यः शीर्षकं \"संख्या\" इत्यनेन समं अस्ति इति नियमेन मूल्यं आह्रियतां ।", expect: Compiles("WHERE t1.title = 'संख्या'") },
    Case { name: "chandrabindu_still_rejected", ssql: "पुस्तकेभ्यः माँ आह्रियताम् ।", expect: Rejects("chandrabindu") },
    Case { name: "builtin_bare_stem_rejected", ssql: "पुस्तकेभ्यः मूल्यस्य वर्गमूल आह्रियताम् ।", expect: Rejects("write `वर्गमूलम्`") },
    Case { name: "builtin_declined_name", ssql: "पुस्तकेभ्यः मूल्यस्य वर्गमूलम् आह्रियताम् ।", expect: Compiles("sqrt(t1.price)") },
    Case { name: "gender_word_bare_stem_rejected", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्ग बहुवचनम् रच्यताम् यत्र सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("Use `स्त्रीलिङ्गम्`") },
    Case { name: "external_parameter_bare_stem_rejected", ssql: "लक्ष्यम् इति बाह्य सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `बाह्या सञ्ज्ञा`") },
    Case { name: "external_parameter_compound_rejected", ssql: "लक्ष्यम् इति बाह्यसञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `बाह्या सञ्ज्ञा`") },
    Case { name: "external_parameter_compound_anusvara_rejected", ssql: "लक्ष्यम् इति बाह्यसंज्ञा । पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("Use `बाह्या सञ्ज्ञा`") }, // lexicon-allow
    // External values are numbered per statement in declaration order, one
    // number per value however often it is used (owner decision 2026-12-07).
    // --- A name the source introduces is nominative whatever its ending: `-तः` is not read as an ablative, `-नः`/`-याः` as a genitive, `-सु` as a locative ---
    Case { name: "external_value_ending_tah_in_filter", ssql: "नवस्रोतः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् नवस्रोतः इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", expect: Compiles("WHERE t1.title = ?1") },
    Case { name: "external_value_ending_nah_in_filter", ssql: "लक्ष्यजनः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् लक्ष्यजनः इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", expect: Compiles("WHERE t1.title = ?1") },
    Case { name: "external_value_ending_yaah_in_filter", ssql: "नवविद्याः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् नवविद्याः इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", expect: Compiles("WHERE t1.title = ?1") },
    Case { name: "external_value_ending_su_in_filter", ssql: "लक्ष्यवसु इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् लक्ष्यवसु इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", expect: Compiles("WHERE t1.title = ?1") },
    Case { name: "external_value_ending_tah_inserted", ssql: "नवस्रोतः इति बाह्या सञ्ज्ञा । नवदूतः इति बाह्या सञ्ज्ञा । पुस्तकेषु शीर्षकम् नवस्रोतः इति च मूल्यम् नवदूतः इति च निवेश्येताम् ।", expect: Compiles("INSERT INTO books (title, price) VALUES (?1, ?2);") },
    Case { name: "external_value_ending_tah_changed", ssql: "नवदूतः इति बाह्या सञ्ज्ञा । लक्ष्यस्रोतः इति बाह्या सञ्ज्ञा । पुस्तकेषु अङ्कः लक्ष्यस्रोतः इत्यनेन समः अस्ति इति नियमेन मूल्यम् नवदूतः इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET price = ?1 WHERE isbn = ?2;") },
    Case { name: "external_value_ending_tah_limit_offset", ssql: "पृष्ठदूतः इति बाह्या सञ्ज्ञा । पृष्ठस्रोतः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण पृष्ठदूतः इति मित्या पृष्ठस्रोतः इति अपसारेण शीर्षकम् आह्रियताम् ।", expect: Compiles("LIMIT ?1 OFFSET ?2;") },
    Case { name: "external_value_ending_tah_still_must_be_used", ssql: "नवस्रोतः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।", expect: Rejects("`नवस्रोतः` is declared as an external value") },
    Case { name: "external_value_ending_tah_still_must_be_declared", ssql: "पुस्तकेभ्यः शीर्षकम् नवस्रोतः इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", expect: Rejects("") },
    Case { name: "alias_ending_tah", ssql: "पुस्तकेभ्यः शीर्षकम् मुख्यस्रोतः इति आख्या मुख्यस्रोतस् इति नपुंसकलिङ्गम् एकवचनम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title AS मुख्यस्रोतः, t1.price FROM books t1") },
    Case { name: "alias_ending_nah", ssql: "पुस्तकेभ्यः शीर्षकम् मुख्यजनः इति आख्या मुख्यजन इति पुंलिङ्गम् एकवचनम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title AS मुख्यजनः, t1.price FROM books t1") },
    Case { name: "alias_plural_refused", ssql: "पुस्तकेभ्यः शीर्षकम् मुख्यविद्याः इति आख्या मुख्यविद्या इति स्त्रीलिङ्गम् बहुवचनम् च मूल्यम् च आह्रियेताम् ।", expect: Rejects("singular") },
    Case { name: "alias_ending_su", ssql: "पुस्तकेभ्यः शीर्षकम् मुख्यवसु इति आख्या मुख्यवसु इति नपुंसकलिङ्गम् एकवचनम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title AS मुख्यवसु, t1.price FROM books t1") },
    // An ablative in -तः of a declared column is still an ablative.
    Case { name: "column_ablative_tah_unchanged", ssql: "पुस्तकेभ्यः मूल्यतः १० विशोध्य अवशिष्टम् आह्रियताम् ।", expect: Compiles("SELECT t1.price - 10 FROM books t1") },
    Case { name: "external_values_in_declaration_order", ssql: "नवमूल्यम् इति बाह्या सञ्ज्ञा । लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेषु अङ्कः लक्ष्यम् इत्यनेन समः अस्ति इति नियमेन मूल्यम् नवमूल्यम् इति परिवर्त्यताम् ।", expect: Compiles("UPDATE books SET price = ?1 WHERE isbn = ?2;") },
    Case { name: "external_value_reused_keeps_number", ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम् इत्यस्मात् अधिकम् अस्ति वा प्रकाशनवर्षम् लक्ष्यम् इत्यस्मात् अधिकम् अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE (t1.price > ?1 OR t1.publication_year > ?1)") },
    Case { name: "external_values_numbered_per_statement", ssql: "क इति बाह्या सञ्ज्ञा । ख इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् ख इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् । पुस्तकेभ्यः मूल्यम् क इत्यस्मात् अधिकम् अस्ति इति नियमेन अङ्कः आह्रियताम् ।", expect: Compiles("WHERE t1.price > ?1; SELECT t2.isbn FROM books t2 WHERE t2.price > ?1;") },
    Case { name: "external_value_unused_rejected", ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । अपरम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`अपरम्` is declared as an external value (`बाह्या सञ्ज्ञा`) but not used") },
    Case { name: "external_value_named_like_column_rejected", ssql: "अङ्कः इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः अङ्कः अङ्कः इत्यनेन समः अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("has the name of the column `isbn`") },
    // External values are the file's header (owner, 2026-12-11).
    Case { name: "external_value_after_a_statement_rejected", ssql: "पुस्तकेभ्यः शीर्षकम् आह्रियताम् । लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("is declared after a statement, but external values (`बाह्या सञ्ज्ञा`) are declared at the top of the file") },
    Case { name: "raw_question_mark_rejected", ssql: "पुस्तकेभ्यः मूल्यम् ? इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`?` at") },
    Case { name: "external_value_as_insert_value", ssql: "नवशीर्षकम् इति बाह्या सञ्ज्ञा । पुस्तकेषु शीर्षकम् नवशीर्षकम् इति निवेश्यताम् ।", expect: Compiles("INSERT INTO books (title) VALUES (?1);") },
    Case { name: "external_value_as_function_operand", ssql: "अङ्कसङ्ख्या इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यस्य अङ्कसङ्ख्या इत्यनेन सन्निकटनम् आह्रियताम् ।", expect: Compiles("round(t1.price, ?1)") },
    Case { name: "column_as_function_operand", ssql: "पुस्तकेभ्यः मूल्यस्य प्रकाशनवर्षम् इत्यनेन सन्निकटनम् आह्रियताम् ।", expect: Compiles("round(t1.price, t1.publication_year)") },
    // One external value has one type, which PostgreSQL takes from what the
    // value meets; with none, or two kinds, it cannot prepare the statement.
    Case { name: "external_value_two_types_rejected", ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् लक्ष्यम् इत्यनेन समम् अस्ति वा मूल्यम् लक्ष्यम् इत्यनेन समम् अस्ति वा इति नियमेन अङ्कः आह्रियताम् ।", expect: Rejects("stands for text in one place and for a number in another") },
    Case { name: "external_value_without_type_rejected", ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः लक्ष्यम् रिक्तम् अस्ति इति नियमेन अङ्कः आह्रियताम् ।", expect: Rejects("meets no column or value to take its type from") },
    Case { name: "external_value_optional_filter", ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः लक्ष्यम् रिक्तम् अस्ति वा मूल्यम् लक्ष्यम् इत्यस्मात् अधिकम् अस्ति वा इति नियमेन अङ्कः आह्रियताम् ।", expect: Compiles("WHERE (?1 IS NULL OR t1.price > ?1)") },
    Case { name: "external_parameter_agrees",ssql: "लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यम् लक्ष्यम् इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price =") },
    // Every collection is plural (internal issue 0011, replacing K2b): a CTE
    // is declared plural and read in the ablative plural.
    Case { name: "cte_read_in_the_plural", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभेभ्यः शीर्षकम् आह्रियताम् ।", expect: Compiles("FROM") },
    Case { name: "cte_read_in_the_singular_rejected", ssql: "सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभात् शीर्षकम् आह्रियताम् ।", expect: Rejects("is the singular ablative [एकवचनम्, पञ्चमी विभक्तिः] of `सुलभ`; a table or named query names a collection of rows and is read in the plural: write `सुलभेभ्यः`") },
    // A named query declared singular names one value, so its query gives one
    // and it is used only as a value.
    Case { name: "cte_singular_rows_rejected", ssql: "पुस्तकसारः इति आख्या पुस्तकसार इति पुंलिङ्गम् एकवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । पुस्तकसारात् शीर्षकम् आह्रियताम् ।", expect: Rejects("`पुस्तकसारः` is declared singular, so it names one value, but its query gives a row for each row it reads") },
    Case { name: "cte_singular_two_columns_rejected", ssql: "मूल्यसारः इति आख्या मूल्यसार इति पुंलिङ्गम् एकवचनम् पुस्तकेभ्यः मूल्यस्य माध्यम् च मूल्यस्य योगः च आह्रियेताम् । पुस्तकेभ्यः मूल्यम् मूल्यसारः इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("selects 2 columns, and a value is one") },
    Case { name: "cte_singular_value", ssql: "मूल्यमाध्यम् इति आख्या मूल्यमाध्य इति नपुंसकलिङ्गम् एकवचनम् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् । पुस्तकेभ्यः मूल्यम् मूल्यमाध्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("t2.price > (SELECT * FROM मूल्यमाध्य)") },
    Case { name: "cte_singular_one_row_value", ssql: "प्रथममूल्यम् इति आख्या प्रथममूल्य इति नपुंसकलिङ्गम् एकवचनम् पुस्तकेभ्यः मूल्यम् अवरोहः इति क्रमेण १ इति मित्या मूल्यम् आह्रियताम् । पुस्तकेभ्यः मूल्यम् प्रथममूल्यम् इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("LIMIT 1") },
    Case { name: "cte_value_used_as_source_rejected", ssql: "मूल्यमाध्यम् इति आख्या मूल्यमाध्य इति नपुंसकलिङ्गम् एकवचनम् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् । पुस्तकेभ्यः मूल्यमाध्येन सह सर्वमेलनेन शीर्षकम् आह्रियताम् ।", expect: Rejects("names one value (it is declared singular)") },
    Case { name: "cte_collection_used_as_value_rejected", ssql: "सुलभमूल्यानि इति आख्या सुलभमूल्य इति नपुंसकलिङ्गम् बहुवचनम् पुस्तकेभ्यः मूल्यम् आह्रियताम् । पुस्तकेभ्यः मूल्यम् सुलभमूल्यानि इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`सुलभमूल्यानि` is a collection of rows (a named query declared plural), not a value") },
    // A consonant stem's nominative plural is spelled like its genitive and
    // ablative singular (`धनिनः`; internal issue 0012): it names the query,
    // combines, and is the genitive of one of its rows.
    Case { name: "cte_consonant_stem_name", ssql: "धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । धनिभ्यः शीर्षकम् आह्रियताम् ।", expect: Compiles("WITH धनिन् AS") },
    Case { name: "cte_consonant_stem_row_genitive", ssql: "धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । धनिभ्यः धनिनः शीर्षकम् आह्रियताम् ।", expect: Compiles("SELECT t2.title FROM धनिन् t2") },
    Case { name: "cte_consonant_stem_joined", ssql: "धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । पुस्तकेभ्यः धनिभिः सह पुस्तकस्य शीर्षकम् धनिनः शीर्षकम् इत्यनेन समम् अस्ति इति मेलनेन पुस्तकस्य मूल्यम् आह्रियताम् ।", expect: Compiles("JOIN धनिन् t3 ON t2.title = t3.title") },
    Case { name: "cte_consonant_stem_combined", ssql: "धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । सुलभाः इति आख्या सुलभ इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् आह्रियताम् । धनिनः च सुलभाः च इत्यनयोः वर्जनम् आह्रियताम् ।", expect: Compiles("SELECT * FROM धनिन् EXCEPT SELECT * FROM सुलभ") },
    Case { name: "cte_consonant_stem_singular_source_rejected", ssql: "धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । धनिनः शीर्षकम् आह्रियताम् ।", expect: Rejects("is the singular ablative [एकवचनम्, पञ्चमी विभक्तिः] of `धनिन्`; a table or named query names a collection of rows and is read in the plural: write `धनिभ्यः`") },
    Case { name: "table_used_as_value_rejected", ssql: "पुस्तकेभ्यः मूल्यम् लेखकाः इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("`लेखकाः` is a table, a collection of rows, not a value") },
    // N1: SELECT DISTINCT is a row-level phrase before the select list.
    Case { name: "select_distinct_without_repetition", ssql: "पुस्तकेभ्यः पुनरुक्तिम् विना भाषा आह्रियताम् ।", expect: Compiles("SELECT DISTINCT t1.language") },
    Case { name: "select_distinct_adjective_retired", ssql: "पुस्तकेभ्यः विशिष्टम् भाषा आह्रियताम् ।", expect: Rejects("Use `पुनरुक्तिम् विना`") },
    // O1: a constraint adjective agrees with its column.
    Case { name: "constraint_agrees_with_column", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी क्रमिका सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Compiles("id INTEGER PRIMARY KEY") },
    Case { name: "constraint_wrong_gender_rejected", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र क्रमिकः प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("write `क्रमिका`") },
    Case { name: "constraint_bare_stem_rejected", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र अनिवार्य सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् इति पटलम् ।", expect: Rejects("a constraint adjective agrees with its column") },
    // M1: a foreign key names its table in the locative plural, "tied to".
    Case { name: "foreign_key_locative_plural", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च लेखकेषु बद्धा लेखकसङ्ख्या इति पूर्णाङ्कः \"author_id\" इति आख्या लेखकसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च इति पटलम् ।", expect: Compiles("REFERENCES authors") },
    Case { name: "foreign_key_prati_retired", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च लेखकाः प्रति बद्धा लेखकसङ्ख्या इति पूर्णाङ्कः \"author_id\" इति आख्या लेखकसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च इति पटलम् ।", expect: Rejects("is no longer SSQL: a foreign key names its table in the locative plural") },
    Case { name: "foreign_key_must_be_locative", ssql: "परीक्षाः इति पटलम् \"exams\" इति आख्या परीक्षा इति स्त्रीलिङ्गम् बहुवचनम् रच्यताम् यत्र प्राथमिकी सङ्ख्या इति पूर्णाङ्कः \"id\" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च लेखकैः बद्धा लेखकसङ्ख्या इति पूर्णाङ्कः \"author_id\" इति आख्या लेखकसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च इति पटलम् ।", expect: Rejects("a foreign key names its table in the locative plural, `लेखकेषु`") },
    // O2: प्रति takes the accusative.
    Case { name: "rollback_to_savepoint_accusative", ssql: "\"sp\" इति सङ्ग्रहबिन्दुम् प्रति व्यवहारः प्रत्याह्रियताम् ।", expect: Compiles("ROLLBACK TO SAVEPOINT sp") },
    Case { name: "rollback_to_savepoint_nominative_rejected", ssql: "\"sp\" इति सङ्ग्रहबिन्दुः प्रति व्यवहारः प्रत्याह्रियताम् ।", expect: Rejects("what `प्रति` goes back to is in the accusative") },
    // L1: every item of a च/वा list takes its own particle, the last one too.
    Case { name: "select_list_last_item_takes_cha", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् आह्रियेताम् ।", expect: Rejects("add `च` after `मूल्यम्`") },
    Case { name: "select_list_trailing_cha", ssql: "पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् ।", expect: Compiles("SELECT t1.title, t1.price FROM books t1;") },
    Case { name: "condition_list_last_item_takes_cha", ssql: "पुस्तकेभ्यः मूल्यम् ५० इत्यस्मात् अधिकम् अस्ति च भाषा \"Sanskrit\" इत्यनया समा अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("add `च` after `अस्ति`") },
    Case { name: "condition_list_trailing_cha", ssql: "पुस्तकेभ्यः मूल्यम् ५० इत्यस्मात् अधिकम् अस्ति च भाषा \"Sanskrit\" इत्यनया समा अस्ति च इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE (t1.price > 50 AND t1.language = 'Sanskrit')") },
    Case { name: "or_list_last_item_takes_va", ssql: "पुस्तकेभ्यः भाषा \"Hindi\" इत्यनया समा अस्ति वा भाषा \"Sanskrit\" इत्यनया समा अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Rejects("add `वा` after `अस्ति`") },
    Case { name: "lone_condition_takes_no_particle", ssql: "पुस्तकेभ्यः मूल्यम् ५० इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", expect: Compiles("WHERE t1.price > 50") },
    Case { name: "table_qualifier_is_genitive_singular", ssql: "पुस्तकेभ्यः पुस्तकस्य शीर्षकम् आह्रियताम् ।", expect: Compiles("SELECT t1.title FROM books t1;") },
    Case { name: "table_qualifier_rejects_genitive_plural", ssql: "पुस्तकेभ्यः पुस्तकानाम् शीर्षकम् आह्रियताम् ।", expect: Rejects("a column's table is named in the genitive singular") },
    Case { name: "update_one_column_rejects_plural", ssql: "पुस्तकेषु सङ्ख्या १ इत्यनया समा अस्ति इति नियमेन मूल्यम् ६० इति परिवर्त्यन्ताम् ।", expect: Rejects("`परिवर्त्यन्ताम्` is plural [बहुवचनम्], but 1 column is changed: the verb is the singular [एकवचनम्] `परिवर्त्यताम्`") },
];

/// Postgres-only expectations (fragments of the generated SQL).
const PG_CASES: &[(&str, &str, &str)] = &[
    ("pg_time_of_a_date_column", "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य समयः आह्रियताम् ।", "AS TIME))"),
    ("pg_datetime_whole_seconds", "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य दिनाङ्कसमयः आह्रियताम् ।", "date_trunc('second', CAST("),
    ("pg_epoch_whole_seconds", "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य युगसमयः आह्रियताम् ।", "FLOOR(EXTRACT(EPOCH"),
    ("pg_real_type_is_double", "मानानि इति पटलम् \"measures\" इति आख्या मान इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र मूल्यम् इति वास्तविकः \"v\" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् इति पटलम् ।", "v NUMERIC"),
    // SQLite's LIKE ignores case; ILIKE is the same match on PostgreSQL.
    ("pg_like_is_ilike", "लेखकेभ्यः नाम \"k%\" इत्यनेन सदृशम् अस्ति इति नियमेन नाम आह्रियताम् ।", "WHERE t1.name ILIKE 'k%'"),
    // PostgreSQL has no datetime(); a timestamp cast is the same value.
    ("pg_datetime_is_cast", "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य दिनाङ्कसमयः आह्रियताम् ।", "CAST(t1.sale_date AS TIMESTAMP)"),
    // PostgreSQL's reverse() takes text; a number is cast first.
    ("pg_reverse_of_number", "पुस्तकेभ्यः मूल्यस्य विपरीतम् आह्रियताम् ।", "reverse(CAST(t1.price AS TEXT))"),
    // One meaning on both dialects: text sorts by byte value, division by
    // zero is NULL, the current moment is UTC to the second.
    ("pg_text_sort_bytewise", "लेखकेभ्यः नाम आरोहः इति क्रमेण नाम आह्रियताम् ।", "ORDER BY t1.name COLLATE \"C\" ASC NULLS LAST"),
    ("pg_division_by_zero_null", "पुस्तकेभ्यः मूल्यम् ० विभज्य लब्धम् आह्रियताम् ।", "CAST(t1.price AS DOUBLE PRECISION) / NULLIF(0, 0)"),
    ("pg_now_utc", "पुस्तकेभ्यः अद्यतनक्षणः आह्रियताम् ।", "date_trunc('second', now() AT TIME ZONE 'UTC')"),
    ("pg_weekday_number", "समीक्षाभ्यः समीक्षायाः समीक्षादिनाङ्कस्य वारः समीक्षावारः इति आख्या समीक्षावार इति पुंलिङ्गम् एकवचनम् आह्रियताम् ।", "CAST(EXTRACT(DOW FROM t1.review_date) AS INTEGER) AS समीक्षावारः"),
    ("pg_order_by_nulls_last", "पुस्तकेभ्यः पुस्तकस्य मूल्यम् अवरोहः इति क्रमेण शीर्षकम् आह्रियताम् ।", "ORDER BY t1.price DESC NULLS LAST"),
    // Second review, section C: the same result as SQLite.
    ("pg_round_half_away_from_zero", "पुस्तकेभ्यः मूल्यस्य २ इत्यनेन सन्निकटनम् आह्रियताम् ।", "round(CAST(t1.price AS NUMERIC), 2)"),
    ("pg_cast_to_integer_truncates", "पुस्तकेभ्यः मूल्यस्य पूर्णाङ्करूपेण परिणामः आह्रियताम् ।", "CAST(TRUNC(CAST(t1.price AS NUMERIC)) AS BIGINT)"),
    ("pg_remainder_by_zero_null", "पुस्तकेभ्यः मूल्यस्य ० इत्यनेन शेषः आह्रियताम् ।", "mod(t1.price, NULLIF(0, 0))"),
    ("pg_root_of_negative_null", "पुस्तकेभ्यः मूल्यात् १०० विशोध्य अवशिष्टम् इत्यस्य वर्गमूलम् आह्रियताम् ।", "sqrt(CASE WHEN (t1.price - 100) >= 0 THEN t1.price - 100 END)"),
    ("pg_like_backslash_ordinary", "पुस्तकेभ्यः शीर्षकम् \"A%\" इत्यनेन सदृशम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।", "t1.title ILIKE 'A%' ESCAPE ''"),
    ("pg_comparison_as_value", "पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति महार्घम् इति आख्या महार्घ इति नपुंसकलिङ्गम् एकवचनम् आह्रियताम् ।", "CAST((t1.price > 20) AS INTEGER) AS महार्घम्"),
    ("pg_days_since_utc", "विक्रयणेभ्यः विक्रयणदिनाङ्कस्य अन्तरम् आह्रियताम् ।", "(CAST(now() AT TIME ZONE 'UTC' AS DATE) - CAST(t1.sale_date AS DATE))"),
];

fn normalise(s: &str) -> String {
    s.lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn sqlite_with_schema() -> Connection {
    let ddl = compile_ssql_with_schema_source(SCHEMA, "", SQLDialect::SQLite)
        .expect("bookstore schema must compile");
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&ddl).expect("compiled schema DDL must execute in SQLite");
    conn
}

/// Prepare the last statement after running the ones before it (a view or
/// table it reads from), all rolled back.
fn prepare_in_order(conn: &Connection, sql: &str) -> rusqlite::Result<()> {
    let statements: Vec<&str> = sql.split(";\n").map(str::trim).filter(|s| !s.is_empty() && !s.lines().all(|l| l.trim_start().starts_with("--"))).collect();
    let Some((last, earlier)) = statements.split_last() else { return Ok(()) };
    conn.execute_batch("SAVEPOINT rules_case")?;
    let result = earlier.iter().try_for_each(|s| conn.execute_batch(s)).and_then(|_| conn.prepare(last).map(|_| ()));
    conn.execute_batch("ROLLBACK TO rules_case; RELEASE rules_case")?;
    result
}

/// Parse time must not grow exponentially with groups or their nesting: 4 mixed
/// groups took 23 s, 4 grouped arithmetic items 52 s, and these reached the
/// 30 s timeout. The bound is far above the time they take, even in a debug
/// build, and far below that timeout.
#[test]
fn groups_parse_in_reasonable_time() {
    let group = "यत् मूल्यम् २० इत्यस्मात् अधिकम् अस्ति वा भाषा \"Sanskrit\" इत्यनया समा अस्ति वा इति च ";
    let groups = format!("पुस्तकेभ्यः {} प्रकाशनवर्षम् २००० इत्यस्मात् न्यूनम् अस्ति च इति नियमेन शीर्षकम् आह्रियताम् ।", group.repeat(8));
    let item = "यत् मूल्यात् १० विशोध्य अवशिष्टम् इति च २ च इत्यनयोः गुणनम् च ";
    let items = format!("पुस्तकेभ्यः {} आह्रियन्ताम् ।", item.repeat(6));
    let nested = "पुस्तकेभ्यः यत् यत् यत् मूल्यम् च २ च इत्यनयोः योगः इति च ३ च इत्यनयोः गुणनम् इति च २ च इत्यनयोः योगः इति च ३ च इत्यनयोः गुणनम् आह्रियताम् ।".to_string();
    for query in [groups, items, nested] {
        let started = std::time::Instant::now();
        let compiled = compile_ssql_with_schema_source(&query, SCHEMA, SQLDialect::SQLite);
        assert!(compiled.is_ok(), "{}: {:?}", query, compiled.err());
        assert!(started.elapsed().as_secs() < 15, "{} took {:?}", query, started.elapsed());
    }
}

/// A list of values took twice as long with every item: a 20-column INSERT
/// took 50 s, because a comparison was tried twice at each operand and the two
/// attempts nested. Each of these is rejected, after parsing the whole list.
#[test]
fn lists_parse_in_linear_time() {
    let insert = format!("पुस्तकेषु {}निवेश्यन्ताम् ।", "शीर्षकम् \"क\" इति च ".repeat(30));
    let bare_insert = format!("पुस्तकेषु {}निवेश्यन्ताम् ।", "शीर्षकम् \"क\" च ".repeat(30));
    let delete = format!("पुस्तकेभ्यः {}इति नियमेन निष्कास्यताम् ।", "शीर्षकम् \"क\" च ".repeat(30));
    for (query, expected) in [
        (insert, "is inserted twice"),
        (bare_insert, "an inserted value is given as UPDATE gives a changed one"),
        (delete, ""),
    ] {
        let started = std::time::Instant::now();
        let error = compile_ssql_with_schema_source(&query, SCHEMA, SQLDialect::SQLite).expect_err(&query);
        assert!(format!("{:#}", error).contains(expected), "{}: {:#}", query, error);
        assert!(started.elapsed().as_secs() < 5, "{} took {:?}", query, started.elapsed());
    }
}

/// A parameterized statement says what to bind, in order, by name and type.
#[test]
fn bind_order_is_written_above_the_statement() {
    let query = "नवमूल्यम् इति बाह्या सञ्ज्ञा । लक्ष्यम् इति बाह्या सञ्ज्ञा । पुस्तकेषु अङ्कः लक्ष्यम् इत्यनेन समः अस्ति इति नियमेन मूल्यम् नवमूल्यम् इति परिवर्त्यताम् ।";
    for (dialect, expected) in [
        (SQLDialect::SQLite, "-- Bind: ?1 = नवमूल्यम् (numeric), ?2 = लक्ष्यम् (text)\nUPDATE books SET price = ?1 WHERE isbn = ?2;"),
        (SQLDialect::PostgreSQL, "-- Bind: $1 = नवमूल्यम् (numeric), $2 = लक्ष्यम् (text)\nUPDATE books SET price = $1 WHERE isbn = $2;"),
    ] {
        let sql = compile_ssql_with_schema_source(query, SCHEMA, dialect).expect(query);
        assert!(sql.contains(expected), "{}", sql);
    }
}

/// A name the source introduces (an external value or an alias) is a
/// nominative noun; its case was once guessed from its ending, so a name in
/// `-तः`, `-नः`, `-याः` or `-सु` failed to declare. Every name, in every place a
/// value or alias stands, on both dialects, and the SQL runs in SQLite.
#[test]
fn introduced_names_are_nominative_whatever_their_ending() {
    let conn = sqlite_with_schema();
    // Each name with its declaration as a name in a query's results; a plural
    // (`नवविद्याः`) names a bound value only, since a result names one value.
    let names = [
        ("नवस्रोतः", Some("नवस्रोतस् इति नपुंसकलिङ्गम्")), ("लक्ष्यदूतः", Some("लक्ष्यदूत इति पुंलिङ्गम्")),
        ("नवपरिचयस्रोतः", Some("नवपरिचयस्रोतस् इति नपुंसकलिङ्गम्")), ("लक्ष्यजनः", Some("लक्ष्यजन इति पुंलिङ्गम्")),
        ("नवविद्याः", None), ("लक्ष्यवसु", Some("लक्ष्यवसु इति नपुंसकलिङ्गम्")),
        ("नवसङ्केतः", Some("नवसङ्केत इति पुंलिङ्गम्")), ("नवगुणः", Some("नवगुण इति पुंलिङ्गम्")),
        ("लक्ष्यमतिः", Some("लक्ष्यमति इति स्त्रीलिङ्गम्")), ("नवशीर्षकम्", Some("नवशीर्षक इति नपुंसकलिङ्गम्")),
        ("लक्ष्यभाषा", Some("लक्ष्यभाषा इति स्त्रीलिङ्गम्")), ("नवनदी", Some("नवनदी इति स्त्रीलिङ्गम्")),
    ];
    let mut failures = Vec::new();
    for (name, decl) in names {
        let mut uses = vec![
            (format!("{n} इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः शीर्षकम् {n} इत्यनेन समम् अस्ति इति नियमेन मूल्यम् आह्रियताम् ।", n = name), "WHERE t1.title = {p}1"),
            (format!("{n} इति बाह्या सञ्ज्ञा । पुस्तकेषु शीर्षकम् {n} इति निवेश्यताम् ।", n = name), "INSERT INTO books (title) VALUES ({p}1);"),
            (format!("{n} इति बाह्या सञ्ज्ञा । पुस्तकेषु सर्वत्र शीर्षकम् {n} इति परिवर्त्यताम् ।", n = name), "UPDATE books SET title = {p}1;"),
            (format!("{n} इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः सङ्ख्या आरोहः इति क्रमेण {n} इति मित्या शीर्षकम् आह्रियताम् ।", n = name), "LIMIT {p}1;"),
        ];
        if let Some(decl) = decl {
            uses.push((format!("पुस्तकेभ्यः शीर्षकम् {n} इति आख्या {decl} एकवचनम् आह्रियताम् ।", n = name), "SELECT t1.title AS {n} FROM books t1"));
        }
        for (query, expected) in &uses {
            for (dialect, p) in [(SQLDialect::SQLite, "?"), (SQLDialect::PostgreSQL, "$")] {
                let expected = normalise(&expected.replace("{p}", p).replace("{n}", name));
                match compile_ssql_with_schema_source(query, SCHEMA, dialect) {
                    Ok(sql) if !normalise(&sql).contains(&expected) => failures.push(format!("{}: expected `{}`, got `{}`", query, expected, normalise(&sql))),
                    Ok(sql) if p == "?" => {
                        if let Err(e) = prepare_in_order(&conn, &sql) {
                            failures.push(format!("{}: invalid in SQLite ({}): `{}`", query, e, normalise(&sql)));
                        }
                    }
                    Ok(_) => {}
                    Err(e) => failures.push(format!("{} ({:?}): {:#}", query, p, e)),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn language_rules() {
    let conn = sqlite_with_schema();
    let mut failures = Vec::new();
    for case in CASES {
        let result = compile_ssql_with_schema_source(case.ssql, SCHEMA, SQLDialect::SQLite);
        match (&case.expect, result) {
            (Compiles(fragment), Ok(sql)) => {
                let got = normalise(&sql);
                if !got.contains(&normalise(fragment)) {
                    failures.push(format!("{}: expected SQL containing `{}`, got `{}`", case.name, fragment, got));
                } else if let Err(e) = prepare_in_order(&conn, &sql) {
                    failures.push(format!("{}: compiled SQL is invalid in SQLite ({}): `{}`", case.name, e, got));
                }
            }
            (Compiles(_), Err(e)) => failures.push(format!("{}: expected to compile, got error: {:#}", case.name, e)),
            (Rejects(fragment), Ok(sql)) => failures.push(format!("{}: expected rejection containing `{}`, but it compiled to `{}`", case.name, fragment, normalise(&sql))),
            (Rejects(fragment), Err(e)) => {
                let msg = format!("{:#}", e);
                if !msg.contains(fragment) {
                    failures.push(format!("{}: rejected for the wrong reason; expected `{}`, got `{}`", case.name, fragment, msg));
                }
            }
        }
    }
    for (name, ssql, fragment) in PG_CASES {
        match compile_ssql_with_schema_source(ssql, SCHEMA, SQLDialect::PostgreSQL) {
            Ok(sql) if normalise(&sql).contains(&normalise(fragment)) => {}
            Ok(sql) => failures.push(format!("{}: expected Postgres SQL containing `{}`, got `{}`", name, fragment, normalise(&sql))),
            Err(e) => failures.push(format!("{}: expected to compile for Postgres, got error: {:#}", name, e)),
        }
    }
    assert!(failures.is_empty(), "{} of {} language-rule cases failed:\n{}", failures.len(), CASES.len(), failures.join("\n"));
}

/// The full message of every rejected case, as a user sees it, is kept in
/// `tests/messages/catalog.md`. The cases assert only a fragment, so a false
/// error before the real one, or a message that degrades, would pass them
/// (internal issue 0013). Each case is compiled twice:
/// - with the schema apart, as the tests above do;
/// - with the schema in the same file, the way a one-file project is
///   compiled, where the compiler's first pass has no tables yet.
///
/// The second message is recorded only when it differs from the first.
/// After a deliberate change of wording, review the diff and rewrite the file
/// with `SSQL_BLESS=1 cargo test --release --test language_rules_test message_catalog`.
const CATALOG: &str = "tests/messages/catalog.md";

/// Words of the compiler's own making that a message must not show, with
/// how many catalogued messages still show each. The counts can only fall:
/// the test fails on a rise, and on a fall until the file is lowered.
const INTERNALS: &str = "tests/ratchets/message_internals.txt";
const INTERNAL_WORDS: &[&str] = &[
    "Grammar Warning", "Dialect Warning", "Code generation", "Cannot resolve",
    "Identifier", "Yatra", "Join Table", "FROM table", "(Object)",
    "Eka", "Dvi", "Bahu", "Masculine", "Feminine", "Neuter",
    "expected literal", "expected comparison operator", "expected distinct prefix",
    "`रिक्तः`, `रिक्ता` or `रिक्तम्`",
];
/// A parse error that reports more than one position is usually one error
/// and the noise it left behind. (The validator's checks are independent, so
/// two of its findings in one statement are two real errors.)
const SEVERAL_POSITIONS: &str = "(parse errors at several positions)";

fn rejection(source: &str, schema: &str) -> String {
    match compile_ssql_with_schema_source(source, schema, SQLDialect::SQLite) {
        Ok(_) => "(compiled)".to_string(),
        Err(e) => format!("{:#}", e),
    }
}

/// Shift each `byte offset N` past `at` back by `by`, so positions in a file
/// with the schema inserted at `at` read as positions in the case alone.
fn shift_offsets(message: &str, at: usize, by: usize) -> String {
    const MARKER: &str = "byte offset ";
    let mut out = String::new();
    let mut rest = message;
    while let Some(i) = rest.find(MARKER) {
        out.push_str(&rest[..i + MARKER.len()]);
        let after = &rest[i + MARKER.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        match digits.parse::<usize>() {
            Ok(n) if n < at => out.push_str(&n.to_string()),
            Ok(n) if n >= at + by => out.push_str(&(n - by).to_string()),
            Ok(n) => out.push_str(&format!("{} (in the schema)", n - at)),
            Err(_) => {}
        }
        rest = &after[digits.len()..];
    }
    out.push_str(rest);
    out
}

/// The length of a case's leading external-value declarations
/// (`… इति बाह्या सञ्ज्ञा ।`), with the space after each.
fn header_length(ssql: &str) -> usize {
    const DECLARATION_END: &str = "बाह्या सञ्ज्ञा ।";
    let mut length = 0;
    while let Some(end) = ssql[length..].find('।') {
        let statement = &ssql[length..length + end + '।'.len_utf8()];
        if !statement.ends_with(DECLARATION_END) {
            break;
        }
        length += statement.len();
        let after = &ssql[length..];
        length += after.len() - after.trim_start().len();
    }
    length
}

/// Every rejected case with its message(s), and the messages alone.
fn render_catalog() -> (String, Vec<String>) {
    let mut out = String::from("# Rejected language-rule cases and their full messages\n\nGenerated by `message_catalog` in tests/language_rules_test.rs (internal issue 0013).\n\n");
    let mut messages = Vec::new();
    for case in CASES {
        if let Rejects(_) = case.expect {
            let apart = rejection(case.ssql, SCHEMA);
            // External values are declared at the top of a file, above the
            // tables; the schema goes in after the case's declarations.
            let header_len = header_length(case.ssql);
            let (header, body) = case.ssql.split_at(header_len);
            let inserted = format!("{}\n", SCHEMA);
            let same_file = shift_offsets(&rejection(&format!("{}{}{}", header, inserted, body), ""), header_len, inserted.len());
            out.push_str(&format!("## {}\n\n    {}\n\n    {}\n\n", case.name, case.ssql, apart.replace('\n', "\n    ")));
            if same_file != apart {
                out.push_str(&format!("With the schema in the same file:\n\n    {}\n\n", same_file.replace('\n', "\n    ")));
                messages.push(same_file);
            }
            messages.push(apart);
        }
    }
    (out, messages)
}

fn internal_counts(messages: &[String]) -> std::collections::BTreeMap<String, usize> {
    let mut counts = std::collections::BTreeMap::new();
    for word in INTERNAL_WORDS {
        counts.insert(word.to_string(), messages.iter().filter(|m| m.contains(word)).count());
    }
    counts.insert(SEVERAL_POSITIONS.to_string(), messages.iter().filter(|m| m.starts_with("Syntax error:") && m.matches("byte offset").count() > 1).count());
    counts
}

#[test]
fn message_catalog() {
    let (catalog, messages) = render_catalog();
    let counts = internal_counts(&messages);
    let ratchet: String = counts.iter().map(|(w, n)| format!("{} | {}\n", w, n)).collect();
    if std::env::var("SSQL_BLESS").is_ok() {
        std::fs::create_dir_all("tests/messages").unwrap();
        std::fs::write(CATALOG, &catalog).unwrap();
        std::fs::write(INTERNALS, &ratchet).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(CATALOG).unwrap_or_default();
    if recorded != catalog {
        let first = recorded.split("\n## ").zip(catalog.split("\n## ")).find(|(a, b)| a != b);
        panic!(
            "the messages differ from {}; review the change and rewrite the file with SSQL_BLESS=1.\nFirst difference:\n--- recorded\n{}\n--- now\n{}",
            CATALOG,
            first.map_or("(a case added or removed)", |(a, _)| a),
            first.map_or("", |(_, b)| b)
        );
    }
    let allowed: std::collections::BTreeMap<String, usize> = std::fs::read_to_string(INTERNALS)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.rsplit_once(" | ").map(|(w, n)| (w.to_string(), n.trim().parse().unwrap_or(0))))
        .collect();
    let mut problems = Vec::new();
    for (word, &n) in &counts {
        let was = allowed.get(word).copied().unwrap_or(0);
        if n > was {
            problems.push(format!("`{}` is now in {} messages, up from {}", word, n, was));
        } else if n < was {
            problems.push(format!("`{}` is now in {} messages, down from {}: lower {} (SSQL_BLESS=1)", word, n, was, INTERNALS));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
