//! Canonical-vocabulary and orthography gate.
//!
//! `lexicon.json` lists words that are not Sanskrit (or not Sanskrit in the
//! sense SSQL would use them), with the native word to use instead. The
//! orthography rules below enforce the project's spelling standard: class
//! nasals before stops (`सङ्ख्या`, not `संख्या`), `म्` rather than a final <!-- lexicon-allow -->
//! anusvāra, and no chandrabindu, nukta or underscore in a word.
//!
//! The compiler accepts both spellings of a nasal: `standard_spelling` turns
//! `संख्या` into `सङ्ख्या` and `शीर्षकं` into `शीर्षकम्` before the lexer <!-- lexicon-allow -->
//! reads a word (internal issue 0002). The two nasal rules in `check_word`
//! therefore never fire for source code; they keep this project's own text
//! (examples, docs, messages) in the standard spelling.

use serde::Deserialize;
use std::borrow::Cow;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct DeniedWord {
    pub word: String,
    pub why: String,
    #[serde(rename = "use")]
    pub replacement: String,
    /// Formerly an SSQL keyword: the lexer rejects any word containing it.
    #[serde(default)]
    pub retired_keyword: bool,
}

#[derive(Deserialize)]
struct LexiconFile {
    denied: Vec<DeniedWord>,
}

/// The denied-word table embedded from `lexicon.json`.
pub fn denied_words() -> &'static [DeniedWord] {
    static TABLE: OnceLock<Vec<DeniedWord>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut denied = serde_json::from_str::<LexiconFile>(include_str!("lexicon.json"))
            .expect("src/lexicon.json must be valid")
            .denied;
        // Matched in the standard spelling, so either spelling of a denied
        // word is caught.
        for d in &mut denied {
            d.word = standard_spelling(&d.word).into_owned();
        }
        denied
    })
}

/// The retired keyword contained in `word`, if any: the former AVG keyword
/// itself, an inflected form of it, or a compound built on it.
pub fn retired_keyword_in(word: &str) -> Option<&'static DeniedWord> {
    let standard = standard_spelling(word);
    denied_words().iter().find(|d| d.retired_keyword && standard.contains(d.word.as_str()))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LexiconRule {
    DeniedWord,
    FinalAnusvara,
    AnusvaraBeforeStop,
    Chandrabindu,
    Nukta,
    Underscore,
}

#[derive(Debug, Clone)]
pub struct LexiconFinding {
    pub rule: LexiconRule,
    pub word: String,
    pub message: String,
}

const ANUSVARA: char = '\u{0902}';
const CHANDRABINDU: char = '\u{0901}';
const NUKTA: char = '\u{093C}';

fn is_devanagari_letter(c: char) -> bool {
    // Devanagari block minus the dandas (U+0964, U+0965) and the digits
    // (U+0966..=U+096F), which separate or stand outside words.
    ('\u{0900}'..='\u{097F}').contains(&c) && !('\u{0964}'..='\u{096F}').contains(&c)
}

/// Varga (stop and nasal) consonants क..म: before these a class nasal is
/// written, never an anusvāra.
fn is_varga_consonant(c: char) -> bool {
    ('\u{0915}'..='\u{092E}').contains(&c)
}

/// What an anusvāra is written as in the standard spelling, given the letter
/// after it (`None` at the end of the text):
/// - before a stop, the nasal of the stop's class (8.4.58 अनुस्वारस्य ययि
///   परसवर्णः): `संख्या` → `सङ्ख्या`, `संज्ञा` → `सञ्ज्ञा`; <!-- lexicon-allow -->
/// - at the end of a word, `म्` (the pausal form; 8.3.23 मोऽनुस्वारः makes
///   a final म् an anusvāra before a consonant): `शीर्षकं` → `शीर्षकम्`; <!-- lexicon-allow -->
/// - before श ष स ह र य ल व, or a vowel sign, it stays an anusvāra
///   (`संस्कृतम्`, `संयोगः`, `मनांसि`): `None`.
///
/// The letter after the anusvāra alone decides; nothing is guessed.
pub fn anusvara_in_standard_spelling(next: Option<char>) -> Option<&'static str> {
    match next {
        Some('\u{0915}'..='\u{0919}') => Some("ङ्"), // क ख ग घ ङ
        Some('\u{091A}'..='\u{091E}') => Some("ञ्"), // च छ ज झ ञ
        Some('\u{091F}'..='\u{0923}') => Some("ण्"), // ट ठ ड ढ ण
        Some('\u{0924}'..='\u{0928}') => Some("न्"), // त थ द ध न
        Some('\u{092A}'..='\u{092E}') => Some("म्"), // प फ ब भ म
        Some(c) if is_devanagari_letter(c) => None,
        _ => Some("म्"),
    }
}

/// `word` in the standard spelling of its nasals (see
/// `anusvara_in_standard_spelling`). A word already in the standard spelling
/// is returned as it is, so the function is idempotent.
pub fn standard_spelling(word: &str) -> Cow<'_, str> {
    if !word.contains(ANUSVARA) {
        return Cow::Borrowed(word);
    }
    let mut out = String::with_capacity(word.len() + 8);
    let mut chars = word.chars().peekable();
    let mut changed = false;
    while let Some(c) = chars.next() {
        if c == ANUSVARA {
            if let Some(nasal) = anusvara_in_standard_spelling(chars.peek().copied()) {
                out.push_str(nasal);
                changed = true;
                continue;
            }
        }
        out.push(c);
    }
    if changed { Cow::Owned(out) } else { Cow::Borrowed(word) }
}

/// A word written with an anusvāra where the standard spelling has a class
/// nasal or `म्`. The compiler reads both the same; the linter and the
/// editor show this as a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellingNote {
    /// Byte range of the word in the source.
    pub start: usize,
    pub end: usize,
    /// The word as typed (any invisible formatting characters removed).
    pub typed: String,
    /// The word in the standard spelling.
    pub standard: String,
}

fn is_invisible_format_char(c: char) -> bool {
    matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}')
}

/// Every word of SSQL source, outside string literals and comments, whose
/// nasals are not in the standard spelling. This scans the text itself, so
/// it works on source the lexer would reject.
pub fn nonstandard_spellings(source: &str) -> Vec<SpellingNote> {
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let mut notes = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (offset, c) = chars[i];
        let next = chars.get(i + 1).map(|&(_, n)| n);
        if c == '"' {
            // A string literal, where `\"` and `\\` are escapes.
            i += 1;
            while i < chars.len() {
                match chars[i].1 {
                    '\\' => i += 2,
                    '"' => { i += 1; break; }
                    _ => i += 1,
                }
            }
        } else if (c == '-' && next == Some('-')) || (c == '/' && next == Some('/')) {
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len() && !(chars[i].1 == '*' && chars.get(i + 1).map(|&(_, n)| n) == Some('/')) {
                i += 1;
            }
            i += 2;
        } else if is_devanagari_letter(c) {
            let start = offset;
            let mut word = String::new();
            while i < chars.len() && (is_devanagari_letter(chars[i].1) || is_invisible_format_char(chars[i].1)) {
                if !is_invisible_format_char(chars[i].1) {
                    word.push(chars[i].1);
                }
                i += 1;
            }
            let end = chars.get(i).map_or(source.len(), |&(o, _)| o);
            let standard = standard_spelling(&word);
            if standard != word {
                notes.push(SpellingNote { start, end, standard: standard.into_owned(), typed: word });
            }
        } else {
            i += 1;
        }
    }
    notes
}

/// Split text into Devanagari words; an underscore between Devanagari letters
/// stays inside the word so the underscore rule can see it.
pub fn devanagari_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if is_devanagari_letter(c) || (c == '_' && !current.is_empty()) {
            current.push(c);
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
        .into_iter()
        .map(|w| w.trim_end_matches('_').to_string())
        .filter(|w| w.chars().any(is_devanagari_letter))
        .collect()
}

/// Check one Devanagari word against the denied-word table and the
/// orthography rules.
pub fn check_word(word: &str) -> Vec<LexiconFinding> {
    let mut findings = Vec::new();
    let standard = standard_spelling(word);
    for denied in denied_words() {
        if standard.contains(denied.word.as_str()) {
            findings.push(LexiconFinding {
                rule: LexiconRule::DeniedWord,
                word: word.to_string(),
                message: format!("`{}` is not Sanskrit here ({}); use `{}`", denied.word, denied.why, denied.replacement),
            });
        }
    }
    let chars: Vec<char> = word.chars().collect();
    if chars.last() == Some(&ANUSVARA) {
        findings.push(LexiconFinding {
            rule: LexiconRule::FinalAnusvara,
            word: word.to_string(),
            message: format!("`{}` ends in an anusvāra; write `म्`", word),
        });
    }
    if chars.windows(2).any(|w| w[0] == ANUSVARA && is_varga_consonant(w[1])) {
        findings.push(LexiconFinding {
            rule: LexiconRule::AnusvaraBeforeStop,
            word: word.to_string(),
            message: format!("`{}` has an anusvāra before a stop; write the class nasal (ङ् ञ् ण् न् म्)", word),
        });
    }
    if chars.contains(&CHANDRABINDU) {
        findings.push(LexiconFinding {
            rule: LexiconRule::Chandrabindu,
            word: word.to_string(),
            message: format!("`{}` contains a chandrabindu, which is Hindi orthography", word),
        });
    }
    if chars.iter().any(|&c| c == NUKTA || ('\u{0958}'..='\u{095F}').contains(&c)) {
        findings.push(LexiconFinding {
            rule: LexiconRule::Nukta,
            word: word.to_string(),
            message: format!("`{}` contains a nukta letter, which marks a foreign (Hindi/Urdu/English) word", word),
        });
    }
    if chars.contains(&'_') {
        findings.push(LexiconFinding {
            rule: LexiconRule::Underscore,
            word: word.to_string(),
            message: format!("`{}` contains `_`; write a compound", word),
        });
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(word: &str) -> Vec<LexiconRule> {
        check_word(word).into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn accepts_standard_spellings() {
        for w in ["सङ्ख्या", "क्रमाङ्कः", "संस्कृतम्", "संयोगः", "सम्यक्", "माध्यम्", "चलच्चित्राणि"] {
            assert!(check_word(w).is_empty(), "{} should be clean: {:?}", w, check_word(w));
        }
    }

    #[test]
    fn rejects_each_rule() {
        assert_eq!(rules("सरासरी"), vec![LexiconRule::DeniedWord]); // lexicon-allow
        assert_eq!(rules("विशिष्टानां"), vec![LexiconRule::FinalAnusvara]); // lexicon-allow
        assert_eq!(rules("संख्या"), vec![LexiconRule::AnusvaraBeforeStop]); // lexicon-allow
        assert_eq!(rules("माँ"), vec![LexiconRule::Chandrabindu]);
        assert_eq!(rules("पिज़्ज़ा"), vec![LexiconRule::Nukta]);
        assert_eq!(rules("पूर्व_वेतनम्"), vec![LexiconRule::Underscore]);
    }

    #[test]
    fn standard_spelling_of_nasals() {
        let cases = [
            // before each class of stops, the class nasal
            ("संख्या", "सङ्ख्या"), // lexicon-allow
            ("पंक्तिः", "पङ्क्तिः"), // lexicon-allow
            ("अंकः", "अङ्कः"), // lexicon-allow
            ("संज्ञा", "सञ्ज्ञा"), // lexicon-allow
            ("पंच", "पञ्च"), // lexicon-allow
            ("कंठः", "कण्ठः"), // lexicon-allow
            ("दंडः", "दण्डः"), // lexicon-allow
            ("अंतः", "अन्तः"), // lexicon-allow
            ("संनद्धः", "सन्नद्धः"), // lexicon-allow
            ("संबन्धः", "सम्बन्धः"), // lexicon-allow
            ("संमतम्", "सम्मतम्"), // lexicon-allow
            // at the end of a word, म्
            ("शीर्षकं", "शीर्षकम्"), // lexicon-allow
            ("आह्रियतां", "आह्रियताम्"), // lexicon-allow
            ("पंक्तीनां", "पङ्क्तीनाम्"), // lexicon-allow
            // before a sibilant, ह, a semivowel or a vowel sign: unchanged
            ("संस्कृतम्", "संस्कृतम्"),
            ("संशयः", "संशयः"),
            ("संहारः", "संहारः"),
            ("संयोगः", "संयोगः"),
            ("संरक्षणम्", "संरक्षणम्"),
            ("संलापः", "संलापः"),
            ("संवादः", "संवादः"),
            ("मनांसि", "मनांसि"),
            ("पुंलिङ्गम्", "पुंलिङ्गम्"),
            // already standard
            ("सङ्ख्या", "सङ्ख्या"),
            ("शीर्षकम्", "शीर्षकम्"),
        ];
        for (typed, standard) in cases {
            assert_eq!(standard_spelling(typed), standard, "{}", typed);
            assert_eq!(standard_spelling(standard), standard, "idempotent: {}", standard);
            assert!(check_word(&standard_spelling(typed)).is_empty(), "{} passes the gate", standard);
        }
    }

    #[test]
    fn splits_words_keeping_inner_underscores() {
        assert_eq!(devanagari_words("x पूर्व_वेतनम् इति १२ ।"), vec!["पूर्व_वेतनम्", "इति"]);
    }
}
