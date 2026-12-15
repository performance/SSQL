//! Plain words for mistakes the grammar's own errors describe poorly. A failed
//! parse reports its furthest failure, which for these is some alternative's
//! expectation ("expected genitive") and not the mistake. These run only after
//! the parse has failed, so they cannot reject a valid statement.

use super::Token;

/// What was wrong, and the token it was at.
type Diagnosis = (&'static str, usize);

fn is_result_noun(t: &Token) -> bool {
    matches!(t, Token::Yogah | Token::Gunanam | Token::Avashistam | Token::Labdham)
}

fn is_list_pronoun(t: &Token) -> bool {
    matches!(t, Token::Ityayoh(_) | Token::Ityesham(_) | Token::Ityetasam(_))
}

/// A remainder taken as a subtrahend without its group.
fn ungrouped_remainder(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| matches!(w, [Token::Avashistam, Token::Nivarya]))
        .map(|i| ("a remainder as a subtrahend is grouped, with the accusative pronoun: `मूल्यात् यत् प्रकाशनवर्षात् १ विशोध्य अवशिष्टम् इति इतीदम् विशोध्य अवशिष्टम्`", i))
}

/// A result noun as an operand of a sum or product, without its group.
fn ungrouped_compound_operand(tokens: &[Token]) -> Option<Diagnosis> {
    (0..tokens.len()).find(|&i| {
        is_result_noun(&tokens[i])
            && matches!(tokens.get(i + 1), Some(Token::Cha))
            && tokens[i + 2..].iter().take(6).take_while(|t| !matches!(t, Token::Purnadanda | Token::FetchVerb(_))).any(is_list_pronoun)
    }).map(|i| ("a sum, product, remainder or quotient as an operand of a sum or product is grouped: `यत् मूल्यम् च २ च इत्यनयोः योगः इति च ३ च इत्यनयोः गुणनम्`", i))
}

/// The value of a CASE branch ends where the branch's words give out, so
/// arithmetic there needs a group; and one condition does not mix च and वा.
fn in_case(tokens: &[Token]) -> Option<Diagnosis> {
    for (i, t) in tokens.iter().enumerate() {
        let body = &tokens[i + 1..];
        if matches!(t, Token::Tasmin | Token::Anyasmin) && !matches!(body.first(), Some(Token::Yat)) {
            let end = body.iter().position(|t| matches!(t, Token::Yasmin | Token::Anyasmin | Token::Purnadanda | Token::FetchVerb(_))).unwrap_or(body.len());
            if body[..end].iter().any(|t| matches!(t, Token::Nivarya | Token::Vibhajya)) {
                return Some(("a CASE branch's value is one value, so arithmetic there is grouped: `तस्मिन् यत् मूल्यात् ५ विशोध्य अवशिष्टम् इति`", i));
            }
        }
        if matches!(t, Token::Yasmin) {
            let end = body.iter().position(|t| matches!(t, Token::Tasmin | Token::Purnadanda)).unwrap_or(body.len());
            let cond = &body[..end];
            let plain = !cond.iter().any(|t| matches!(t, Token::Yat));
            if plain && cond.iter().any(|t| matches!(t, Token::Cha)) && cond.iter().any(|t| matches!(t, Token::Va)) {
                return Some(("a list mixes `च` (and) with `वा` (or), which has no single reading: group the part you mean with `यत् … इति`, as `यत् A वा B वा इति च C च`", i));
            }
        }
    }
    None
}

/// `पुनरुक्तिम् विना` anywhere but before the select list.
fn misplaced_distinct(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(3).position(|w| {
        matches!(w[1], Token::Punaruktim) && matches!(w[2], Token::Vina)
            && matches!(w[0], Token::Prathama { .. } | Token::Identifier(_) | Token::Cha)
    }).map(|i| ("`पुनरुक्तिम् विना` (DISTINCT) comes once, before the first selected item: `पुनरुक्तिम् विना भाषा च विधा च आह्रियेताम्`", i + 1))
}

/// A gerund's object in the wrong case, by the word just before it.
fn gerund_cases(tokens: &[Token]) -> Option<Diagnosis> {
    for i in 1..tokens.len() {
        match (&tokens[i], &tokens[i - 1]) {
            (Token::Vibhajya, Token::Prathama { .. }) => {
                return Some(("what divides is in the instrumental: `मूल्यम् सङ्ख्यया विभज्य लब्धम्`", i - 1));
            }
            (Token::Nivarya, Token::Number(_) | Token::Dvitiya { .. }) if i >= 2 => {
                let nominative = matches!(tokens[i - 2], Token::Prathama { .. });
                let a_stem_genitive = matches!(&tokens[i - 2], Token::Shashthi { text, .. } if text.ends_with("स्य"));
                if nominative || a_stem_genitive {
                    return Some(("what is subtracted from is in the ablative: `मूल्यात् ५ विशोध्य अवशिष्टम्`", i - 2));
                }
            }
            (Token::Itidam, previous) if !matches!(previous, Token::Iti) => {
                return Some(("`इतीदम्` follows a group: `यत् … अवशिष्टम् इति इतीदम्`", i));
            }
            _ => {}
        }
    }
    None
}

/// An INSERT whose values are not `<column> <value> इति` pairs: the bare pair
/// `शीर्षकम् "X" च` (once the INSERT form; a bare value next to a column reads
/// as "the title that is X", not as what is inserted), or the column in the
/// locative or after the value. INSERT … SELECT and subquery values (any
/// `यत्`) are left to the grammar's own errors.
fn insert_pairs(tokens: &[Token]) -> Option<Diagnosis> {
    const MESSAGE: &str = "an inserted value is given as UPDATE gives a changed one: the column in the nominative, its value, then `इति`, with each pair's own `च` when there are several: `पुस्तकेषु शीर्षकम् \"नवग्रन्थः\" इति च मूल्यम् ३० इति च निवेश्येताम्`";
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        if !matches!(t, Token::Purnadanda) && i + 1 != tokens.len() {
            continue;
        }
        let statement = &tokens[start..=i];
        start = i + 1;
        let Some(verb) = statement.iter().position(|t| matches!(t, Token::InsertVerb(_))) else { continue };
        if !matches!(statement.first(), Some(Token::Saptami { .. })) || statement[..verb].iter().any(|t| matches!(t, Token::Yat)) {
            continue;
        }
        let body = &statement[1..verb];
        let at = |offset: usize| start - statement.len() + 1 + offset;
        if !body.is_empty() && !body.iter().any(|t| matches!(t, Token::Iti)) {
            return Some((MESSAGE, at(0)));
        }
        let mut item_start = 0;
        for (j, t) in body.iter().enumerate() {
            if matches!(t, Token::Cha) || j + 1 == body.len() {
                let item = &body[item_start..=j];
                let column_after_value = matches!(item, [Token::StringLit(_) | Token::Number(_), Token::Iti, ..]);
                if matches!(item.first(), Some(Token::Saptami { .. })) || column_after_value {
                    return Some((MESSAGE, at(item_start)));
                }
                item_start = j + 1;
            }
        }
    }
    None
}

/// A second group around a subquery, `यत् यत् … आह्रियताम् इति इति`. As an
/// INSERT value it is reported while parsing; in an INSERT … SELECT the
/// value's own `इति` is then missing, so the parse fails before that.
fn doubled_subquery_group(tokens: &[Token]) -> Option<Diagnosis> {
    (0..tokens.len().saturating_sub(1)).find(|&i| {
        matches!((&tokens[i], &tokens[i + 1]), (Token::Yat, Token::Yat))
            && tokens[i + 2..].iter().position(|t| matches!(t, Token::FetchVerb(_)))
                .is_some_and(|v| matches!(tokens[i + 2 + v + 1..], [Token::Iti, Token::Iti, ..]))
    }).map(|i| ("this subquery already has its `यत् … इति`; a second group around it is redundant, so remove the outer `यत्` and `इति`", i))
}

/// An OFFSET without its `इति`, `२ अपसारेण`, the form before LIMIT and
/// OFFSET took external values.
fn offset_without_iti(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| matches!(w[1], Token::Apasarena) && !matches!(w[0], Token::Iti))
        .map(|i| ("an OFFSET is given as a LIMIT is, with `इति`: `५ इति मित्या २ इति अपसारेण`", i + 1))
}

fn is_aggregate(t: &Token) -> bool {
    matches!(t, Token::Yogah | Token::Ganana | Token::Madhyam | Token::Mahattam | Token::Laghutamam)
}

fn is_column_word(t: &Token) -> bool {
    matches!(t, Token::Prathama { .. } | Token::Identifier(_))
}

/// The statements of `tokens`, each with the index of its first token.
fn statements(tokens: &[Token]) -> Vec<(usize, &[Token])> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        if matches!(t, Token::Purnadanda) {
            out.push((start, &tokens[start..i]));
            start = i + 1;
        }
    }
    if start < tokens.len() {
        out.push((start, &tokens[start..]));
    }
    out
}

/// A range (`… मध्ये`) with one bound, or three: it has two, with the dual
/// pronoun.
fn range_bounds(tokens: &[Token]) -> Option<Diagnosis> {
    const MESSAGE: &str = "a range (`… मध्ये`) has two bounds, each with its own `च`, and the dual pronoun: `मूल्यम् २० च ५० च इत्यनयोः मध्ये अस्ति`";
    for i in 1..tokens.len() {
        if !matches!(tokens[i], Token::Madhye) {
            continue;
        }
        if !matches!(tokens[i - 1], Token::Ityayoh(_)) {
            return Some((MESSAGE, i));
        }
        // Count the constant bounds: the `च`s back to the first word that
        // is not a constant or `च` (bounds that are columns are not judged).
        let bounds = tokens[..i - 1]
            .iter()
            .rev()
            .take_while(|t| matches!(t, Token::Cha | Token::Number(_) | Token::StringLit(_)))
            .filter(|t| matches!(t, Token::Cha))
            .count();
        if bounds > 2 {
            return Some((MESSAGE, i));
        }
    }
    None
}

/// The retired postfix substring, `शीर्षकस्य १ इत्यस्मात् ३ खण्डः`.
fn postfix_substring(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(3).position(|w| matches!(w, [Token::Ityasmat(_), Token::Number(_), Token::Khandah]))
        .map(|i| ("a part of a text is said in the locative: `शीर्षके १ स्थानात् आरभ्य ३ वर्णानाम् खण्डः`", i))
}

/// A window ordered by a key with no direction: `मूल्यस्य अनुसारम् क्रमः`.
fn window_order_direction(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| matches!(w[0], Token::Anusaram) && !matches!(w[1], Token::ArohaKramena | Token::AvarohaKramena))
        .map(|i| ("a window's ordering names its direction: `मूल्यस्य अनुसारम् आरोहक्रमेण` (ascending) or `… अवरोहक्रमेण` (descending)", i + 1))
}

/// Two parts in the plural: `२ भागेषु`.
fn two_parts_dual(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| {
        matches!(&w[0], Token::Number(n) if n == "२" || n == "2")
            && matches!(&w[1], Token::Saptami { text, .. } if text == "भागेषु")
    }).map(|i| ("two parts take the dual: `२ भागयोः`; `भागेषु` is for three or more", i + 1))
}

/// `विद्यते` (EXISTS) said of something that is not a subquery.
fn exists_without_subquery(tokens: &[Token]) -> Option<Diagnosis> {
    (1..tokens.len()).find(|&i| {
        matches!(tokens[i], Token::Vidyate)
            && !matches!(tokens[i - 1], Token::Iti | Token::Na)
    }).map(|i| ("`विद्यते` (EXISTS) is said of a subquery: `यत् लेखकेभ्यः … नाम आह्रियताम् इति विद्यते`", i))
}

/// A second plural ablative where a column's table would be: the table
/// read from is the plural ablative, a column's table the genitive singular.
fn plural_ablative_qualifier(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(3).position(|w| {
        matches!(&w[0], Token::Panchami { vachana: crate::types::Vachana::Bahu, .. })
            && matches!(&w[1], Token::Panchami { vachana: crate::types::Vachana::Bahu, .. })
            && is_column_word(&w[2])
    }).map(|i| ("a column's table is named in the genitive singular (`आपणस्य नाम`); the plural ablative names only the table read from", i + 1))
}

/// An UPDATE or DELETE that names no rows: a filter (`… इति नियमेन`), or
/// all of them said explicitly.
fn dml_without_rows(tokens: &[Token]) -> Option<Diagnosis> {
    for (start, statement) in statements(tokens) {
        let has = |f: fn(&Token) -> bool| statement.iter().any(f);
        if has(|t| matches!(t, Token::Niyamena)) || has(|t| matches!(t, Token::Yat)) {
            continue;
        }
        if has(|t| matches!(t, Token::DeleteVerb)) && !has(|t| matches!(t, Token::Sarvam)) {
            return Some(("a DELETE names the rows it removes: those of a filter (`… इति नियमेन निष्कास्यताम्`), or all of them, `ग्राहकेभ्यः सर्वम् निष्कास्यताम्`", start));
        }
        if has(|t| matches!(t, Token::UpdateVerb(_))) && !has(|t| matches!(t, Token::Sarvatra)) {
            return Some(("an UPDATE names the rows it changes: those of a filter (`… इति नियमेन`), or all of them, `पुस्तकेषु सर्वत्र मूल्यम् ६० इति परिवर्त्यताम्`", start));
        }
    }
    None
}

/// An UPDATE pair without its `इति`: `मूल्यम् ६० परिवर्त्यताम्`.
fn update_pair_without_iti(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(3).position(|w| {
        is_column_word(&w[0])
            && matches!(w[1], Token::Number(_) | Token::StringLit(_))
            && matches!(w[2], Token::UpdateVerb(_))
    }).map(|i| ("a changed column is given with its value and `इति`: `मूल्यम् ६० इति परिवर्त्यताम्`", i + 2))
}

/// The comparisons the grammar's furthest error hides: a missing adjective,
/// a bare equality, `अधिक-` with the instrumental, a pronoun followed by a
/// column, and a column compared in its own instrumental.
fn comparison_shapes(tokens: &[Token]) -> Option<Diagnosis> {
    let instrumental_pronoun = |t: &Token| matches!(t, Token::Tritiya { text, .. } if text == "इत्यनेन" || text == "इत्यनया");
    for i in 1..tokens.len() {
        let (previous, t) = (&tokens[i - 1], &tokens[i]);
        if matches!(t, Token::Asti | Token::Nasti) {
            if matches!(previous, Token::Ityasmat(_)) || instrumental_pronoun(previous) {
                return Some(("a comparison names how it compares, before `अस्ति`: `५ इत्यस्मात् अधिकम् अस्ति`, `न्यूनम्`, or `५ इत्यनेन समम् अस्ति`", i));
            }
            if matches!(previous, Token::Number(_) | Token::StringLit(_)) && i >= 2 && is_column_word(&tokens[i - 2]) {
                return Some(("an equality is said with the pronoun and `सम-`: `अङ्कः \"978\" इत्यनेन समः अस्ति`", i - 1));
            }
        }
        if instrumental_pronoun(previous) && matches!(t, Token::Adhikam(_) | Token::Nyunam(_)) {
            return Some(("`अधिक-` and `न्यून-` take the ablative: `५ इत्यस्मात् अधिकम्`; the instrumental `इत्यनेन` is for `सम-`", i - 1));
        }
        if instrumental_pronoun(previous) && matches!(t, Token::Prathama { .. }) && matches!(tokens.get(i + 1), Some(Token::Asti | Token::Nasti)) {
            return Some(("after the pronoun comes how it compares (`समम्`, `समा` …); one comparison compares two values: `भाषा \"x\" इत्यनया समा अस्ति`", i));
        }
        if matches!(previous, Token::Tritiya { text, .. } if text != "इत्यनेन" && text != "इत्यनया") && matches!(t, Token::Samam(_)) {
            return Some(("a compared column is named with the pronoun, not in its own instrumental: `पुस्तकस्य प्रकाशनवर्षम् इत्यनेन समम्`", i - 1));
        }
    }
    None
}

/// A result in the genitive given a pronoun: `अवशिष्टस्य इत्यस्य योगः`.
fn genitive_result_pronoun(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| {
        matches!(w[0], Token::GunanasyaGen | Token::AvashistasyaGen | Token::LabdhasyaGen)
            && matches!(w[1], Token::Ityasya(_) | Token::Ityasyah(_))
    }).map(|i| ("a result in the genitive is an aggregate's argument as it stands, with no pronoun: `मूल्यात् १ विशोध्य अवशिष्टस्य योगः`", i + 1))
}

/// The retired alias `… इति <name>` before the verb, without `आख्या`.
fn alias_without_akhya(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(3).position(|w| matches!(w[0], Token::Iti) && is_column_word(&w[1]) && matches!(w[2], Token::FetchVerb(_)))
        .map(|i| ("a result is named with `आख्या`: `मूल्यस्य योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम्`", i))
}

/// An ordering after what is selected: it comes before.
fn order_after_select(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| matches!(w, [Token::Kramena, Token::FetchVerb(_)]))
        .map(|i| ("the ordering (`… इति क्रमेण`) comes before what is selected: `पुस्तकेभ्यः मूल्यम् अवरोहः इति क्रमेण शीर्षकम् च मूल्यम् च आह्रियेताम्`", i))
}

/// An aggregate's or date part's argument in the nominative.
fn nominative_argument(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| is_column_word(&w[0]) && is_aggregate(&w[1]))
        .map(|i| ("an aggregate's argument is in the genitive: `मूल्यस्य योगः`", i))
        .or_else(|| {
            tokens.windows(2).position(|w| matches!(w[0], Token::Prathama { .. }) && matches!(w[1], Token::Varsham | Token::Masah | Token::Dinam))
                .map(|i| ("a date part's date is in the genitive: `विक्रयणदिनाङ्कस्य वर्षम्`", i))
        })
}

/// An index's columns closed by the pronoun of another number.
fn index_pronoun(tokens: &[Token]) -> Option<Diagnosis> {
    for (start, statement) in statements(tokens) {
        let Some(at) = statement.iter().position(|t| matches!(t, Token::Aadhare)) else { continue };
        if at == 0 {
            continue;
        }
        let items = statement[..at].iter().filter(|t| matches!(t, Token::Cha)).count();
        let wrong = match &statement[at - 1] {
            Token::Ityesham(_) => items == 2,
            Token::Ityayoh(_) => items > 2,
            _ => false,
        };
        if wrong {
            return Some(("two index columns are closed by `इत्यनयोः`, three or more by `इत्येषाम्`", start + at - 1));
        }
    }
    None
}

/// `सङ्ग्रहबिन्दुः प्रति`: what `प्रति` goes back to is in the accusative.
fn rollback_target(tokens: &[Token]) -> Option<Diagnosis> {
    tokens.windows(2).position(|w| matches!(w, [Token::Sangrahabinduh, Token::Prati]))
        .map(|i| ("what `प्रति` goes back to is in the accusative: `\"sp\" इति सङ्ग्रहबिन्दुम् प्रति व्यवहारः प्रत्याह्रियताम्`", i))
}

/// A window function with no window after it: `पूर्वपङ्क्तेः मूल्यम् पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम्`.
fn window_function_without_window(tokens: &[Token]) -> Option<Diagnosis> {
    const MESSAGE: &str = "a window function (`सघनश्रेणी`, `भागाङ्कः`, `पूर्वपङ्क्तेः …`) is computed over a window, given after it with `यत्र`: `पूर्वपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण`";
    for (i, t) in tokens.iter().enumerate() {
        // `श्रेणी` is left out: it is also a column's name.
        if !matches!(t, Token::SaghanaShreni | Token::Bhagankah | Token::Chaturthamshankah
            | Token::PurvaPankteh | Token::AnantaraPankteh | Token::PurvaPanktehN(_) | Token::AnantaraPanktehN(_)) {
            continue;
        }
        // The window comes before the item ends: its `च`, `इति`, the verb or `।`.
        let item = tokens[i + 1..].iter().take_while(|t| !matches!(t, Token::Cha | Token::Iti | Token::FetchVerb(_) | Token::Purnadanda));
        if !item.clone().any(|t| matches!(t, Token::Yatra)) {
            return Some((MESSAGE, i));
        }
    }
    None
}

/// The message for a statement whose parse failed, if one of these applies.
fn is_gender(t: &Token) -> bool {
    matches!(t, Token::Pumlingam | Token::Strilingam | Token::Napumsakalingam)
}

fn is_type(t: &Token) -> bool {
    matches!(t, Token::Purnankah | Token::Vakyam | Token::Vastavikah | Token::Dinankah | Token::Dvaitam)
}

/// A Sanskrit name given with `इति आख्या` that does not declare its stem,
/// gender and number; the declaration is required (constitution §२.4).
fn undeclared_name(tokens: &[Token]) -> Option<Diagnosis> {
    let declared_at = |i: usize| {
        tokens.get(i).map_or(false, is_column_word)
            && matches!(tokens.get(i + 1), Some(Token::Iti))
            && tokens.get(i + 2).map_or(false, is_gender)
    };
    // A name in a query's results.
    let undeclared = (0..tokens.len().saturating_sub(2)).find(|&i| {
        !matches!(tokens[i], Token::StringLit(_) | Token::Karyam)
            && !is_type(&tokens[i])
            && matches!(tokens[i + 1], Token::Iti)
            && matches!(tokens[i + 2], Token::Aakhya)
            && !declared_at(i + 3)
    });
    if let Some(i) = undeclared {
        return Some(("a name given with `इति आख्या` declares its stem, gender and number: `परिमाणस्य योगः परिमाणयोगः इति आख्या परिमाणयोग इति पुंलिङ्गम् एकवचनम्`", i + 2));
    }
    // A quoted name in a query's results is the database's own name, so it
    // has no stem to declare; in a definition (`… इति पटलम् "books" इति आख्या
    // पुस्तक इति …`) the quoted name comes after the kind of thing defined.
    let quoted = (1..tokens.len().saturating_sub(2)).find(|&i| {
        matches!(tokens[i], Token::StringLit(_))
            && !is_type(&tokens[i - 1])
            && !matches!(tokens[i - 1], Token::Patalam | Token::Suchi | Token::Karyam)
            && !matches!(&tokens[i - 1], Token::Identifier(w) if w == "दृश्यम्")
            && matches!(tokens[i + 1], Token::Iti)
            && matches!(tokens[i + 2], Token::Aakhya)
            && declared_at(i + 3)
    });
    if let Some(i) = quoted {
        return Some(("a quoted name is the database's own name, and declares nothing: end it at `इति आख्या`, or give a Samskrutam name with its stem, gender and number", i + 3));
    }
    // A name in a query's results declared dual or plural; a named query,
    // which starts its statement, may be plural.
    let many = (1..tokens.len().saturating_sub(6)).find(|&i| {
        !matches!(tokens[i - 1], Token::Purnadanda)
            && is_column_word(&tokens[i])
            && matches!(tokens[i + 1], Token::Iti)
            && matches!(tokens[i + 2], Token::Aakhya)
            && declared_at(i + 3)
            && matches!(tokens[i + 6], Token::Dvivachanam | Token::Bahuvachanam)
    });
    if let Some(i) = many {
        return Some(("a name in a query's results names one value in each row, so it is singular: declare it `एकवचनम्`", i + 6));
    }
    // A pure function's own name.
    if let Some(i) = tokens.windows(2).position(|w| matches!(w[0], Token::Karyam) && matches!(w[1], Token::CreateVerb)) {
        return Some(("a pure function declares its stem, gender and number, as a table does: `द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम्`", i + 1));
    }
    // A parameter: `<name> इति <type>` with no `इति आख्या` after it.
    if tokens.iter().any(|t| matches!(t, Token::Karyam)) {
        if let Some(i) = tokens.windows(4).position(|w| {
            is_column_word(&w[0]) && matches!(w[1], Token::Iti) && is_type(&w[2]) && !matches!(w[3], Token::Iti | Token::StringLit(_))
        }) {
            // The return type (`यत्र वास्तविकः प्रतिदीयते`) has no name before it.
            return Some(("a parameter declares its stem, gender and number, as an attribute does: `मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते`", i + 3));
        }
    }
    None
}

pub(crate) fn diagnose(tokens: &[Token]) -> Option<String> {
    if tokens.is_empty() {
        return Some("there is nothing to compile: an SSQL statement ends in `।`, such as `पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।`".to_string());
    }
    ungrouped_remainder(tokens)
        .or_else(|| ungrouped_compound_operand(tokens))
        .or_else(|| in_case(tokens))
        .or_else(|| misplaced_distinct(tokens))
        .or_else(|| gerund_cases(tokens))
        .or_else(|| doubled_subquery_group(tokens))
        .or_else(|| insert_pairs(tokens))
        .or_else(|| offset_without_iti(tokens))
        .or_else(|| range_bounds(tokens))
        .or_else(|| postfix_substring(tokens))
        .or_else(|| window_order_direction(tokens))
        .or_else(|| two_parts_dual(tokens))
        .or_else(|| window_function_without_window(tokens))
        .or_else(|| exists_without_subquery(tokens))
        .or_else(|| plural_ablative_qualifier(tokens))
        .or_else(|| dml_without_rows(tokens))
        .or_else(|| update_pair_without_iti(tokens))
        .or_else(|| comparison_shapes(tokens))
        .or_else(|| genitive_result_pronoun(tokens))
        .or_else(|| alias_without_akhya(tokens))
        .or_else(|| order_after_select(tokens))
        .or_else(|| nominative_argument(tokens))
        .or_else(|| index_pronoun(tokens))
        .or_else(|| rollback_target(tokens))
        .or_else(|| undeclared_name(tokens))
        .map(|(message, at)| format!("{} at {}..{}", message, at, at + 1))
}
