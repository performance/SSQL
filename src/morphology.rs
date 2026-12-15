//! # Morphological Engine
//!
//! This module handles Sanskrit word declension and analysis.
//!
//! ## Strategy
//!
//! 1. **Pattern Matching**: Use Sanskrit nominal stem ending patterns to generate full 24-form declension paradigms: 7 cases and the vocative, in 3 numbers. The vocative is kept apart (`DeclensionTable::sambodhana`), since no place in a query takes one.
//! 2. **In-Memory Cache**: Cache resolved declension tables (`MorphologyCache`) keyed by `(stem, gender, vachana)` to avoid recomputation.
//! 3. **Strict Validation**: Any unsupported stem or vachana combination fails explicitly in `generate_declension`.
//!
//! ## Supported Patterns (v1.0)
//!
//! We start with the most common declension patterns:
//!
//! ### Masculine (-अः/-आः)
//! - छात्रः (student), रामः (Rama), etc.
//!
//! ### Feminine (-आ)
//! - सीता (Sita), लता (creeper), etc.
//!
//! ### Neuter (-अम्)
//! - फलम् (fruit), पत्रम् (leaf), etc.
//!
//! ### इन्-stem masculine (-ी nominative, -िनः/-िणः genitive)
//! - स्वामिन् (owner), विक्रयाधिकारिन् (sales rep), etc.
//!
//! ### ऋ-stem masculine (-ता nominative, -ुः genitive)
//! - भोक्तृ (enjoyer), कर्तृ (doer), etc.
//!
//! ### उ-stem, all three genders (-ुः masc./fem. nominative, bare -ु neuter)
//! - भानुः (sun, masc.), धेनुः (cow, fem.), मधु/विक्रयणवस्तु (honey/sale-item, neut.)
//!
//! ### ई-stems, all three genders
//! - नदी/वस्तुसूची (नदी), लक्ष्मी (नदी with nominative visarga), स्त्री,
//!   श्री and धी (इयङ्), ग्रामणी (masc., यण्), सुधी and यवक्री (masc., इयङ्);
//!   a neuter ई-stem shortens to इ (1.2.47). See `ii_stem_model`.
//!
//! ### इ-stem neuter (वारि)
//! - वारि, वारिणा, वारीणि; अस्थि, दधि, सक्थि, अक्षि take अनङ् (दध्ना).
//!
//! ### ऊ-stems, all three genders
//! - वधू (नदी), पुनर्भू (नदी with यण्), खलपू (masc., यण्), स्वयम्भू and भ्रू
//!   (उवङ्); a neuter ऊ-stem shortens to उ (1.2.47). See `uu_stem_model`.
//!
//! More patterns will be added as we encounter them in real SSQL code.

use crate::types::{Linga, Vachana, Vibhakti};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A complete declension table for a word (all 7 vibhaktis for one vachan)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclensionTable {
    pub pratipadika: String,
    pub vachana: Vachana,
    pub linga: Linga,
    pub forms: HashMap<Vibhakti, String>,
    /// The vocative (सम्बोधनम्, the eighth case). It is kept apart from
    /// `forms`, which are the forms a query can use: no place in a query
    /// takes a vocative. In the dual and plural it is the nominative; a
    /// singular paradigm sets its own.
    #[serde(default)]
    pub sambodhana: String,
}

impl DeclensionTable {
    pub fn new(pratipadika: String, vachana: Vachana, linga: Linga) -> Self {
        Self {
            sambodhana: pratipadika.clone(),
            pratipadika,
            vachana,
            linga,
            forms: HashMap::new(),
        }
    }
    
    pub fn add(&mut self, vibhakti: Vibhakti, form: String) {
        self.forms.insert(vibhakti, form);
    }
}

/// The paradigm of a masculine or feminine ऊ-stem (`uu_stem_model`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum UuModel {
    Nadi,
    NadiYan,
    Yan,
    Uvan,
}

/// The paradigm of a masculine or feminine ई-stem (`ii_stem_model`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum IiModel {
    Nadi,
    Lakshmi,
    Stri,
    Yan,
    Iyan,
}

/// The number of syllables in a word: its vowels, written or inherent.
fn syllable_count(word: &str) -> usize {
    let chars: Vec<char> = word.chars().collect();
    chars
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            ('\u{0904}'..='\u{0914}').contains(*c)
                || (('\u{0915}'..='\u{0939}').contains(*c) && chars.get(i + 1) != Some(&'\u{094D}'))
        })
        .count()
}

/// Main morphology engine
pub struct MorphologyEngine {
    /// In-memory cache for previously analyzed words
    cache: MorphologyCache,
}

/// The vowel before the final स् of a सकारान्त stem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SVowel { A, I, U }

/// An अस्/इस्/उस् stem's bases (see `MorphologyEngine::s_stem_bases`).
struct SStem {
    /// The stem without स्: मन, हवि, आयु.
    base: String,
    vowel: SVowel,
    /// Before a vowel ending: मनस, हविष, आयुष.
    before_vowel: String,
    /// Before भ्: मनो, हविर्, आयुर्.
    before_bh: String,
    /// The vowel lengthened: मना, हवी, आयू.
    long: String,
}

impl MorphologyEngine {
    pub fn new() -> Result<Self> {
        let cache = MorphologyCache::new()?;
        Ok(Self { cache })
    }
    
    /// Generate all vibhakti forms for a given प्रथमा form
    ///
    /// This is called during Pass 1 when we encounter a declaration.
    /// 
    /// Steps:
    /// 1. Check cache
    /// 2. Try pattern-based generation
    /// 3. Fall back to external API if needed
    /// 4. Update cache
    pub fn decline(&mut self, prathama_form: &str, vachana: Vachana) -> Result<DeclensionTable> {
        // Check cache first
        if let Some(table) = self.cache.get(prathama_form, None, vachana)? {
            return Ok(table);
        }
        
        // Determine linga and pattern from the ending
        let (linga, stem) = self.analyze_prathama_form(prathama_form, vachana)?;
        
        // Generate declension using pattern rules
        let table = self.generate_declension(&stem, linga, vachana)?;
        
        // Cache the result under the Prathama surface form
        self.cache.store(prathama_form, None, &table)?;
        
        Ok(table)
    }

    /// Generate declension forms for an explicit stem, gender, and vachana
    pub fn decline_with_gender(
        &mut self,
        stem: &str,
        gender: Linga,
        vachana: Vachana,
    ) -> Result<DeclensionTable> {
        // Direct generation without analyzing prathama form
        // We still cache it to avoid re-computation
        if let Some(table) = self.cache.get(stem, Some(gender), vachana)? {
            return Ok(table);
        }

        let table = self.generate_declension(stem, gender, vachana)?;
        self.cache.store(stem, Some(gender), &table)?;
        Ok(table)
    }

    /// Analyze a प्रथमा form to determine its linga and stem
    fn analyze_prathama_form(&self, form: &str, vachana: Vachana) -> Result<(Linga, String)> {
        match vachana {
            Vachana::Eka => self.analyze_singular_prathama(form),
            Vachana::Bahu => self.analyze_plural_prathama(form),
            Vachana::Dvi => anyhow::bail!("Dual number (द्विवचन) not yet supported for automatic analysis"),
        }
    }
    
    /// Analyze singular प्रथमा forms
    pub fn analyze_singular_prathama(&self, form: &str) -> Result<(Linga, String)> {
        // Masculine endings: -अः (excluding plural -आः)
        if form.ends_with('ः') && !form.ends_with("ाः") {
            let stem = form.trim_end_matches('ः').to_string();
            return Ok((Linga::Masculine, stem));
        }
        
        // Feminine endings: -आ, -ई
        if form.ends_with('ा') {
            let stem = form.trim_end_matches('ा').to_string();
            return Ok((Linga::Feminine, stem));
        }
        
        if form.ends_with('ी') {
            let stem = form.trim_end_matches('ी').to_string();
            return Ok((Linga::Feminine, stem));
        }
        
        // Neuter endings: -अम्
        if form.ends_with("म्") {
            let stem = form.trim_end_matches("म्").to_string();
            return Ok((Linga::Neuter, stem));
        }
        
        anyhow::bail!("Unable to determine linga for: {}", form)
    }
    
    /// Analyze plural प्रथमा forms
    pub fn analyze_plural_prathama(&self, form: &str) -> Result<(Linga, String)> {
        // Masculine plural: -आः
        if form.ends_with("ाः") {
            let stem = form.trim_end_matches("ाः").to_string();
            return Ok((Linga::Masculine, stem));
        }
        
        // Feminine plural: -आः
        if form.ends_with("ाः") {
            let stem = form.trim_end_matches("ाः").to_string();
            // Surface -आः is shared between masculine and feminine; explicit DDL gender disambiguates.
            return Ok((Linga::Feminine, stem));
        }
        
        // Neuter plural: -आनि
        if form.ends_with("ानि") {
            let stem = form.trim_end_matches("ानि").to_string();
            return Ok((Linga::Neuter, stem));
        }
        
        anyhow::bail!("Unable to determine linga for plural form: {}", form)
    }
    
    /// Generate complete declension table using pattern rules, then apply
    /// ṇatva to every न the declension added (the stem's own spelling is the
    /// declarer's and is left as written).
    fn generate_declension(
        &self,
        stem: &str,
        linga: Linga,
        vachana: Vachana,
    ) -> Result<DeclensionTable> {
        let mut table = self.generate_declension_forms(stem, linga, vachana)?;
        // The inflected part starts after the stem, or at the stem-final न
        // of an इन्/अन् stem, which the declension carries into its forms.
        let from = if stem.ends_with("न्") { stem.len() - "न्".len() } else { stem.len() };
        table.pratipadika = natva(&table.pratipadika, from);
        table.sambodhana = natva(&table.sambodhana, from);
        for form in table.forms.values_mut() {
            *form = natva(form, from);
        }
        Ok(table)
    }

    fn generate_declension_forms(
        &self,
        stem: &str,
        linga: Linga,
        vachana: Vachana,
    ) -> Result<DeclensionTable> {
        // ऊ-stems (internal issue 0006). A neuter stem shortens its final
        // vowel (1.2.47 ह्रस्वो नपुंसके प्रातिपदिकस्य) and is an उ-stem below.
        if stem.ends_with('ू') && linga != Linga::Neuter {
            return Ok(Self::decline_uu_stem(stem, linga, vachana));
        }

        // उ-ending stems decline the same distinctive way regardless of
        // gender (भानु masc./धेनु fem./मधु neut. all share the same
        // उ→ओ/औ/व् guṇa-vṛddhi pattern, just with different case-endings
        // per gender) - checked before the masculine-only special cases
        // below since it applies to all three genders. A neuter ऊ-stem comes
        // here shortened (1.2.47).
        if stem.ends_with('ु') || stem.ends_with('ू') {
            match (linga, vachana) {
                (Linga::Masculine, Vachana::Eka) => return self.decline_masculine_u_stem_singular(stem),
                (Linga::Masculine, Vachana::Bahu) => return self.decline_masculine_u_stem_plural(stem),
                (Linga::Feminine, Vachana::Eka) => return self.decline_feminine_u_stem_singular(stem),
                (Linga::Feminine, Vachana::Bahu) => return self.decline_feminine_u_stem_plural(stem),
                (Linga::Neuter, Vachana::Eka) => return self.decline_neuter_u_stem_singular(stem),
                (Linga::Neuter, Vachana::Bahu) => return self.decline_neuter_u_stem_plural(stem),
                (Linga::Neuter, Vachana::Dvi) => {
                    let base = stem.trim_end_matches(['ु', 'ू']);
                    return Ok(Self::dual_table(Linga::Neuter, format!("{}ुनी", base), format!("{}ुभ्याम्", base), format!("{}ुनोः", base)));
                }
                (_, Vachana::Dvi) => {
                    let base = stem.trim_end_matches(['ु', 'ू']);
                    return Ok(Self::dual_table(linga, format!("{}ू", base), format!("{}ुभ्याम्", base), format!("{}्वोः", base)));
                }
            }
        }

        // ई-stems (internal issue 0009). A neuter stem shortens its final
        // vowel (1.2.47) and is a neuter इ-stem.
        if stem.ends_with('ी') && linga != Linga::Neuter {
            return Self::decline_ii_stem(stem, linga, vachana);
        }
        if linga == Linga::Neuter && (stem.ends_with('ि') || stem.ends_with('ी')) {
            return Ok(Self::decline_neuter_i_stem(stem, vachana));
        }

        // इ-stems: masculine (अग्नि-model) and feminine (मति-model).
        if stem.ends_with('ि') {
            return match (linga, vachana) {
                (Linga::Masculine, Vachana::Eka) => Ok(self.decline_masculine_i_stem_singular(stem)),
                (Linga::Masculine, Vachana::Bahu) => Ok(self.decline_masculine_i_stem_plural(stem)),
                (Linga::Feminine, Vachana::Eka) => Ok(self.decline_feminine_i_stem_singular(stem)),
                (Linga::Feminine, Vachana::Bahu) => Ok(self.decline_feminine_i_stem_plural(stem)),
                (Linga::Masculine | Linga::Feminine, Vachana::Dvi) => {
                    let base = stem.trim_end_matches('ि');
                    Ok(Self::dual_table(linga, format!("{}ी", base), format!("{}िभ्याम्", base), format!("{}्योः", base)))
                }
                (Linga::Neuter, _) => unreachable!("neuter इ-stems are declined above"),
            };
        }

        // Neuter अन्-stems (नामन्-model; कर्मन्-model after a conjunct in म/व).
        if linga == Linga::Neuter && stem.ends_with("न्") && !stem.ends_with("िन्") {
            return Ok(match vachana {
                Vachana::Eka => self.decline_neuter_an_stem_singular(stem),
                Vachana::Bahu => self.decline_neuter_an_stem_plural(stem),
                // 6.4.136 also allows नामनी; नाम्नी is used, as in the locative.
                Vachana::Dvi => {
                    let (middle, weak) = Self::an_stem_bases(stem);
                    Self::dual_table(Linga::Neuter, format!("{}ी", weak), format!("{}भ्याम्", middle), format!("{}ोः", weak))
                }
            });
        }

        // सकारान्त stems: अस्, इस्, उस् (मनस्, हविस्, आयुस्; चन्द्रमस्,
        // अप्सरस्, दीर्घायुस्).
        if let Some(bases) = Self::s_stem_bases(stem) {
            return Ok(Self::decline_s_stem(&bases, linga, vachana));
        }

        // Any other consonant-final stem, or a vowel this engine has no
        // paradigm for, is an error rather than a guessed form.
        let supported = stem.ends_with("िन्") && linga == Linga::Masculine
            || stem.ends_with('ृ') && linga == Linga::Masculine
            || stem.ends_with('ा') && linga == Linga::Feminine
            || stem.chars().last().map_or(false, |c| ('\u{0915}'..='\u{0939}').contains(&c));
        if !supported {
            anyhow::bail!(
                "The declension of stem `{}` ({:?}) is not supported yet; declare an अ-, आ-, इ-, ई-, उ-, ऊ-, ऋ-, इन्-, अन्- or अस्/इस्/उस्-stem",
                stem, linga
            );
        }

        // Check for special stem endings first
        if linga == Linga::Masculine {
            if stem.ends_with("िन्") {
                 match vachana {
                     Vachana::Eka => return self.decline_masculine_in_stem_singular(stem),
                     Vachana::Bahu => return self.decline_masculine_in_stem_plural(stem),
                     Vachana::Dvi => {
                         let base = stem.trim_end_matches("िन्");
                         return Ok(Self::dual_table(linga, format!("{}िनौ", base), format!("{}िभ्याम्", base), format!("{}िनोः", base)));
                     }
                 }
            }
            if stem.ends_with("ृ") { // R-stem
                 match vachana {
                     Vachana::Eka => return self.decline_masculine_r_stem_singular(stem),
                     Vachana::Bahu => return self.decline_masculine_r_stem_plural(stem),
                     Vachana::Dvi => {
                         let base = stem.trim_end_matches("ृ");
                         return Ok(Self::dual_table(linga, format!("{}ारौ", base), format!("{}ृभ्याम्", base), format!("{}्रोः", base)));
                     }
                 }
            }
        }

        match (linga, vachana) {
            (Linga::Masculine, Vachana::Eka) => self.decline_masculine_singular(stem),
            (Linga::Masculine, Vachana::Bahu) => self.decline_masculine_plural(stem),
            (Linga::Feminine, Vachana::Eka) => self.decline_feminine_singular(stem),
            (Linga::Feminine, Vachana::Bahu) => self.decline_feminine_plural(stem),
            (Linga::Neuter, Vachana::Eka) => self.decline_neuter_singular(stem),
            (Linga::Neuter, Vachana::Bahu) => self.decline_neuter_plural(stem),
            (Linga::Masculine, Vachana::Dvi) => Ok(Self::dual_table(linga, format!("{}ौ", stem), format!("{}ाभ्याम्", stem), format!("{}योः", stem))),
            (Linga::Feminine | Linga::Neuter, Vachana::Dvi) => {
                let base = stem.trim_end_matches('ा');
                Ok(Self::dual_table(linga, format!("{}े", base), format!("{}ाभ्याम्", base), format!("{}योः", base)))
            }
        }
    }

    /// Which of the three ऊ-stem paradigms a masculine or feminine stem takes.
    ///
    /// - **उवङ्** (स्वयम्भू, भ्रू): before a vowel ending ऊ becomes उव्
    ///   (6.4.77). Taken by a one-syllable stem, and by a stem ending in the
    ///   root भू (6.4.85 न भूसुधियोः) except वर्षाभू (6.4.84) and पुनर्भू,
    ///   दृन्भू, करभू, कारभू (vārttika), which take यण्. A masculine stem whose
    ///   ऊ follows a conjunct takes it too (6.4.82-83 hold only without one).
    /// - **यण्, masculine** (खलपू): ऊ becomes व् before a vowel ending
    ///   (6.4.83 ओः सुपि). Every other masculine stem. A masculine ऊ-stem is
    ///   taken to end in a root (क्विप्), as nearly all do.
    /// - **नदी** (वधू, चमू, श्वश्रू): every other feminine stem, a noun naming a
    ///   woman or a feminine thing (1.4.3 यू स्त्र्याख्यौ नदी).
    /// - **नदी with यण्** (पुनर्भू, feminine): the -भू words that take यण्. The
    ///   यण् is a rule of the stem, so it holds before अम् and शस् too
    ///   (पुनर्भ्वम्, पुनर्भ्वः), where वधू has वधूम्, वधूः (6.1.107, 6.1.102).
    ///
    /// A word ending in भ्रू (सुभ्रू) takes उवङ् as भ्रू does (6.4.77).
    ///
    /// The उवङ् stems may also take some नदी forms (1.4.5-6); as for मति and
    /// धेनु, the forms without them are used.
    ///
    /// Spelling cannot show a stem that is not a root in the masculine (हूहू,
    /// अतिचमू), or a root or an agent noun in the feminine (प्रसू; खलपू said
    /// of a woman); these get the default of their gender (internal issue
    /// 0006).
    fn uu_stem_model(stem: &str, linga: Linga) -> UuModel {
        const YAN_BHU: [&str; 5] = ["वर्षाभू", "पुनर्भू", "दृन्भू", "करभू", "कारभू"];
        let chars: Vec<char> = stem.chars().collect();
        let syllables = syllable_count(stem);
        let ends_in_bhu = stem.ends_with("भू") && !YAN_BHU.iter().any(|w| stem.ends_with(w));
        let after_conjunct = chars.len() >= 3 && chars[chars.len() - 3] == '\u{094D}';
        if syllables == 1 || ends_in_bhu || stem.ends_with("भ्रू") || (linga == Linga::Masculine && after_conjunct) {
            UuModel::Uvan
        } else if linga == Linga::Masculine {
            UuModel::Yan
        } else if YAN_BHU.iter().any(|w| stem.ends_with(w)) {
            UuModel::NadiYan
        } else {
            UuModel::Nadi
        }
    }

    /// A masculine or feminine ऊ-stem: वधू (नदी), खलपू (यण्), स्वयम्भू and
    /// भ्रू (उवङ्).
    fn decline_uu_stem(stem: &str, linga: Linga, vachana: Vachana) -> DeclensionTable {
        let model = Self::uu_stem_model(stem, linga);
        let base = stem.trim_end_matches('ू');
        // The base before a vowel ending: वध्व्-, खलप्व्-, स्वयम्भुव्-.
        let weak = match model {
            UuModel::Uvan => format!("{}ुव", base),
            UuModel::Yan | UuModel::Nadi | UuModel::NadiYan => format!("{}्व", base),
        };
        let nominative_singular = format!("{}ः", stem);
        if vachana == Vachana::Dvi {
            return Self::dual_table(linga, format!("{}ौ", weak), format!("{}भ्याम्", stem), format!("{}ोः", weak));
        }
        let rows: [(Vibhakti, String); 7] = match (model, vachana) {
            (UuModel::Nadi | UuModel::NadiYan, Vachana::Eka) => [
                (Vibhakti::Prathama, nominative_singular.clone()),
                (Vibhakti::Dvitiya, if model == UuModel::NadiYan { format!("{}म्", weak) } else { format!("{}म्", stem) }),
                (Vibhakti::Tritiya, format!("{}ा", weak)),
                (Vibhakti::Chaturthi, format!("{}ै", weak)),
                (Vibhakti::Panchami, format!("{}ाः", weak)),
                (Vibhakti::Shashthi, format!("{}ाः", weak)),
                (Vibhakti::Saptami, format!("{}ाम्", weak)),
            ],
            (UuModel::Nadi | UuModel::NadiYan, _) => [
                (Vibhakti::Prathama, format!("{}ः", weak)),
                (Vibhakti::Dvitiya, if model == UuModel::NadiYan { format!("{}ः", weak) } else { format!("{}ः", stem) }),
                (Vibhakti::Tritiya, format!("{}भिः", stem)),
                (Vibhakti::Chaturthi, format!("{}भ्यः", stem)),
                (Vibhakti::Panchami, format!("{}भ्यः", stem)),
                (Vibhakti::Shashthi, format!("{}नाम्", stem)),
                (Vibhakti::Saptami, format!("{}षु", stem)),
            ],
            (_, Vachana::Eka) => [
                (Vibhakti::Prathama, nominative_singular.clone()),
                (Vibhakti::Dvitiya, format!("{}म्", weak)),
                (Vibhakti::Tritiya, format!("{}ा", weak)),
                (Vibhakti::Chaturthi, format!("{}े", weak)),
                (Vibhakti::Panchami, format!("{}ः", weak)),
                (Vibhakti::Shashthi, format!("{}ः", weak)),
                (Vibhakti::Saptami, format!("{}ि", weak)),
            ],
            (_, _) => [
                (Vibhakti::Prathama, format!("{}ः", weak)),
                (Vibhakti::Dvitiya, format!("{}ः", weak)),
                (Vibhakti::Tritiya, format!("{}भिः", stem)),
                (Vibhakti::Chaturthi, format!("{}भ्यः", stem)),
                (Vibhakti::Panchami, format!("{}भ्यः", stem)),
                (Vibhakti::Shashthi, format!("{}ाम्", weak)),
                (Vibhakti::Saptami, format!("{}षु", stem)),
            ],
        };
        let mut table = DeclensionTable::new(rows[0].1.clone(), vachana, linga);
        for (vibhakti, form) in rows {
            table.add(vibhakti, form);
        }
        // A नदी shortens its vowel in the vocative singular (7.3.107 हे वधु);
        // the others keep the nominative (हे खलपूः, हे स्वयम्भूः).
        if matches!(model, UuModel::Nadi | UuModel::NadiYan) && vachana == Vachana::Eka {
            table.sambodhana = format!("{}ु", base);
        }
        table
    }

    /// A dual has three forms: the nominative and accusative; the
    /// instrumental, dative and ablative; the genitive and locative.
    fn dual_table(linga: Linga, nominative: String, instrumental: String, genitive: String) -> DeclensionTable {
        let mut table = DeclensionTable::new(nominative.clone(), Vachana::Dvi, linga);
        table.add(Vibhakti::Prathama, nominative.clone());
        table.add(Vibhakti::Dvitiya, nominative);
        table.add(Vibhakti::Tritiya, instrumental.clone());
        table.add(Vibhakti::Chaturthi, instrumental.clone());
        table.add(Vibhakti::Panchami, instrumental);
        table.add(Vibhakti::Shashthi, genitive.clone());
        table.add(Vibhakti::Saptami, genitive);
        table
    }

    /// Masculine R-stem singular (e.g., भोक्तृ -> भोक्ता)
    fn decline_masculine_r_stem_singular(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches("ृ");
        
        // Nom Sg: Base + ā (ा)
        // e.g. Bhokt + ā = Bhoktā
        let pratipadika = format!("{}ा", base);
        
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ारम्", base));
        table.add(Vibhakti::Tritiya, format!("{}्रा", base));
        table.add(Vibhakti::Chaturthi, format!("{}्रे", base));
        
        // Panchami/Shashthi: Base + uḥ (ुः)
        table.add(Vibhakti::Panchami, format!("{}ुः", base));
        table.add(Vibhakti::Shashthi, format!("{}ुः", base));
        
        table.add(Vibhakti::Saptami, format!("{}रि", base));
        table.sambodhana = format!("{}ः", base); // 7.3.110 guṇa: हे भोक्तः
        
        Ok(table)
    }

    /// Masculine R-stem plural
    fn decline_masculine_r_stem_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches("ृ");
        let pratipadika = format!("{}ारः", base); // Bhoktāraḥ
        
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ॄन्", base));
        table.add(Vibhakti::Tritiya, format!("{}ृभिः", base)); // Stem (with r) + bhih

        
        table.add(Vibhakti::Chaturthi, format!("{}ृभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}ृभ्यः", base));
        
        table.add(Vibhakti::Shashthi, format!("{}ॄनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}ृषु", base));
        
        Ok(table)
    }
    
    /// Masculine In-stem singular (e.g., विक्रयाधिकारिन् -> विक्रयाधिकारी)
    fn decline_masculine_in_stem_singular(&self, stem: &str) -> Result<DeclensionTable> {
        // Strip the final 'in' (िन्) to get consonent-ending base
        // stem "....in" (inv)
        let base = stem.trim_end_matches("िन्").trim_end(); 
        
        // Nom Sg: Base + ī (ी)
        let pratipadika = format!("{}ी", base); 
        
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, pratipadika.clone());

        let na = "न";

        table.add(Vibhakti::Dvitiya, format!("{}ि{}म्", base, na));
        table.add(Vibhakti::Tritiya, format!("{}ि{}ा", base, na));
        table.add(Vibhakti::Chaturthi, format!("{}ि{}े", base, na));
        table.add(Vibhakti::Panchami, format!("{}ि{}ः", base, na));
        table.add(Vibhakti::Shashthi, format!("{}ि{}ः", base, na));
        table.add(Vibhakti::Saptami, format!("{}ि{}ि", base, na));
        table.sambodhana = format!("{}िन्", base); // 8.2.8 न ङिसम्बुद्ध्योः: हे स्वामिन्

        Ok(table)
    }

    /// Masculine In-stem plural
    fn decline_masculine_in_stem_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches("िन्").trim_end();
        
        // Nom Pl: Base + inaḥ / iṇaḥ
        let suffix_nah = "िनः";
        let pratipadika = format!("{}{}", base, suffix_nah);
        
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, pratipadika.clone()); // Assuming Nom Pl is used as Label

        // Dvitiya Plural: same surface form as Prathama for this class.
        table.add(Vibhakti::Dvitiya, pratipadika.clone());

        // Tritiya Plural: Base + ibhiḥ
        table.add(Vibhakti::Tritiya, format!("{}िभिः", base));
        
        // Shashthi: Base + inām / iṇām
        let suffix_nam = "िनाम्";
        table.add(Vibhakti::Shashthi, format!("{}{}", base, suffix_nam));

        // Chaturthi/Panchami: Base + ibhyaḥ
        table.add(Vibhakti::Chaturthi, format!("{}िभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}िभ्यः", base));

        // Saptami: Base + iṣu
        table.add(Vibhakti::Saptami, format!("{}िषु", base));

        Ok(table)
    }

    /// Masculine U-stem singular (e.g., भानु -> भानुः, "sun")
    fn decline_masculine_u_stem_singular(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}ुः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Masculine);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ुम्", base));
        table.add(Vibhakti::Tritiya, format!("{}ुना", base));
        table.add(Vibhakti::Chaturthi, format!("{}वे", base));
        table.add(Vibhakti::Panchami, format!("{}ोः", base));
        table.add(Vibhakti::Shashthi, format!("{}ोः", base));
        table.add(Vibhakti::Saptami, format!("{}ौ", base));
        table.sambodhana = format!("{}ो", base); // 7.3.108 ह्रस्वस्य गुणः: हे भानो

        Ok(table)
    }

    /// Masculine U-stem plural
    fn decline_masculine_u_stem_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}वः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Masculine);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ून्", base));
        table.add(Vibhakti::Tritiya, format!("{}ुभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ूनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}ुषु", base));

        Ok(table)
    }

    /// Feminine U-stem singular (e.g., धेनु -> धेनुः, "cow")
    fn decline_feminine_u_stem_singular(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}ुः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Feminine);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ुम्", base));
        table.add(Vibhakti::Tritiya, format!("{}्वा", base));
        // Where 1.4.6 allows both, the non-नदी forms (धेनवे, धेनोः, धेनौ).
        table.add(Vibhakti::Chaturthi, format!("{}वे", base));
        table.add(Vibhakti::Panchami, format!("{}ोः", base));
        table.add(Vibhakti::Shashthi, format!("{}ोः", base));
        table.add(Vibhakti::Saptami, format!("{}ौ", base));
        table.sambodhana = format!("{}ो", base); // हे धेनो

        Ok(table)
    }

    /// Feminine U-stem plural
    fn decline_feminine_u_stem_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}वः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Feminine);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, format!("{}ूः", base));
        table.add(Vibhakti::Tritiya, format!("{}ुभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ूनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}ुषु", base));

        Ok(table)
    }

    /// Neuter U-stem singular (e.g., मधु -> मधु, "honey")
    fn decline_neuter_u_stem_singular(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}ु", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Neuter);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, pratipadika.clone());
        table.add(Vibhakti::Tritiya, format!("{}ुना", base));
        table.add(Vibhakti::Chaturthi, format!("{}ुने", base));
        table.add(Vibhakti::Panchami, format!("{}ुनः", base));
        table.add(Vibhakti::Shashthi, format!("{}ुनः", base));
        table.add(Vibhakti::Saptami, format!("{}ुनि", base));

        Ok(table)
    }

    /// Neuter U-stem plural (e.g., विक्रयणवस्तु -> विक्रयणवस्तूनि, "sale item")
    fn decline_neuter_u_stem_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = stem.trim_end_matches(['ु', 'ू']);
        let pratipadika = format!("{}ूनि", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Neuter);

        table.add(Vibhakti::Prathama, pratipadika.clone());
        table.add(Vibhakti::Dvitiya, pratipadika.clone());
        table.add(Vibhakti::Tritiya, format!("{}ुभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}ुभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ूनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}ुषु", base));

        Ok(table)
    }

    /// The model of a masculine or feminine ई-stem, chosen from its
    /// spelling:
    ///
    /// - **नदी** (नदी, वस्तुसूची): a feminine in ङीप्/ङीष्/ङीन्. The case
    ///   ending सु is dropped after it (6.1.68), so the nominative is नदी.
    /// - **लक्ष्मी** (अवी, तरी, तन्त्री, लक्ष्मी): feminines not made with ङी,
    ///   so सु stays (लक्ष्मीः); every other form is a नदी form.
    /// - **स्त्री** and a feminine compound ending in it: a नदी that takes
    ///   इयङ् before a vowel (6.4.79): स्त्रियम्, स्त्रियै, स्त्रियः. 6.4.80
    ///   also allows स्त्रीम्, स्त्रीः; the इयङ् forms are used. `शस्त्री`
    ///   ("knife", शस्त्र + ङीष्) is a नदी.
    /// - **इयङ्** (6.4.77): a one-syllable stem (श्री, धी, ह्री, नी); a stem
    ///   ending in a root with a conjunct (यवक्री, सुश्री: क्री, श्री, प्री,
    ///   ह्री), since the conjunct must be the root's own; and सुधी (6.4.85 न
    ///   भूसुधियोः). Such a feminine is not a नदी (1.4.4), so it keeps सु
    ///   (श्रीः) and the vocative is the nominative; 1.4.5-6 also allow नदी
    ///   forms (श्रियै, श्रीणाम्), and as for भ्रू the forms without them are
    ///   used.
    /// - **यण्** (6.4.82): a root in ई after a prefix or a kāraka, in either
    ///   gender (ग्रामणी, सेनानी, अग्रणी, उन्नी, प्रणी, निर्णी, प्रधी). After
    ///   any other first member the vārttika on 6.4.82 gives इयङ्
    ///   (शुद्धधियौ), so only these are listed.
    ///
    /// After the root नी the locative singular is -आम् (7.3.116
    /// ङेराम्नद्याम्नीभ्यः): ग्रामण्याम्, नियाम्.
    ///
    /// Any other masculine is refused: a masculine word in ई is almost always
    /// the nominative of an इन्-stem (स्वामी, कर्मचारी, मन्त्री), whose forms
    /// are different (स्वामिनम्). A feminine compound on a root not listed
    /// here (प्रधी said of a woman, शुद्धधी) is declined as नदी (internal
    /// issue 0009).
    fn ii_stem_model(stem: &str, linga: Linga) -> Result<IiModel> {
        const LAKSHMI: [&str; 4] = ["अवी", "तरी", "तन्त्री", "लक्ष्मी"];
        const YAN: [&str; 7] = ["ग्रामणी", "सेनानी", "अग्रणी", "उन्नी", "प्रणी", "निर्णी", "प्रधी"];
        const CONJUNCT_ROOTS: [&str; 4] = ["क्री", "श्री", "प्री", "ह्री"];
        let feminine = linga == Linga::Feminine;
        Ok(if feminine && stem.ends_with("स्त्री") && !stem.ends_with("शस्त्री") {
            IiModel::Stri
        } else if syllable_count(stem) == 1 {
            IiModel::Iyan
        } else if YAN.iter().any(|w| stem.ends_with(w)) {
            IiModel::Yan
        } else if stem.ends_with("सुधी") || CONJUNCT_ROOTS.iter().any(|w| stem.ends_with(w)) {
            IiModel::Iyan
        } else if feminine && (LAKSHMI.contains(&stem) || stem.ends_with("लक्ष्मी") || stem.ends_with("तन्त्री")) {
            IiModel::Lakshmi
        } else if feminine {
            IiModel::Nadi
        } else {
            let base = stem.trim_end_matches('ी');
            anyhow::bail!(
                "`{stem}` is not declined as a masculine ई-stem: a masculine word in ई is \
                 almost always the nominative of an इन्-stem. If it is, declare the stem \
                 `{base}िन्`. Only a root in ई is \
                 declined as a masculine ई-stem: one syllable (`नी`), or `ग्रामणी`, \
                 `सेनानी`, `अग्रणी`, `उन्नी`, `प्रणी`, `निर्णी`, `प्रधी`, `सुधी`, or a \
                 word ending in `क्री`, `श्री`, `प्री` or `ह्री`"
            )
        })
    }

    /// A masculine or feminine ई-stem: नदी, लक्ष्मी, स्त्री (नदी), श्री and
    /// सुधी (इयङ्), ग्रामणी (यण्).
    fn decline_ii_stem(stem: &str, linga: Linga, vachana: Vachana) -> Result<DeclensionTable> {
        let model = Self::ii_stem_model(stem, linga)?;
        let base = stem.trim_end_matches('ी');
        // The base before a vowel ending: नद्-, स्त्रिय्-, श्रिय्-, ग्रामण्-.
        let weak = match model {
            IiModel::Stri | IiModel::Iyan => format!("{}िय", base),
            IiModel::Nadi | IiModel::Lakshmi | IiModel::Yan => format!("{}्य", base),
        };
        let nadi = matches!(model, IiModel::Nadi | IiModel::Lakshmi | IiModel::Stri);
        if vachana == Vachana::Dvi {
            return Ok(Self::dual_table(linga, format!("{}ौ", weak), format!("{}भ्याम्", stem), format!("{}ोः", weak)));
        }
        let nominative_singular = if matches!(model, IiModel::Nadi | IiModel::Stri) {
            stem.to_string()
        } else {
            format!("{}ः", stem)
        };
        // The accusative keeps ई in नदी and लक्ष्मी (6.1.107, 6.1.102).
        let (accusative_singular, accusative_plural) = if matches!(model, IiModel::Nadi | IiModel::Lakshmi) {
            (format!("{}म्", stem), format!("{}ः", stem))
        } else {
            (format!("{}म्", weak), format!("{}ः", weak))
        };
        let after_ni = stem.ends_with("नी") || stem.ends_with("णी");
        let rows: [(Vibhakti, String); 7] = match (nadi, vachana) {
            (true, Vachana::Eka) => [
                (Vibhakti::Prathama, nominative_singular),
                (Vibhakti::Dvitiya, accusative_singular),
                (Vibhakti::Tritiya, format!("{}ा", weak)),
                (Vibhakti::Chaturthi, format!("{}ै", weak)),
                (Vibhakti::Panchami, format!("{}ाः", weak)),
                (Vibhakti::Shashthi, format!("{}ाः", weak)),
                (Vibhakti::Saptami, format!("{}ाम्", weak)),
            ],
            (true, _) => [
                (Vibhakti::Prathama, format!("{}ः", weak)),
                (Vibhakti::Dvitiya, accusative_plural),
                (Vibhakti::Tritiya, format!("{}भिः", stem)),
                (Vibhakti::Chaturthi, format!("{}भ्यः", stem)),
                (Vibhakti::Panchami, format!("{}भ्यः", stem)),
                (Vibhakti::Shashthi, format!("{}नाम्", stem)),
                (Vibhakti::Saptami, format!("{}षु", stem)),
            ],
            (false, Vachana::Eka) => [
                (Vibhakti::Prathama, nominative_singular),
                (Vibhakti::Dvitiya, accusative_singular),
                (Vibhakti::Tritiya, format!("{}ा", weak)),
                (Vibhakti::Chaturthi, format!("{}े", weak)),
                (Vibhakti::Panchami, format!("{}ः", weak)),
                (Vibhakti::Shashthi, format!("{}ः", weak)),
                (Vibhakti::Saptami, if after_ni { format!("{}ाम्", weak) } else { format!("{}ि", weak) }),
            ],
            (false, _) => [
                (Vibhakti::Prathama, format!("{}ः", weak)),
                (Vibhakti::Dvitiya, accusative_plural),
                (Vibhakti::Tritiya, format!("{}भिः", stem)),
                (Vibhakti::Chaturthi, format!("{}भ्यः", stem)),
                (Vibhakti::Panchami, format!("{}भ्यः", stem)),
                (Vibhakti::Shashthi, format!("{}ाम्", weak)),
                (Vibhakti::Saptami, format!("{}षु", stem)),
            ],
        };
        let mut table = DeclensionTable::new(rows[0].1.clone(), vachana, linga);
        for (vibhakti, form) in rows {
            table.add(vibhakti, form);
        }
        // A नदी shortens its vowel in the vocative singular (7.3.107 हे नदि,
        // हे लक्ष्मि, हे स्त्रि); the others keep the nominative (हे श्रीः,
        // हे ग्रामणीः).
        if nadi && vachana == Vachana::Eka {
            table.sambodhana = format!("{}ि", base);
        }
        Ok(table)
    }

    /// A neuter इ-stem (वारि: वारि, वारिणा, वारिणे, वारिणः, वारिणि; वारीणि,
    /// वारीणाम्), or a neuter ई-stem, which shortens to इ (1.2.47). अस्थि,
    /// दधि, सक्थि and अक्षि take अनङ् before a vowel from the instrumental on
    /// (7.1.75): दध्ना, दध्ने, दध्नः, दध्नि, दध्नोः, दध्नाम्; 6.4.136 also
    /// allows दधनि, and दध्नि is used. 7.3.108 allows हे वारे as well; the
    /// vocative is the nominative, as for मधु.
    fn decline_neuter_i_stem(stem: &str, vachana: Vachana) -> DeclensionTable {
        // After a first member in अ or आ, अस्थि and अक्षि are spelled -ास्थि,
        // -ाक्षि (परमास्थि).
        const ANAN: [&str; 6] = ["अस्थि", "दधि", "सक्थि", "अक्षि", "ास्थि", "ाक्षि"];
        let base = stem.trim_end_matches(['ि', 'ी']);
        let short = format!("{}ि", base);
        let anan = ANAN.iter().any(|w| short.ends_with(w));
        // The base before a vowel ending from the instrumental on.
        let oblique = if anan { format!("{}्न", base) } else { format!("{}िन", base) };
        let rows: [(Vibhakti, String); 7] = match vachana {
            Vachana::Eka => [
                (Vibhakti::Prathama, short.clone()),
                (Vibhakti::Dvitiya, short.clone()),
                (Vibhakti::Tritiya, format!("{}ा", oblique)),
                (Vibhakti::Chaturthi, format!("{}े", oblique)),
                (Vibhakti::Panchami, format!("{}ः", oblique)),
                (Vibhakti::Shashthi, format!("{}ः", oblique)),
                (Vibhakti::Saptami, format!("{}ि", oblique)),
            ],
            Vachana::Dvi => {
                return Self::dual_table(Linga::Neuter, format!("{}िनी", base), format!("{}भ्याम्", short), format!("{}ोः", oblique));
            }
            Vachana::Bahu => [
                (Vibhakti::Prathama, format!("{}ीनि", base)),
                (Vibhakti::Dvitiya, format!("{}ीनि", base)),
                (Vibhakti::Tritiya, format!("{}भिः", short)),
                (Vibhakti::Chaturthi, format!("{}भ्यः", short)),
                (Vibhakti::Panchami, format!("{}भ्यः", short)),
                (Vibhakti::Shashthi, if anan { format!("{}ाम्", oblique) } else { format!("{}ीनाम्", base) }),
                (Vibhakti::Saptami, format!("{}षु", short)),
            ],
        };
        let mut table = DeclensionTable::new(rows[0].1.clone(), vachana, Linga::Neuter);
        for (vibhakti, form) in rows {
            table.add(vibhakti, form);
        }
        table
    }

    /// Masculine singular declension (-अः pattern like छात्रः, रामः)
    fn decline_masculine_singular(&self, stem: &str) -> Result<DeclensionTable> {
        // If stem already ends with Visarga, assume it is full form
        let base = if stem.ends_with('ः') {
            stem.trim_end_matches('ः')
        } else {
            stem
        };
        
        let pratipadika = format!("{}ः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, format!("{}ः", base));
        table.add(Vibhakti::Dvitiya, format!("{}म्", base));
        table.add(Vibhakti::Tritiya, format!("{}ेन", base));
        table.add(Vibhakti::Chaturthi, format!("{}ाय", base));
        table.add(Vibhakti::Panchami, format!("{}ात्", base));
        table.add(Vibhakti::Shashthi, format!("{}स्य", base));
        table.add(Vibhakti::Saptami, format!("{}े", base));
        table.sambodhana = base.to_string(); // हे राम
        
        Ok(table)
    }
    
    /// Masculine plural declension (-आः pattern)
    fn decline_masculine_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let pratipadika = format!("{}ाः", stem);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Masculine);
        
        table.add(Vibhakti::Prathama, format!("{}ाः", stem));
        table.add(Vibhakti::Dvitiya, format!("{}ान्", stem));
        table.add(Vibhakti::Tritiya, format!("{}ैः", stem));
        table.add(Vibhakti::Chaturthi, format!("{}ेभ्यः", stem));
        table.add(Vibhakti::Panchami, format!("{}ेभ्यः", stem));
        table.add(Vibhakti::Shashthi, format!("{}ानाम्", stem));
        table.add(Vibhakti::Saptami, format!("{}ेषु", stem));
        
        Ok(table)
    }
    
    /// Feminine singular declension (-आ pattern like सीता, लता)
    fn decline_feminine_singular(&self, stem: &str) -> Result<DeclensionTable> {
        // If stem already ends with 'aa' (ा), remove it to get base
        let base = if stem.ends_with('ा') {
            stem.trim_end_matches('ा')
        } else {
            stem
        };

        let pratipadika = format!("{}ा", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Eka, Linga::Feminine);
        
        table.add(Vibhakti::Prathama, format!("{}ा", base));
        table.add(Vibhakti::Dvitiya, format!("{}ाम्", base));
        table.add(Vibhakti::Tritiya, format!("{}या", base));
        table.add(Vibhakti::Chaturthi, format!("{}ायै", base));
        table.add(Vibhakti::Panchami, format!("{}ायाः", base));
        table.add(Vibhakti::Shashthi, format!("{}ायाः", base));
        table.add(Vibhakti::Saptami, format!("{}ायाम्", base));
        table.sambodhana = format!("{}े", base); // 7.3.106 सम्बुद्धौ च: हे लते
        
        Ok(table)
    }
    
    /// Feminine plural declension  
    fn decline_feminine_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let base = if stem.ends_with('ा') {
            stem.trim_end_matches('ा')
        } else {
            stem
        };
        let pratipadika = format!("{}ाः", base);
        let mut table = DeclensionTable::new(pratipadika.clone(), Vachana::Bahu, Linga::Feminine);
        
        table.add(Vibhakti::Prathama, format!("{}ाः", base));
        table.add(Vibhakti::Dvitiya, format!("{}ाः", base));
        table.add(Vibhakti::Tritiya, format!("{}ाभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}ाभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}ाभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ानाम्", base));
        table.add(Vibhakti::Saptami, format!("{}ासु", base));
        
        Ok(table)
    }
    
    /// Neuter singular declension (-अम् pattern)
    fn decline_neuter_singular(&self, stem: &str) -> Result<DeclensionTable> {
        let mut table = DeclensionTable::new(format!("{}म्", stem), Vachana::Eka, Linga::Neuter);
        table.add(Vibhakti::Prathama, format!("{}म्", stem));
        table.add(Vibhakti::Dvitiya, format!("{}म्", stem));
        table.add(Vibhakti::Tritiya, format!("{}ेन", stem));
        table.add(Vibhakti::Chaturthi, format!("{}ाय", stem));
        table.add(Vibhakti::Panchami, format!("{}ात्", stem));
        table.add(Vibhakti::Shashthi, format!("{}स्य", stem));
        table.add(Vibhakti::Saptami, format!("{}े", stem));
        table.sambodhana = stem.to_string(); // हे फल
        Ok(table)
    }

    /// Neuter plural declension
    fn decline_neuter_plural(&self, stem: &str) -> Result<DeclensionTable> {
        let mut table = DeclensionTable::new(format!("{}ानि", stem), Vachana::Bahu, Linga::Neuter);
        table.add(Vibhakti::Prathama, format!("{}ानि", stem));
        table.add(Vibhakti::Dvitiya, format!("{}ानि", stem));
        table.add(Vibhakti::Tritiya, format!("{}ैः", stem));
        table.add(Vibhakti::Chaturthi, format!("{}ेभ्यः", stem));
        table.add(Vibhakti::Panchami, format!("{}ेभ्यः", stem));
        table.add(Vibhakti::Shashthi, format!("{}ानाम्", stem));
        table.add(Vibhakti::Saptami, format!("{}ेषु", stem));
        Ok(table)
    }

    /// Masculine इ-stem singular (अग्नि-model: अग्निः, अग्निना, अग्नये, अग्नेः, अग्नौ)
    fn decline_masculine_i_stem_singular(&self, stem: &str) -> DeclensionTable {
        let base = stem.trim_end_matches('ि');
        let mut table = DeclensionTable::new(format!("{}िः", base), Vachana::Eka, Linga::Masculine);
        table.add(Vibhakti::Prathama, format!("{}िः", base));
        table.add(Vibhakti::Dvitiya, format!("{}िम्", base));
        table.add(Vibhakti::Tritiya, format!("{}िना", base));
        table.add(Vibhakti::Chaturthi, format!("{}ये", base));
        table.add(Vibhakti::Panchami, format!("{}ेः", base));
        table.add(Vibhakti::Shashthi, format!("{}ेः", base));
        table.add(Vibhakti::Saptami, format!("{}ौ", base));
        table.sambodhana = format!("{}े", base); // 7.3.108: हे अग्ने
        table
    }

    /// Masculine इ-stem plural (अग्नयः, अग्नीन्, अग्निभिः, अग्नीनाम्, अग्निषु)
    fn decline_masculine_i_stem_plural(&self, stem: &str) -> DeclensionTable {
        let base = stem.trim_end_matches('ि');
        let mut table = DeclensionTable::new(format!("{}यः", base), Vachana::Bahu, Linga::Masculine);
        table.add(Vibhakti::Prathama, format!("{}यः", base));
        table.add(Vibhakti::Dvitiya, format!("{}ीन्", base));
        table.add(Vibhakti::Tritiya, format!("{}िभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}िभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}िभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ीनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}िषु", base));
        table
    }

    /// Feminine इ-stem singular (मति-model). Where 1.4.6 allows both, the
    /// non-नदी forms are used (मतये, मतेः, मतौ: the common śāstric forms,
    /// shared with the masculine), as for the feminine उ-stems.
    fn decline_feminine_i_stem_singular(&self, stem: &str) -> DeclensionTable {
        let base = stem.trim_end_matches('ि');
        let mut table = DeclensionTable::new(format!("{}िः", base), Vachana::Eka, Linga::Feminine);
        table.add(Vibhakti::Prathama, format!("{}िः", base));
        table.add(Vibhakti::Dvitiya, format!("{}िम्", base));
        table.add(Vibhakti::Tritiya, format!("{}्या", base));
        table.add(Vibhakti::Chaturthi, format!("{}ये", base));
        table.add(Vibhakti::Panchami, format!("{}ेः", base));
        table.add(Vibhakti::Shashthi, format!("{}ेः", base));
        table.add(Vibhakti::Saptami, format!("{}ौ", base));
        table.sambodhana = format!("{}े", base); // हे मते
        table
    }

    /// Feminine इ-stem plural (मतयः, मतीः, मतिभिः, मतीनाम्, मतिषु)
    fn decline_feminine_i_stem_plural(&self, stem: &str) -> DeclensionTable {
        let base = stem.trim_end_matches('ि');
        let mut table = DeclensionTable::new(format!("{}यः", base), Vachana::Bahu, Linga::Feminine);
        table.add(Vibhakti::Prathama, format!("{}यः", base));
        table.add(Vibhakti::Dvitiya, format!("{}ीः", base));
        table.add(Vibhakti::Tritiya, format!("{}िभिः", base));
        table.add(Vibhakti::Chaturthi, format!("{}िभ्यः", base));
        table.add(Vibhakti::Panchami, format!("{}िभ्यः", base));
        table.add(Vibhakti::Shashthi, format!("{}ीनाम्", base));
        table.add(Vibhakti::Saptami, format!("{}िषु", base));
        table
    }

    /// The bases of an अस्/इस्/उस् stem, or None for any other stem.
    fn s_stem_bases(stem: &str) -> Option<SStem> {
        let base = stem.strip_suffix("स्")?;
        let last = base.chars().last()?;
        let vowel = match last {
            'ि' => SVowel::I,
            'ु' => SVowel::U,
            c if ('\u{0915}'..='\u{0939}').contains(&c) => SVowel::A,
            _ => return None,
        };
        // Before a vowel ending the स् stays, and after इ/उ it is ष् (8.3.59).
        let before_vowel = match vowel {
            SVowel::A => format!("{}स", base),
            SVowel::I | SVowel::U => format!("{}ष", base),
        };
        // Before भ् the स् is रु (8.2.66); after अ it becomes ओ (6.1.114),
        // after इ/उ it is र्.
        let before_bh = match vowel {
            SVowel::A => format!("{}ो", base),
            SVowel::I | SVowel::U => format!("{}र्", base),
        };
        // The vowel lengthened: the masculine/feminine nominative of an
        // अस्-stem (6.4.14) and the nasalised neuter plural (7.1.72, 6.4.10).
        let long = match vowel {
            SVowel::A => format!("{}ा", base),
            SVowel::I => format!("{}ी", base.trim_end_matches('ि')),
            SVowel::U => format!("{}ू", base.trim_end_matches('ु')),
        };
        Some(SStem { base: base.to_string(), vowel, before_vowel, before_bh, long })
    }

    /// An अस्/इस्/उस् stem in one gender and number. The masculine and
    /// feminine share their endings; the neuter takes the neuter's nominative
    /// and accusative (मनः, मनसी, मनांसि).
    fn decline_s_stem(s: &SStem, linga: Linga, vachana: Vachana) -> DeclensionTable {
        let sibilant = if s.vowel == SVowel::A { "स" } else { "ष" };
        let v = &s.before_vowel;
        let bh = &s.before_bh;
        let neuter = linga == Linga::Neuter;
        let (nom, acc) = match vachana {
            Vachana::Eka if neuter => (format!("{}ः", s.base), format!("{}ः", s.base)),
            // चन्द्रमाः, but दीर्घायुः (only अस् lengthens, 6.4.14).
            Vachana::Eka if s.vowel == SVowel::A => (format!("{}ः", s.long), format!("{}म्", v)),
            Vachana::Eka => (format!("{}ः", s.base), format!("{}म्", v)),
            Vachana::Dvi if neuter => (format!("{}ी", v), format!("{}ी", v)),
            Vachana::Dvi => (format!("{}ौ", v), format!("{}ौ", v)),
            Vachana::Bahu if neuter => (format!("{}\u{902}{}ि", s.long, sibilant), format!("{}\u{902}{}ि", s.long, sibilant)),
            Vachana::Bahu => (format!("{}ः", v), format!("{}ः", v)),
        };
        let mut table = DeclensionTable::new(nom.clone(), vachana, linga);
        table.add(Vibhakti::Prathama, nom);
        table.add(Vibhakti::Dvitiya, acc);
        match vachana {
            Vachana::Eka => {
                table.add(Vibhakti::Tritiya, format!("{}ा", v));
                table.add(Vibhakti::Chaturthi, format!("{}े", v));
                table.add(Vibhakti::Panchami, format!("{}ः", v));
                table.add(Vibhakti::Shashthi, format!("{}ः", v));
                table.add(Vibhakti::Saptami, format!("{}ि", v));
            }
            Vachana::Dvi => {
                table.add(Vibhakti::Tritiya, format!("{}भ्याम्", bh));
                table.add(Vibhakti::Chaturthi, format!("{}भ्याम्", bh));
                table.add(Vibhakti::Panchami, format!("{}भ्याम्", bh));
                table.add(Vibhakti::Shashthi, format!("{}ोः", v));
                table.add(Vibhakti::Saptami, format!("{}ोः", v));
            }
            Vachana::Bahu => {
                table.add(Vibhakti::Tritiya, format!("{}भिः", bh));
                table.add(Vibhakti::Chaturthi, format!("{}भ्यः", bh));
                table.add(Vibhakti::Panchami, format!("{}भ्यः", bh));
                table.add(Vibhakti::Shashthi, format!("{}ाम्", v));
                // मनःसु, हविःषु (8.3.36 वा शरि; 8.3.59).
                table.add(Vibhakti::Saptami, format!("{}ः{}ु", s.base, sibilant));
            }
        }
        table
    }

    /// The two bases of a neuter अन्-stem: the strong/middle base (stem
    /// without the final न्, e.g. नाम) and the weak base before a vowel
    /// ending, where the अ of अन् is elided (6.4.134 अल्लोपोऽनः: नाम्न-)
    /// unless a conjunct ending in म्/व् precedes it (6.4.137: कर्मण-).
    fn an_stem_bases(stem: &str) -> (String, String) {
        let middle = stem.trim_end_matches("न्").to_string(); // नाम, कर्म
        let before: Vec<char> = middle.chars().collect();
        let conjunct_mv = before.len() >= 2
            && matches!(before[before.len() - 1], 'म' | 'व')
            && before[before.len() - 2] == '्';
        let weak = if conjunct_mv { format!("{}न", middle) } else { format!("{}्न", middle) };
        (middle, weak)
    }

    /// Neuter अन्-stem singular (नामन् → नाम, नाम्ना, नाम्ने, नाम्नः, नाम्नि).
    /// 6.4.136 also allows नामनि in the locative; नाम्नि is used.
    fn decline_neuter_an_stem_singular(&self, stem: &str) -> DeclensionTable {
        let (middle, weak) = Self::an_stem_bases(stem);
        let mut table = DeclensionTable::new(middle.clone(), Vachana::Eka, Linga::Neuter);
        table.add(Vibhakti::Prathama, middle.clone());
        table.add(Vibhakti::Dvitiya, middle);
        table.add(Vibhakti::Tritiya, format!("{}ा", weak));
        table.add(Vibhakti::Chaturthi, format!("{}े", weak));
        table.add(Vibhakti::Panchami, format!("{}ः", weak));
        table.add(Vibhakti::Shashthi, format!("{}ः", weak));
        table.add(Vibhakti::Saptami, format!("{}ि", weak));
        table
    }

    /// Neuter अन्-stem plural (नामानि, नामभिः, नामभ्यः, नाम्नाम्, नामसु)
    fn decline_neuter_an_stem_plural(&self, stem: &str) -> DeclensionTable {
        let (middle, weak) = Self::an_stem_bases(stem);
        let mut table = DeclensionTable::new(format!("{}ानि", middle), Vachana::Bahu, Linga::Neuter);
        table.add(Vibhakti::Prathama, format!("{}ानि", middle));
        table.add(Vibhakti::Dvitiya, format!("{}ानि", middle));
        table.add(Vibhakti::Tritiya, format!("{}भिः", middle));
        table.add(Vibhakti::Chaturthi, format!("{}भ्यः", middle));
        table.add(Vibhakti::Panchami, format!("{}भ्यः", middle));
        table.add(Vibhakti::Shashthi, format!("{}ाम्", weak));
        table.add(Vibhakti::Saptami, format!("{}सु", middle));
        table
    }
}

#[cfg(test)]
mod uu_stem_tests {
    use super::*;

    /// nom, acc, ins, dat, abl, gen, loc, voc of one number.
    fn row(engine: &mut MorphologyEngine, stem: &str, linga: Linga, vachana: Vachana) -> Vec<String> {
        let t = engine.decline_with_gender(stem, linga, vachana).unwrap();
        let mut out: Vec<String> = [
            Vibhakti::Prathama, Vibhakti::Dvitiya, Vibhakti::Tritiya, Vibhakti::Chaturthi,
            Vibhakti::Panchami, Vibhakti::Shashthi, Vibhakti::Saptami,
        ]
        .iter()
        .map(|v| t.forms[v].clone())
        .collect();
        out.push(t.sambodhana.clone());
        out
    }

    /// Every ऊ-stem model, all 24 forms, as reviewed against SK (2026-12-09).
    #[test]
    fn every_uu_stem_model() {
        use Linga::*;
        use Vachana::*;
        let mut e = MorphologyEngine::new().unwrap();
        let cases: &[(&str, Linga, Vachana, &str)] = &[
            ("वधू", Feminine, Eka, "वधूः वधूम् वध्वा वध्वै वध्वाः वध्वाः वध्वाम् वधु"),
            ("वधू", Feminine, Dvi, "वध्वौ वध्वौ वधूभ्याम् वधूभ्याम् वधूभ्याम् वध्वोः वध्वोः वध्वौ"),
            ("वधू", Feminine, Bahu, "वध्वः वधूः वधूभिः वधूभ्यः वधूभ्यः वधूनाम् वधूषु वध्वः"),
            ("श्वश्रू", Feminine, Bahu, "श्वश्र्वः श्वश्रूः श्वश्रूभिः श्वश्रूभ्यः श्वश्रूभ्यः श्वश्रूणाम् श्वश्रूषु श्वश्र्वः"),
            ("पुनर्भू", Feminine, Eka, "पुनर्भूः पुनर्भ्वम् पुनर्भ्वा पुनर्भ्वै पुनर्भ्वाः पुनर्भ्वाः पुनर्भ्वाम् पुनर्भु"),
            ("पुनर्भू", Feminine, Bahu, "पुनर्भ्वः पुनर्भ्वः पुनर्भूभिः पुनर्भूभ्यः पुनर्भूभ्यः पुनर्भूणाम् पुनर्भूषु पुनर्भ्वः"),
            ("भ्रू", Feminine, Eka, "भ्रूः भ्रुवम् भ्रुवा भ्रुवे भ्रुवः भ्रुवः भ्रुवि भ्रूः"),
            ("सुभ्रू", Feminine, Eka, "सुभ्रूः सुभ्रुवम् सुभ्रुवा सुभ्रुवे सुभ्रुवः सुभ्रुवः सुभ्रुवि सुभ्रूः"),
            ("भ्रू", Feminine, Bahu, "भ्रुवः भ्रुवः भ्रूभिः भ्रूभ्यः भ्रूभ्यः भ्रुवाम् भ्रूषु भ्रुवः"),
            ("खलपू", Masculine, Eka, "खलपूः खलप्वम् खलप्वा खलप्वे खलप्वः खलप्वः खलप्वि खलपूः"),
            ("खलपू", Masculine, Dvi, "खलप्वौ खलप्वौ खलपूभ्याम् खलपूभ्याम् खलपूभ्याम् खलप्वोः खलप्वोः खलप्वौ"),
            ("खलपू", Masculine, Bahu, "खलप्वः खलप्वः खलपूभिः खलपूभ्यः खलपूभ्यः खलप्वाम् खलपूषु खलप्वः"),
            ("वर्षाभू", Masculine, Eka, "वर्षाभूः वर्षाभ्वम् वर्षाभ्वा वर्षाभ्वे वर्षाभ्वः वर्षाभ्वः वर्षाभ्वि वर्षाभूः"),
            ("स्वयम्भू", Masculine, Eka, "स्वयम्भूः स्वयम्भुवम् स्वयम्भुवा स्वयम्भुवे स्वयम्भुवः स्वयम्भुवः स्वयम्भुवि स्वयम्भूः"),
            ("स्वयम्भू", Masculine, Bahu, "स्वयम्भुवः स्वयम्भुवः स्वयम्भूभिः स्वयम्भूभ्यः स्वयम्भूभ्यः स्वयम्भुवाम् स्वयम्भूषु स्वयम्भुवः"),
            ("लू", Masculine, Eka, "लूः लुवम् लुवा लुवे लुवः लुवः लुवि लूः"),
            ("कटप्रू", Masculine, Eka, "कटप्रूः कटप्रुवम् कटप्रुवा कटप्रुवे कटप्रुवः कटप्रुवः कटप्रुवि कटप्रूः"),
            ("खलपू", Neuter, Eka, "खलपु खलपु खलपुना खलपुने खलपुनः खलपुनः खलपुनि खलपु"),
        ];
        for (stem, linga, vachana, expected) in cases {
            let got = row(&mut e, stem, *linga, *vachana).join(" ");
            assert_eq!(&got, expected, "{} {:?} {:?}", stem, linga, vachana);
        }
    }

    /// Every ई-stem model and the neuter इ-stems, all 24 forms (internal
    /// issue 0009).
    #[test]
    fn every_ii_stem_model() {
        use Linga::*;
        use Vachana::*;
        let mut e = MorphologyEngine::new().unwrap();
        let cases: &[(&str, Linga, Vachana, &str)] = &[
            ("नदी", Feminine, Eka, "नदी नदीम् नद्या नद्यै नद्याः नद्याः नद्याम् नदि"),
            ("नदी", Feminine, Dvi, "नद्यौ नद्यौ नदीभ्याम् नदीभ्याम् नदीभ्याम् नद्योः नद्योः नद्यौ"),
            ("नदी", Feminine, Bahu, "नद्यः नदीः नदीभिः नदीभ्यः नदीभ्यः नदीनाम् नदीषु नद्यः"),
            ("लक्ष्मी", Feminine, Eka, "लक्ष्मीः लक्ष्मीम् लक्ष्म्या लक्ष्म्यै लक्ष्म्याः लक्ष्म्याः लक्ष्म्याम् लक्ष्मि"),
            ("लक्ष्मी", Feminine, Bahu, "लक्ष्म्यः लक्ष्मीः लक्ष्मीभिः लक्ष्मीभ्यः लक्ष्मीभ्यः लक्ष्मीणाम् लक्ष्मीषु लक्ष्म्यः"),
            ("तन्त्री", Feminine, Eka, "तन्त्रीः तन्त्रीम् तन्त्र्या तन्त्र्यै तन्त्र्याः तन्त्र्याः तन्त्र्याम् तन्त्रि"),
            ("स्त्री", Feminine, Eka, "स्त्री स्त्रियम् स्त्रिया स्त्रियै स्त्रियाः स्त्रियाः स्त्रियाम् स्त्रि"),
            ("स्त्री", Feminine, Dvi, "स्त्रियौ स्त्रियौ स्त्रीभ्याम् स्त्रीभ्याम् स्त्रीभ्याम् स्त्रियोः स्त्रियोः स्त्रियौ"),
            ("स्त्री", Feminine, Bahu, "स्त्रियः स्त्रियः स्त्रीभिः स्त्रीभ्यः स्त्रीभ्यः स्त्रीणाम् स्त्रीषु स्त्रियः"),
            ("श्री", Feminine, Eka, "श्रीः श्रियम् श्रिया श्रिये श्रियः श्रियः श्रियि श्रीः"),
            ("श्री", Feminine, Dvi, "श्रियौ श्रियौ श्रीभ्याम् श्रीभ्याम् श्रीभ्याम् श्रियोः श्रियोः श्रियौ"),
            ("श्री", Feminine, Bahu, "श्रियः श्रियः श्रीभिः श्रीभ्यः श्रीभ्यः श्रियाम् श्रीषु श्रियः"),
            ("धी", Feminine, Eka, "धीः धियम् धिया धिये धियः धियः धियि धीः"),
            ("नी", Masculine, Eka, "नीः नियम् निया निये नियः नियः नियाम् नीः"),
            ("नी", Masculine, Bahu, "नियः नियः नीभिः नीभ्यः नीभ्यः नियाम् नीषु नियः"),
            ("ग्रामणी", Masculine, Eka, "ग्रामणीः ग्रामण्यम् ग्रामण्या ग्रामण्ये ग्रामण्यः ग्रामण्यः ग्रामण्याम् ग्रामणीः"),
            ("ग्रामणी", Masculine, Dvi, "ग्रामण्यौ ग्रामण्यौ ग्रामणीभ्याम् ग्रामणीभ्याम् ग्रामणीभ्याम् ग्रामण्योः ग्रामण्योः ग्रामण्यौ"),
            ("ग्रामणी", Masculine, Bahu, "ग्रामण्यः ग्रामण्यः ग्रामणीभिः ग्रामणीभ्यः ग्रामणीभ्यः ग्रामण्याम् ग्रामणीषु ग्रामण्यः"),
            ("सेनानी", Masculine, Eka, "सेनानीः सेनान्यम् सेनान्या सेनान्ये सेनान्यः सेनान्यः सेनान्याम् सेनानीः"),
            ("प्रधी", Masculine, Eka, "प्रधीः प्रध्यम् प्रध्या प्रध्ये प्रध्यः प्रध्यः प्रध्यि प्रधीः"),
            ("सुधी", Masculine, Eka, "सुधीः सुधियम् सुधिया सुधिये सुधियः सुधियः सुधियि सुधीः"),
            ("सुधी", Masculine, Bahu, "सुधियः सुधियः सुधीभिः सुधीभ्यः सुधीभ्यः सुधियाम् सुधीषु सुधियः"),
            ("यवक्री", Masculine, Eka, "यवक्रीः यवक्रियम् यवक्रिया यवक्रिये यवक्रियः यवक्रियः यवक्रियि यवक्रीः"),
            ("वारि", Neuter, Eka, "वारि वारि वारिणा वारिणे वारिणः वारिणः वारिणि वारि"),
            ("वारि", Neuter, Dvi, "वारिणी वारिणी वारिभ्याम् वारिभ्याम् वारिभ्याम् वारिणोः वारिणोः वारिणी"),
            ("वारि", Neuter, Bahu, "वारीणि वारीणि वारिभिः वारिभ्यः वारिभ्यः वारीणाम् वारिषु वारीणि"),
            ("दधि", Neuter, Eka, "दधि दधि दध्ना दध्ने दध्नः दध्नः दध्नि दधि"),
            ("दधि", Neuter, Dvi, "दधिनी दधिनी दधिभ्याम् दधिभ्याम् दधिभ्याम् दध्नोः दध्नोः दधिनी"),
            ("दधि", Neuter, Bahu, "दधीनि दधीनि दधिभिः दधिभ्यः दधिभ्यः दध्नाम् दधिषु दधीनि"),
            ("अक्षि", Neuter, Eka, "अक्षि अक्षि अक्ष्णा अक्ष्णे अक्ष्णः अक्ष्णः अक्ष्णि अक्षि"),
            ("ग्रामणी", Neuter, Eka, "ग्रामणि ग्रामणि ग्रामणिना ग्रामणिने ग्रामणिनः ग्रामणिनः ग्रामणिनि ग्रामणि"),
            // The conjunct of उन्नी is not the root's: यण् (Kāśikā on 6.4.77).
            ("उन्नी", Masculine, Eka, "उन्नीः उन्न्यम् उन्न्या उन्न्ये उन्न्यः उन्न्यः उन्न्याम् उन्नीः"),
            // A feminine root-noun is not a नदी (1.4.4).
            ("सुश्री", Feminine, Eka, "सुश्रीः सुश्रियम् सुश्रिया सुश्रिये सुश्रियः सुश्रियः सुश्रियि सुश्रीः"),
            ("ग्रामणी", Feminine, Eka, "ग्रामणीः ग्रामण्यम् ग्रामण्या ग्रामण्ये ग्रामण्यः ग्रामण्यः ग्रामण्याम् ग्रामणीः"),
            // शस्त्र + ङीष्, not a compound in स्त्री.
            ("शस्त्री", Feminine, Eka, "शस्त्री शस्त्रीम् शस्त्र्या शस्त्र्यै शस्त्र्याः शस्त्र्याः शस्त्र्याम् शस्त्रि"),
            ("परमास्थि", Neuter, Eka, "परमास्थि परमास्थि परमास्थ्ना परमास्थ्ने परमास्थ्नः परमास्थ्नः परमास्थ्नि परमास्थि"),
        ];
        for (stem, linga, vachana, expected) in cases {
            let got = row(&mut e, stem, *linga, *vachana).join(" ");
            assert_eq!(&got, expected, "{} {:?} {:?}", stem, linga, vachana);
        }
    }

    /// A masculine in ई that is not a root is refused with the इन्-stem to
    /// declare, never declined as a root (स्वाम्यम् for स्वामिनम्).
    #[test]
    fn masculine_ii_stem_that_is_not_a_root_is_refused() {
        let mut e = MorphologyEngine::new().unwrap();
        for stem in ["स्वामी", "कर्मचारी", "मन्त्री", "धनी", "शुद्धधी"] {
            let err = e.decline_with_gender(stem, Linga::Masculine, Vachana::Eka).unwrap_err().to_string();
            let base = stem.trim_end_matches('ी');
            assert!(err.contains(&format!("`{}िन्`", base)), "{}: {}", stem, err);
        }
    }

    /// The vocative singular of every other paradigm.
    #[test]
    fn vocatives() {
        use Linga::*;
        let mut e = MorphologyEngine::new().unwrap();
        for (stem, linga, voc) in [
            ("राम", Masculine, "राम"), ("फल", Neuter, "फल"), ("लता", Feminine, "लते"),
            ("अग्नि", Masculine, "अग्ने"), ("मति", Feminine, "मते"), ("नदी", Feminine, "नदि"),
            ("भानु", Masculine, "भानो"), ("धेनु", Feminine, "धेनो"), ("मधु", Neuter, "मधु"),
            ("कर्तृ", Masculine, "कर्तः"), ("स्वामिन्", Masculine, "स्वामिन्"), ("नामन्", Neuter, "नाम"),
        ] {
            let t = e.decline_with_gender(stem, linga, Vachana::Eka).unwrap();
            assert_eq!(t.sambodhana, voc, "{}", stem);
            // Dual and plural vocatives are the nominative.
            for v in [Vachana::Dvi, Vachana::Bahu] {
                let t = e.decline_with_gender(stem, linga, v).unwrap();
                assert_eq!(t.sambodhana, t.forms[&Vibhakti::Prathama], "{} {:?}", stem, v);
            }
        }
    }
}

/// ṇatva (Aṣṭādhyāyī 8.4.1-2): a न at or after byte `from` becomes ण when
/// an earlier र, ष, ऋ or ॠ reaches it across only vowels, ह य व र, क- and
/// प-varga consonants and anusvāra (नुम्). A word-final न् is unchanged
/// (8.4.37).
///
/// Only the न of a case ending, of the -आनि augment, or the stem-final न of
/// an इन्/अन् stem is ever at or after `from`, so a trigger in an earlier
/// compound member may reach it. For exactly those न the compound rules
/// make ण correct: obligatory by 8.4.13 when the last member has a क-varga
/// letter (क्रमिकयोगेण), optional by 8.4.11 otherwise (विक्रयव्ययेण, chosen
/// as the one form). Any other न inside a later member is never changed:
/// only 8.4.3 (proper names) would reach it.
pub(crate) fn natva(word: &str, from: usize) -> String {
    const ALLOWED: &[char] = &['ह', 'य', 'व', 'र', 'क', 'ख', 'ग', 'घ', 'ङ', 'प', 'फ', 'ब', 'भ', 'म'];
    let chars: Vec<(usize, char)> = word.char_indices().collect();
    let mut out = String::with_capacity(word.len());
    for (k, &(i, c)) in chars.iter().enumerate() {
        let word_final = k + 2 == chars.len() && chars[k + 1].1 == '्';
        if c != 'न' || i < from || word_final {
            out.push(c);
            continue;
        }
        let mut retroflex = false;
        for &(_, d) in chars[..k].iter().rev() {
            if matches!(d, 'र' | 'ष' | 'ृ' | 'ॄ' | 'ऋ' | 'ॠ') {
                retroflex = true;
                break;
            }
            if ('\u{0915}'..='\u{0939}').contains(&d) && !ALLOWED.contains(&d) {
                break;
            }
        }
        out.push(if retroflex { 'ण' } else { 'न' });
    }
    out
}

/// The adjective `ऋणात्मक` ("negative") in the form that agrees with a noun of
/// this gender, number and case. A feminine stem in `-अक` takes `-इका`
/// (7.3.44), as in `व्यवसायात्मिका`.
pub fn negative_word(linga: Linga, vachana: Vachana, vibhakti: Vibhakti) -> Option<String> {
    let stem = if linga == Linga::Feminine { "ऋणात्मिका" } else { "ऋणात्मक" };
    let table = MorphologyEngine::new().ok()?.decline_with_gender(stem, linga, vachana).ok()?;
    table.forms.get(&vibhakti).cloned()
}

/// Every form of `ऋणात्मक`, generated once from its stems: the words the lexer
/// reads as the adjective, and that no schema may name.
pub fn negative_words() -> &'static [String] {
    static WORDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        use Vibhakti::*;
        let mut words: Vec<String> = [Linga::Masculine, Linga::Feminine, Linga::Neuter]
            .into_iter()
            .flat_map(|l| [Vachana::Eka, Vachana::Dvi, Vachana::Bahu].map(|v| (l, v)))
            .flat_map(|(l, v)| [Prathama, Dvitiya, Tritiya, Chaturthi, Panchami, Shashthi, Saptami].map(|c| (l, v, c)))
            .filter_map(|(l, v, c)| negative_word(l, v, c))
            .collect();
        words.sort_unstable();
        words.dedup();
        words
    })
}

/// In-memory cache for morphological analysis
///
/// Keyed by `(stem_or_prathama, Option<Linga>, Vachana)` so stems with the
/// same spelling declared under different grammatical genders never collide,
/// and concurrent processes/threads never contend on an OS file lock.
struct MorphologyCache {
    entries: HashMap<(String, Option<Linga>, Vachana), DeclensionTable>,
}

impl MorphologyCache {
    fn new() -> Result<Self> {
        Ok(Self {
            entries: HashMap::new(),
        })
    }

    fn get(&self, key_str: &str, gender: Option<Linga>, vachana: Vachana) -> Result<Option<DeclensionTable>> {
        let key = (key_str.to_string(), gender, vachana);
        Ok(self.entries.get(&key).cloned())
    }

    fn store(&mut self, key_str: &str, gender: Option<Linga>, table: &DeclensionTable) -> Result<()> {
        let key = (key_str.to_string(), gender, table.vachana);
        self.entries.insert(key, table.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_dual_of_every_paradigm() {
        let mut engine = MorphologyEngine::new().unwrap();
        for (stem, linga, nom, ins, gen) in [
            ("छात्र", Linga::Masculine, "छात्रौ", "छात्राभ्याम्", "छात्रयोः"),
            ("फल", Linga::Neuter, "फले", "फलाभ्याम्", "फलयोः"),
            ("लता", Linga::Feminine, "लते", "लताभ्याम्", "लतयोः"),
            ("अग्नि", Linga::Masculine, "अग्नी", "अग्निभ्याम्", "अग्न्योः"),
            ("मति", Linga::Feminine, "मती", "मतिभ्याम्", "मत्योः"),
            ("नदी", Linga::Feminine, "नद्यौ", "नदीभ्याम्", "नद्योः"),
            ("भानु", Linga::Masculine, "भानू", "भानुभ्याम्", "भान्वोः"),
            ("धेनु", Linga::Feminine, "धेनू", "धेनुभ्याम्", "धेन्वोः"),
            ("मधु", Linga::Neuter, "मधुनी", "मधुभ्याम्", "मधुनोः"),
            ("वस्तु", Linga::Neuter, "वस्तुनी", "वस्तुभ्याम्", "वस्तुनोः"),
            ("योगिन्", Linga::Masculine, "योगिनौ", "योगिभ्याम्", "योगिनोः"),
            ("कर्तृ", Linga::Masculine, "कर्तारौ", "कर्तृभ्याम्", "कर्त्रोः"),
            ("नामन्", Linga::Neuter, "नाम्नी", "नामभ्याम्", "नाम्नोः"),
            ("कर्मन्", Linga::Neuter, "कर्मणी", "कर्मभ्याम्", "कर्मणोः"),
            ("मनस्", Linga::Neuter, "मनसी", "मनोभ्याम्", "मनसोः"),
            ("हविस्", Linga::Neuter, "हविषी", "हविर्भ्याम्", "हविषोः"),
            ("चन्द्रमस्", Linga::Masculine, "चन्द्रमसौ", "चन्द्रमोभ्याम्", "चन्द्रमसोः"),
            ("ऋणात्मक", Linga::Masculine, "ऋणात्मकौ", "ऋणात्मकाभ्याम्", "ऋणात्मकयोः"),
            ("ऋणात्मक", Linga::Neuter, "ऋणात्मके", "ऋणात्मकाभ्याम्", "ऋणात्मकयोः"),
            ("ऋणात्मिका", Linga::Feminine, "ऋणात्मिके", "ऋणात्मिकाभ्याम्", "ऋणात्मिकयोः"),
        ] {
            let t = engine.decline_with_gender(stem, linga, Vachana::Dvi).unwrap();
            for (v, want) in [
                (Vibhakti::Prathama, nom), (Vibhakti::Dvitiya, nom),
                (Vibhakti::Tritiya, ins), (Vibhakti::Chaturthi, ins), (Vibhakti::Panchami, ins),
                (Vibhakti::Shashthi, gen), (Vibhakti::Saptami, gen),
            ] {
                assert_eq!(t.forms[&v], want, "{} {:?}", stem, v);
            }
        }
    }

    #[test]
    fn test_masculine_singular_declension() {
        let mut engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_with_gender("छात्र", Linga::Masculine, Vachana::Eka).unwrap();
        
        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "छात्रः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "छात्रम्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "छात्रेण");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "छात्रस्य");
    }
    
    #[test]
    fn test_feminine_singular_declension() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_feminine_singular("सीत").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "सीता");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "सीतया");
    }

    // Regression tests for उ-stem (all three genders) and ई-stem (feminine)
    // declension, plus the इन्-stem vibhakti backfill covering all
    // case-forms, not just Shashthi.

    #[test]
    fn test_masculine_u_stem_declension_singular() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_masculine_u_stem_singular("भानु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "भानुः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "भानुम्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "भानुना");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "भानवे");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "भानोः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "भानोः");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "भानौ");
    }

    #[test]
    fn test_masculine_u_stem_declension_plural() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_masculine_u_stem_plural("भानु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "भानवः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "भानून्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "भानुभिः");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "भानुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "भानुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "भानूनाम्");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "भानुषु");
    }

    #[test]
    fn test_feminine_u_stem_declension_singular() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_feminine_u_stem_singular("धेनु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "धेनुः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "धेनुम्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "धेन्वा");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "धेनवे");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "धेनोः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "धेनोः");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "धेनौ");
    }

    #[test]
    fn test_feminine_u_stem_declension_plural() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_feminine_u_stem_plural("धेनु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "धेनवः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "धेनूः");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "धेनुभिः");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "धेनुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "धेनुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "धेनूनाम्");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "धेनुषु");
    }

    #[test]
    fn test_neuter_u_stem_declension_singular() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_neuter_u_stem_singular("मधु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "मधु");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "मधु");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "मधुना");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "मधुने");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "मधुनः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "मधुनः");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "मधुनि");
    }

    #[test]
    fn test_neuter_u_stem_declension_plural() {
        let engine = MorphologyEngine::new().unwrap();
        // विक्रयणवस्तु (sale_items) -
        // Prathama/Dvitiya must match the schema's own literally-declared
        // nominative plural "विक्रयणवस्तूनि".
        let table = engine.decline_neuter_u_stem_plural("विक्रयणवस्तु").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "विक्रयणवस्तूनि");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "विक्रयणवस्तूनि");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "विक्रयणवस्तुभिः");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "विक्रयणवस्तुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "विक्रयणवस्तुभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "विक्रयणवस्तूनाम्");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "विक्रयणवस्तुषु");
    }

    #[test]
    fn test_feminine_ii_stem_declension_singular() {
        let table = MorphologyEngine::decline_ii_stem("नदी", Linga::Feminine, Vachana::Eka).unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "नदी");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "नदीम्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "नद्या");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "नद्यै");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "नद्याः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "नद्याः");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "नद्याम्");
    }

    #[test]
    fn test_feminine_ii_stem_declension_plural() {
        // वस्तुसूची (inventory).
        let table = MorphologyEngine::decline_ii_stem("वस्तुसूची", Linga::Feminine, Vachana::Bahu).unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "वस्तुसूच्यः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "वस्तुसूचीः");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "वस्तुसूचीभिः");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "वस्तुसूचीभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "वस्तुसूचीभ्यः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "वस्तुसूचीनाम्");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "वस्तुसूचीषु");
    }

    #[test]
    fn test_masculine_in_stem_declension_singular_full() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_masculine_in_stem_singular("स्वामिन्").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "स्वामी");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "स्वामिनम्");
        assert_eq!(table.forms.get(&Vibhakti::Tritiya).unwrap(), "स्वामिना");
        assert_eq!(table.forms.get(&Vibhakti::Chaturthi).unwrap(), "स्वामिने");
        assert_eq!(table.forms.get(&Vibhakti::Panchami).unwrap(), "स्वामिनः");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "स्वामिनः");
        assert_eq!(table.forms.get(&Vibhakti::Saptami).unwrap(), "स्वामिनि");
    }

    #[test]
    fn test_masculine_in_stem_declension_singular_retroflex() {
        // विक्रयाधिकारिन् (sales rep) - the "र" in "अधिकार" immediately
        // precedes the इन् suffix, so ṇatva applies (िण, not िन).
        let mut engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_with_gender("विक्रयाधिकारिन्", Linga::Masculine, Vachana::Eka).unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "विक्रयाधिकारिणम्");
        assert_eq!(table.forms.get(&Vibhakti::Shashthi).unwrap(), "विक्रयाधिकारिणः");
    }

    #[test]
    fn test_masculine_in_stem_declension_plural_dvitiya() {
        let engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_masculine_in_stem_plural("स्वामिन्").unwrap();

        assert_eq!(table.forms.get(&Vibhakti::Prathama).unwrap(), "स्वामिनः");
        assert_eq!(table.forms.get(&Vibhakti::Dvitiya).unwrap(), "स्वामिनः");
    }

    /// Full paradigm through the public entry point (ṇatva included), in
    /// Prathama..Saptami order.
    fn paradigm(stem: &str, gender: Linga, vachana: Vachana) -> Vec<String> {
        let mut engine = MorphologyEngine::new().unwrap();
        let table = engine.decline_with_gender(stem, gender, vachana).unwrap();
        [Vibhakti::Prathama, Vibhakti::Dvitiya, Vibhakti::Tritiya, Vibhakti::Chaturthi,
         Vibhakti::Panchami, Vibhakti::Shashthi, Vibhakti::Saptami]
            .iter().map(|v| table.forms[v].clone()).collect()
    }

    #[test]
    fn natva_follows_the_trigger_and_blockers() {
        // Trigger reaches the ending: obligatory ण.
        assert_eq!(paradigm("छात्र", Linga::Masculine, Vachana::Eka)[2], "छात्रेण");
        assert_eq!(paradigm("ग्राहक", Linga::Masculine, Vachana::Bahu)[5], "ग्राहकाणाम्");
        assert_eq!(paradigm("पत्र", Linga::Neuter, Vachana::Bahu)[0], "पत्राणि");
        assert_eq!(paradigm("परीक्ष", Linga::Feminine, Vachana::Bahu)[5], "परीक्षाणाम्");
        // No trigger: न stays.
        assert_eq!(paradigm("लेखक", Linga::Masculine, Vachana::Eka)[2], "लेखकेन");
        assert_eq!(paradigm("लेखक", Linga::Masculine, Vachana::Bahu)[5], "लेखकानाम्");
        // A blocker (श, ण, द …) between trigger and न: न stays.
        assert_eq!(paradigm("प्रकाशक", Linga::Masculine, Vachana::Bahu)[5], "प्रकाशकानाम्");
        assert_eq!(paradigm("श्रेणी", Linga::Feminine, Vachana::Bahu)[5], "श्रेणीनाम्");
        assert_eq!(paradigm("विक्रयदिनाङ्क", Linga::Masculine, Vachana::Eka)[2], "विक्रयदिनाङ्केन");
        // Word-final न् never changes (8.4.37).
        assert_eq!(paradigm("छात्र", Linga::Masculine, Vachana::Bahu)[1], "छात्रान्");
        // u-stem and in-stem endings.
        assert_eq!(paradigm("गुरु", Linga::Masculine, Vachana::Eka)[2], "गुरुणा");
        assert_eq!(paradigm("कर्मचारिन्", Linga::Masculine, Vachana::Eka)[5], "कर्मचारिणः");
        assert_eq!(paradigm("स्वामिन्", Linga::Masculine, Vachana::Eka)[5], "स्वामिनः");
    }

    #[test]
    fn i_stem_paradigms() {
        assert_eq!(paradigm("अग्नि", Linga::Masculine, Vachana::Eka),
                   ["अग्निः", "अग्निम्", "अग्निना", "अग्नये", "अग्नेः", "अग्नेः", "अग्नौ"]);
        assert_eq!(paradigm("अग्नि", Linga::Masculine, Vachana::Bahu),
                   ["अग्नयः", "अग्नीन्", "अग्निभिः", "अग्निभ्यः", "अग्निभ्यः", "अग्नीनाम्", "अग्निषु"]);
        assert_eq!(paradigm("मति", Linga::Feminine, Vachana::Eka),
                   ["मतिः", "मतिम्", "मत्या", "मतये", "मतेः", "मतेः", "मतौ"]);
        assert_eq!(paradigm("मति", Linga::Feminine, Vachana::Bahu),
                   ["मतयः", "मतीः", "मतिभिः", "मतिभ्यः", "मतिभ्यः", "मतीनाम्", "मतिषु"]);
        assert_eq!(paradigm("स्थिति", Linga::Feminine, Vachana::Eka)[0], "स्थितिः");
        assert_eq!(paradigm("वृष्टि", Linga::Feminine, Vachana::Bahu)[5], "वृष्टीनाम्");
    }

    #[test]
    fn an_stem_paradigms() {
        assert_eq!(paradigm("नामन्", Linga::Neuter, Vachana::Eka),
                   ["नाम", "नाम", "नाम्ना", "नाम्ने", "नाम्नः", "नाम्नः", "नाम्नि"]);
        assert_eq!(paradigm("नामन्", Linga::Neuter, Vachana::Bahu),
                   ["नामानि", "नामानि", "नामभिः", "नामभ्यः", "नामभ्यः", "नाम्नाम्", "नामसु"]);
        // Conjunct in म before अन्: no elision, and ṇatva from the र्.
        assert_eq!(paradigm("कर्मन्", Linga::Neuter, Vachana::Eka),
                   ["कर्म", "कर्म", "कर्मणा", "कर्मणे", "कर्मणः", "कर्मणः", "कर्मणि"]);
        assert_eq!(paradigm("कर्मन्", Linga::Neuter, Vachana::Bahu)[5], "कर्मणाम्");
        // A compound: the uttarapada's own न blocks the पूर्वपद's र.
        assert_eq!(paradigm("केन्द्रनामन्", Linga::Neuter, Vachana::Eka)[5], "केन्द्रनाम्नः");
    }

    #[test]
    fn s_stem_paradigms() {
        assert_eq!(paradigm("मनस्", Linga::Neuter, Vachana::Eka),
                   ["मनः", "मनः", "मनसा", "मनसे", "मनसः", "मनसः", "मनसि"]);
        assert_eq!(paradigm("मनस्", Linga::Neuter, Vachana::Bahu),
                   ["मनांसि", "मनांसि", "मनोभिः", "मनोभ्यः", "मनोभ्यः", "मनसाम्", "मनःसु"]);
        assert_eq!(paradigm("हविस्", Linga::Neuter, Vachana::Eka),
                   ["हविः", "हविः", "हविषा", "हविषे", "हविषः", "हविषः", "हविषि"]);
        assert_eq!(paradigm("हविस्", Linga::Neuter, Vachana::Bahu),
                   ["हवींषि", "हवींषि", "हविर्भिः", "हविर्भ्यः", "हविर्भ्यः", "हविषाम्", "हविःषु"]);
        assert_eq!(paradigm("आयुस्", Linga::Neuter, Vachana::Eka),
                   ["आयुः", "आयुः", "आयुषा", "आयुषे", "आयुषः", "आयुषः", "आयुषि"]);
        assert_eq!(paradigm("आयुस्", Linga::Neuter, Vachana::Bahu),
                   ["आयूंषि", "आयूंषि", "आयुर्भिः", "आयुर्भ्यः", "आयुर्भ्यः", "आयुषाम्", "आयुःषु"]);
        // A compound keeps the uttarapada's paradigm.
        assert_eq!(paradigm("मुख्यस्रोतस्", Linga::Neuter, Vachana::Eka)[5], "मुख्यस्रोतसः");
        // Masculine and feminine: only अस् lengthens in the nominative.
        assert_eq!(paradigm("चन्द्रमस्", Linga::Masculine, Vachana::Eka),
                   ["चन्द्रमाः", "चन्द्रमसम्", "चन्द्रमसा", "चन्द्रमसे", "चन्द्रमसः", "चन्द्रमसः", "चन्द्रमसि"]);
        assert_eq!(paradigm("चन्द्रमस्", Linga::Masculine, Vachana::Bahu),
                   ["चन्द्रमसः", "चन्द्रमसः", "चन्द्रमोभिः", "चन्द्रमोभ्यः", "चन्द्रमोभ्यः", "चन्द्रमसाम्", "चन्द्रमःसु"]);
        assert_eq!(paradigm("अप्सरस्", Linga::Feminine, Vachana::Eka)[0], "अप्सराः");
        assert_eq!(paradigm("दीर्घायुस्", Linga::Masculine, Vachana::Eka),
                   ["दीर्घायुः", "दीर्घायुषम्", "दीर्घायुषा", "दीर्घायुषे", "दीर्घायुषः", "दीर्घायुषः", "दीर्घायुषि"]);
    }

    #[test]
    fn r_stem_plural_has_one_vowel_sign() {
        assert_eq!(paradigm("दातृ", Linga::Masculine, Vachana::Bahu),
                   ["दातारः", "दातॄन्", "दातृभिः", "दातृभ्यः", "दातृभ्यः", "दातॄणाम्", "दातृषु"]);
    }

    #[test]
    fn unsupported_stems_are_errors_not_guesses() {
        let mut engine = MorphologyEngine::new().unwrap();
        assert!(engine.decline_with_gender("मरुत्", Linga::Masculine, Vachana::Eka).is_err());
        assert!(engine.decline_with_gender("मातृ", Linga::Feminine, Vachana::Eka).is_err());
        assert!(engine.decline_with_gender("दाता", Linga::Masculine, Vachana::Eka).is_err());
    }

    #[test]
    fn test_cache_respects_gender_for_same_stem() {
        let mut engine = MorphologyEngine::new().unwrap();
        let masc = engine.decline_with_gender("सङ्ख्य", Linga::Masculine, Vachana::Eka).unwrap();
        let fem = engine.decline_with_gender("सङ्ख्य", Linga::Feminine, Vachana::Eka).unwrap();
        let neut = engine.decline_with_gender("सङ्ख्य", Linga::Neuter, Vachana::Eka).unwrap();

        assert_eq!(masc.linga, Linga::Masculine);
        assert_eq!(masc.forms.get(&Vibhakti::Prathama).unwrap(), "सङ्ख्यः");
        assert_eq!(fem.linga, Linga::Feminine);
        assert_eq!(fem.forms.get(&Vibhakti::Prathama).unwrap(), "सङ्ख्या");
        assert_eq!(neut.linga, Linga::Neuter);
        assert_eq!(neut.forms.get(&Vibhakti::Prathama).unwrap(), "सङ्ख्यम्");
    }
}

