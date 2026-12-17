//! Every message the compiler gives about a source, in one place (internal
//! issue 0013).
//!
//! A check builds a [`Diagnostic`]: what kind of finding it is, how serious,
//! where it is, and the facts its message needs. The wording is written here
//! only, in `Display`, so every message can be read and reviewed in this
//! file. They keep one style, and they name a word's form the same way
//! everywhere ([`form_name`]: "singular instrumental [एकवचनम्, तृतीया
//! विभक्तिः]").
//!
//! Messages still written at their checks move here as they are reworked.
//! `tests/messages/catalog.md` records what each rejected case says, and
//! `tests/ratchets/message_internals.txt` keeps the compiler's own words out
//! of them.

use std::fmt;

use crate::types::{Linga, Vachana, Vibhakti};

/// How serious a finding is. One class per kind of finding, the same in
/// every front end:
/// - an **error**: the source cannot be compiled to the SQL it says;
/// - a **warning**: it compiles to correct SQL that is probably not what was
///   meant;
/// - a **note**: it compiles as written, and something is worth knowing;
/// - a **hint**: a suggestion attached to an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
    Hint,
}

/// What a finding is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A word's case, number or gender, or how words are put together.
    Grammar,
    /// A name that is not declared or not where it is used.
    Name,
    /// The order of the words.
    Syntax,
    /// What the declared tables allow.
    Schema,
    /// A limit of the target database.
    Target,
    /// Spelling and style that compile as written.
    Style,
}

/// Where a finding is in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// A range of tokens, as the parser and the AST count them. The compiler
    /// turns it into a byte offset (`compiler::spans_to_offsets`).
    Tokens(usize, usize),
    /// A byte offset in the source, as the lexer and the annotator have it.
    Byte(usize),
}

impl Location {
    /// From an AST span, which is a token range.
    pub fn tokens(span: Option<(usize, usize)>) -> Option<Location> {
        span.map(|(a, b)| Location::Tokens(a, b))
    }
}

/// ` at …`, which every front end turns into a line and column; nothing when
/// the place is not known.
fn at(location: &Option<Location>) -> String {
    match location {
        Some(Location::Tokens(a, b)) => format!(" at {}..{}", a, b),
        Some(Location::Byte(n)) => format!(" at byte offset {}", n),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Naming a form
// ---------------------------------------------------------------------------

pub fn number_name(vachana: Vachana) -> &'static str {
    match vachana {
        Vachana::Eka => "singular",
        Vachana::Dvi => "dual",
        Vachana::Bahu => "plural",
    }
}

pub fn number_term(vachana: Vachana) -> &'static str {
    match vachana {
        Vachana::Eka => "एकवचनम्",
        Vachana::Dvi => "द्विवचनम्",
        Vachana::Bahu => "बहुवचनम्",
    }
}

pub fn case_name(vibhakti: Vibhakti) -> &'static str {
    match vibhakti {
        Vibhakti::Prathama => "nominative",
        Vibhakti::Dvitiya => "accusative",
        Vibhakti::Tritiya => "instrumental",
        Vibhakti::Chaturthi => "dative",
        Vibhakti::Panchami => "ablative",
        Vibhakti::Shashthi => "genitive",
        Vibhakti::Saptami => "locative",
    }
}

/// `तृतीया विभक्तिः`
pub fn case_term(vibhakti: Vibhakti) -> String {
    format!("{} विभक्तिः", vibhakti)
}

pub fn gender_name(linga: Linga) -> &'static str {
    match linga {
        Linga::Masculine => "masculine",
        Linga::Feminine => "feminine",
        Linga::Neuter => "neuter",
    }
}

pub fn gender_term(linga: Linga) -> &'static str {
    match linga {
        Linga::Masculine => "पुंलिङ्गम्",
        Linga::Feminine => "स्त्रीलिङ्गम्",
        Linga::Neuter => "नपुंसकलिङ्गम्",
    }
}

/// `singular instrumental [एकवचनम्, तृतीया विभक्तिः]`
pub fn form_name(vachana: Vachana, vibhakti: Vibhakti) -> String {
    format!("{} {} [{}, {}]", number_name(vachana), case_name(vibhakti), number_term(vachana), case_term(vibhakti))
}

/// `dual [द्विवचनम्]`
pub fn number_label(vachana: Vachana) -> String {
    format!("{} [{}]", number_name(vachana), number_term(vachana))
}

/// `feminine singular [स्त्रीलिङ्गम्, एकवचनम्]`
pub fn gender_number_label(linga: Linga, vachana: Vachana) -> String {
    format!("{} {} [{}, {}]", gender_name(linga), number_name(vachana), gender_term(linga), number_term(vachana))
}

/// The number of edits (insertions, deletions, substitutions of a character)
/// between two words, for "the nearest form" and "did you mean".
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitute = previous[j] + usize::from(ca != cb);
            current.push(substitute.min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

/// The candidates nearest `word` by spelling, when they are near enough to be
/// what was meant: at most a third of the word's characters apart, and at
/// least two.
pub fn nearest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let limit = (word.chars().count() / 3).max(2);
    let mut scored: Vec<(usize, &str)> = candidates
        .into_iter()
        .map(|c| (edit_distance(word, c), c))
        .filter(|(d, _)| *d <= limit)
        .collect();
    scored.sort();
    let best = scored.first().map(|(d, _)| *d);
    scored.into_iter().take_while(|(d, _)| Some(*d) == best).map(|(_, c)| c).collect()
}

// ---------------------------------------------------------------------------
// The findings
// ---------------------------------------------------------------------------

/// The statement a verb's number counts the columns of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerbAction {
    Select,
    Insert,
    Update,
}

/// A form of a word, with its number and case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub text: String,
    pub vachana: Vachana,
    pub vibhakti: Vibhakti,
}

/// The kind of value an attribute, constant or expression holds, from the
/// declared types (internal issue 0020).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Number,
    Text,
    Date,
    Boolean,
}

impl ValueKind {
    /// The kind of a declared SQL type, as the schema records it.
    pub fn of_sql_type(sql_type: &str) -> Option<ValueKind> {
        let t = sql_type.to_ascii_lowercase();
        if t.contains("int") || t.contains("numeric") || t.contains("decimal") || t.contains("real") || t.contains("float") || t.contains("double") {
            Some(ValueKind::Number)
        } else if t.contains("date") || t.contains("time") {
            Some(ValueKind::Date)
        } else if t.contains("bool") {
            Some(ValueKind::Boolean)
        } else if t.contains("text") || t.contains("char") {
            Some(ValueKind::Text)
        } else {
            None
        }
    }

    pub fn described(self) -> &'static str {
        match self {
            ValueKind::Number => "a number",
            ValueKind::Text => "text",
            ValueKind::Date => "a date",
            ValueKind::Boolean => "true or false",
        }
    }
}

/// Where two values of different kinds meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindMeeting {
    /// A comparison or a range: `… इत्यस्मात् अधिकम्`, `… मध्ये`.
    Compare,
    /// A pattern match, `सदृश-`, which reads text.
    Pattern,
    /// Arithmetic, which is of numbers.
    Arithmetic,
    /// A value written to an attribute by an insert or an update.
    Assign,
    /// The same column of the queries a set operation combines.
    Combine(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diagnostic {
    /// A table or named query (a collection of rows) read in the singular or
    /// the dual where it stands as a collection (internal issue 0011).
    CollectionNotPlural {
        word: String,
        stem: String,
        vachana: Vachana,
        vibhakti: Vibhakti,
        /// The plural to write, with `सह` after a joined one.
        instead: Option<String>,
        /// The genitive singular, for "one row".
        one_row: Option<String>,
        location: Option<Location>,
    },
    /// A named query declared singular (one value) used as a collection.
    ValueUsedAsCollection {
        word: String,
        /// `<plural nominative> … <stem> इति <gender> बहुवचनम्`
        plural_declaration: Option<String>,
        location: Option<Location>,
    },
    /// The verb's number does not count the columns.
    VerbNumber {
        verb: String,
        /// The verb's own number, when it is one of the action's verbs.
        verb_number: Option<Vachana>,
        action: VerbAction,
        count: usize,
        expected: String,
        location: Option<Location>,
    },
    /// A comparison pronoun (`इत्यस्मात्`, `इत्यनेन` …) whose gender or
    /// number is not the column's.
    PronounAgreement {
        pronoun: String,
        gender: Linga,
        vachana: Vachana,
        expected: Option<String>,
        location: Option<Location>,
    },
    /// The pronoun of an IN list (`इत्येषु`, `इत्यासु`) of the wrong gender.
    ListPronounGender {
        pronoun: String,
        feminine: bool,
        expected: String,
        location: Option<Location>,
    },
    /// A comparison adjective (`अधिकम्`, `समा` …) whose gender or number is
    /// not the column's.
    AdjectiveAgreement {
        adjective: String,
        gender: Linga,
        vachana: Vachana,
        expected: Option<String>,
        /// The columns of the statement's tables that agree with the
        /// adjective as written: the slip may be the column (0024).
        agreeing: Vec<String>,
        location: Option<Location>,
    },
    /// `ऋणात्मक-` in another case or gender than its column.
    NegativeAgreement {
        word: String,
        noun: String,
        expected: String,
        location: Option<Location>,
    },
    /// A word that names no column of the tables in reach.
    UnknownColumn {
        word: String,
        /// The table it was looked for in, if one.
        table: Option<String>,
        /// Columns spelled nearly the same.
        near: Vec<String>,
        /// The table's columns (nominative), when it is known and nothing
        /// is spelled nearly the same.
        columns: Vec<String>,
        location: Option<Location>,
    },
    /// A word that names a declared stem but is none of its forms.
    NotAFormOf {
        word: String,
        stem: String,
        /// The forms nearest it by spelling.
        nearest: Vec<Form>,
        /// Every form, singular first.
        forms: Vec<Form>,
        location: Option<Location>,
    },
    /// An external value declared after a statement; declarations are the
    /// file's header (owner, 2026-12-11).
    ExternalValueNotAtTop {
        name: String,
        location: Option<Location>,
    },
    /// A column read in the plural.
    ColumnInPlural {
        word: String,
        stem: String,
        vibhakti: Vibhakti,
        singular: String,
        location: Option<Location>,
    },
    /// A column of a table the statement does not read.
    ColumnNotInScope {
        word: String,
        /// The tables the statement reads.
        reads: Vec<String>,
        owner: String,
        location: Option<Location>,
    },
    /// A subquery names an attribute of the enclosing query's row without
    /// that table's genitive (internal issue 0021, rule A+).
    OuterRowNotNamed {
        word: String,
        owner: String,
        /// The tables the subquery reads.
        reads: Vec<String>,
        /// `पुस्तकस्य लेखकसङ्ख्या`
        qualified: Option<String>,
        location: Option<Location>,
    },
    /// A table's genitive inside a subquery that reads the same table as
    /// the enclosing query: two rows it could name (0021).
    OuterRowTwoReadings {
        qualifier: String,
        table: String,
        location: Option<Location>,
    },
    /// A column qualified by a table it is not a column of.
    ColumnOfOtherTable {
        word: String,
        table: String,
        owner: String,
        location: Option<Location>,
    },
    /// A column of more than one of the tables a statement joins.
    AmbiguousColumn {
        word: String,
        tables: Vec<String>,
        /// The column qualified by each table's row (`पुस्तकस्य सङ्ख्या`).
        qualified: Vec<String>,
        location: Option<Location>,
    },
    /// A stem that names no declared table or named query. The parser keeps
    /// only the stem of a table's name.
    UnknownTable {
        stem: String,
        near: Vec<String>,
        /// The declared tables (nominative plural), when nothing is spelled
        /// nearly the same and there are not many.
        tables: Vec<String>,
        location: Option<Location>,
    },
    /// A call of a word that is no function.
    UnknownFunction {
        name: String,
        near: Vec<String>,
        location: Option<Location>,
    },
    /// A function name kept for one of several names (expert review Q7b).
    RetiredFunctionName {
        word: String,
        kept: String,
        location: Option<Location>,
    },
    /// A function's bare stem (`वर्गमूल`) for its name (`वर्गमूलम्`).
    BareFunctionStem {
        word: String,
        form: String,
        location: Option<Location>,
    },
    /// A built-in function given fewer values than it takes.
    TooFewArguments {
        name: String,
        needed: usize,
        given: usize,
        /// A whole call, for the functions whose other values are written
        /// in their own words (`… स्थानात् आरभ्य … वर्णानाम् खण्डः`).
        example: Option<&'static str>,
        location: Option<Location>,
    },
    /// A pure function called by named parameters without one of them.
    MissingNamedArgument {
        function: String,
        /// The parameter's stem: the schema keeps only stems.
        parameter: String,
        location: Option<Location>,
    },
    /// A column in an inserted value.
    ColumnInInsertedValue {
        word: String,
        location: Option<Location>,
    },
    /// A required or key column made empty.
    RequiredColumnEmptied {
        word: String,
        location: Option<Location>,
    },
    /// A table read from (the source) not in the ablative plural.
    SourceNotAblative {
        word: String,
        expected: Option<String>,
        location: Option<Location>,
    },
    /// A table qualifying a column (`पुस्तकस्य शीर्षकम्`) not in its genitive.
    QualifierNotGenitive {
        word: String,
        stem: String,
        expected: String,
        location: Option<Location>,
    },
    /// A pure function's parameter verb (`दीयते`) whose number does not
    /// count its parameters.
    ParameterVerb {
        function: String,
        count: usize,
        verb: String,
        vachana: Vachana,
        expected: &'static str,
        location: Option<Location>,
    },
    /// The queries a set operation combines select different numbers of
    /// columns.
    SetOperationArity {
        first: usize,
        this: usize,
        location: Option<Location>,
    },
    /// Two values of different kinds compared, computed, matched, written or
    /// combined (internal issue 0020).
    ValueKinds {
        first: String,
        first_kind: ValueKind,
        second: String,
        second_kind: ValueKind,
        meeting: KindMeeting,
        location: Option<Location>,
    },
    /// A range whose first bound is larger than its second (0027).
    RangeReversed {
        low: String,
        high: String,
        location: Option<Location>,
    },
    /// A constant holding `%` compared with `सम-`, where a pattern was
    /// meant (0028).
    PatternWithEquals {
        text: String,
        location: Option<Location>,
    },
    /// A rule's test on an attribute of the optional side of an outer join,
    /// which keeps only the matched rows (0025).
    OuterJoinUndone {
        attribute: String,
        join_word: String,
        location: Option<Location>,
    },
    /// An aggregate of the source's attribute over a join that gives each
    /// source row once per joined row (0026).
    FanOutAggregate {
        aggregate: String,
        source: String,
        joined: String,
        location: Option<Location>,
    },
    /// A join rule pairing a table's key with an attribute that names
    /// another table (0032).
    JoinKeyOfOtherTable {
        attribute: String,
        names: String,
        key: String,
        key_table: String,
        location: Option<Location>,
    },
    /// A date constant written in another form than year-month-day (0030).
    DateConstantForm {
        text: String,
        /// The same date as year-month-day, when the form is day-month-year.
        instead: Option<String>,
        location: Option<Location>,
    },
    /// A column of a set operation in another gender than the first query's.
    SetOperationGender {
        position: usize,
        first: Linga,
        this: Linga,
        location: Option<Location>,
    },
    /// An index or ALTER TABLE on a table that is not declared.
    TableNotDeclared {
        word: String,
        near: Vec<String>,
        tables: Vec<String>,
        location: Option<Location>,
    },
    /// A result name (`… इति आख्या`) that is a built-in function's name.
    ReservedResultName {
        name: String,
        location: Option<Location>,
    },
    /// A table declared with more than one primary key.
    SeveralPrimaryKeys {
        /// The second key column.
        word: String,
        location: Option<Location>,
    },
    /// Two columns of a table with one name.
    DuplicateColumnName {
        name: String,
        location: Option<Location>,
    },
    /// A counter (`क्रमिका`) on a column that is not an integer key.
    CounterNotIntegerKey {
        word: String,
        location: Option<Location>,
    },
    /// A column marked both required and optional.
    RequiredAndOptional {
        word: String,
        location: Option<Location>,
    },
    /// A column SQLite cannot add to a table that exists.
    TargetCannotAddColumn {
        word: String,
        marker: &'static str,
        location: Option<Location>,
    },
    /// A name longer than PostgreSQL keeps.
    NameTooLong {
        name: String,
        bytes: usize,
        location: Option<Location>,
    },
    /// An external value declared and never used.
    ExternalValueUnused {
        name: String,
    },
    /// An external value whose uses give it no type.
    ExternalValueWithoutType {
        name: String,
    },
    /// An external value whose uses give it two types.
    ExternalValueTwoTypes {
        name: String,
        first: &'static str,
        second: &'static str,
    },
    /// A SELECT with no verb.
    MissingVerb {
        count: usize,
        verb: &'static str,
        vachana: Vachana,
        location: Option<Location>,
    },
    /// A built-in function the target database has no equivalent of.
    NoEquivalentInTarget {
        name: String,
        target: &'static str,
        location: Option<Location>,
    },
}

impl Diagnostic {
    pub fn severity(&self) -> Severity {
        Severity::Error
    }

    pub fn kind(&self) -> Kind {
        match self {
            Diagnostic::UnknownColumn { .. }
            | Diagnostic::ColumnNotInScope { .. }
            | Diagnostic::OuterRowNotNamed { .. }
            | Diagnostic::OuterRowTwoReadings { .. }
            | Diagnostic::ColumnOfOtherTable { .. }
            | Diagnostic::AmbiguousColumn { .. }
            | Diagnostic::UnknownTable { .. }
            | Diagnostic::UnknownFunction { .. }
            | Diagnostic::RetiredFunctionName { .. }
            | Diagnostic::ColumnInInsertedValue { .. }
            | Diagnostic::TableNotDeclared { .. }
            | Diagnostic::ReservedResultName { .. }
            | Diagnostic::ExternalValueUnused { .. }
            | Diagnostic::ExternalValueWithoutType { .. }
            | Diagnostic::ExternalValueTwoTypes { .. } => Kind::Name,
            Diagnostic::ExternalValueNotAtTop { .. } | Diagnostic::MissingVerb { .. } => Kind::Syntax,
            Diagnostic::RequiredColumnEmptied { .. }
            | Diagnostic::SeveralPrimaryKeys { .. }
            | Diagnostic::DuplicateColumnName { .. }
            | Diagnostic::CounterNotIntegerKey { .. }
            | Diagnostic::RequiredAndOptional { .. } => Kind::Schema,
            Diagnostic::NoEquivalentInTarget { .. }
            | Diagnostic::TargetCannotAddColumn { .. }
            | Diagnostic::NameTooLong { .. } => Kind::Target,
            _ => Kind::Grammar,
        }
    }

    /// The message with its label: `Grammar error: …`.
    pub fn labelled(&self) -> String {
        format!("{}: {}", self.headline(), self)
    }

    /// The label a message starts with: `Grammar error`, `Name error` …
    pub fn headline(&self) -> String {
        let kind = match self.kind() {
            Kind::Grammar => "Grammar",
            Kind::Name => "Name",
            Kind::Syntax => "Syntax",
            Kind::Schema => "Schema",
            Kind::Target => "Target database",
            Kind::Style => "Style",
        };
        let severity = match self.severity() {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
            Severity::Hint => "hint",
        };
        format!("{} {}", kind, severity)
    }

    /// A stable code for the kind of finding, for documentation and tests.
    pub fn code(&self) -> &'static str {
        match self {
            Diagnostic::CollectionNotPlural { .. } => "E0101",
            Diagnostic::ValueUsedAsCollection { .. } => "E0102",
            Diagnostic::SourceNotAblative { .. } => "E0103",
            Diagnostic::ParameterVerb { .. } => "E0116",
            Diagnostic::QualifierNotGenitive { .. } => "E0124",
            Diagnostic::SetOperationArity { .. } => "E0141",
            Diagnostic::SetOperationGender { .. } => "E0142",
            Diagnostic::ValueKinds { .. } => "E0151",
            Diagnostic::DateConstantForm { .. } => "E0152",
            Diagnostic::RangeReversed { .. } => "E0153",
            Diagnostic::PatternWithEquals { .. } => "E0154",
            Diagnostic::OuterJoinUndone { .. } => "E0155",
            Diagnostic::FanOutAggregate { .. } => "E0156",
            Diagnostic::JoinKeyOfOtherTable { .. } => "E0157",
            Diagnostic::TableNotDeclared { .. } => "E0212",
            Diagnostic::ReservedResultName { .. } => "E0213",
            Diagnostic::SeveralPrimaryKeys { .. } => "E0402",
            Diagnostic::DuplicateColumnName { .. } => "E0403",
            Diagnostic::CounterNotIntegerKey { .. } => "E0404",
            Diagnostic::RequiredAndOptional { .. } => "E0405",
            Diagnostic::TargetCannotAddColumn { .. } => "E0502",
            Diagnostic::NameTooLong { .. } => "E0503",
            Diagnostic::VerbNumber { .. } => "E0111",
            Diagnostic::PronounAgreement { .. } => "E0112",
            Diagnostic::ListPronounGender { .. } => "E0113",
            Diagnostic::AdjectiveAgreement { .. } => "E0114",
            Diagnostic::NegativeAgreement { .. } => "E0115",
            Diagnostic::NotAFormOf { .. } => "E0121",
            Diagnostic::ColumnInPlural { .. } => "E0122",
            Diagnostic::BareFunctionStem { .. } => "E0123",
            Diagnostic::TooFewArguments { .. } => "E0131",
            Diagnostic::MissingNamedArgument { .. } => "E0132",
            Diagnostic::UnknownColumn { .. } => "E0201",
            Diagnostic::OuterRowNotNamed { .. } => "E0206",
            Diagnostic::OuterRowTwoReadings { .. } => "E0207",
            Diagnostic::ColumnNotInScope { .. } => "E0202",
            Diagnostic::ColumnOfOtherTable { .. } => "E0203",
            Diagnostic::AmbiguousColumn { .. } => "E0204",
            Diagnostic::ColumnInInsertedValue { .. } => "E0205",
            Diagnostic::UnknownTable { .. } => "E0211",
            Diagnostic::UnknownFunction { .. } => "E0221",
            Diagnostic::RetiredFunctionName { .. } => "E0222",
            Diagnostic::ExternalValueNotAtTop { .. } => "E0301",
            Diagnostic::MissingVerb { .. } => "E0302",
            Diagnostic::ExternalValueUnused { .. } => "E0303",
            Diagnostic::ExternalValueWithoutType { .. } => "E0304",
            Diagnostic::ExternalValueTwoTypes { .. } => "E0305",
            Diagnostic::RequiredColumnEmptied { .. } => "E0401",
            Diagnostic::NoEquivalentInTarget { .. } => "E0501",
        }
    }

    pub fn location(&self) -> Option<Location> {
        match self {
            Diagnostic::CollectionNotPlural { location, .. }
            | Diagnostic::ValueUsedAsCollection { location, .. }
            | Diagnostic::VerbNumber { location, .. }
            | Diagnostic::PronounAgreement { location, .. }
            | Diagnostic::ListPronounGender { location, .. }
            | Diagnostic::AdjectiveAgreement { location, .. }
            | Diagnostic::NegativeAgreement { location, .. }
            | Diagnostic::UnknownColumn { location, .. }
            | Diagnostic::NotAFormOf { location, .. }
            | Diagnostic::ExternalValueNotAtTop { location, .. }
            | Diagnostic::ColumnInPlural { location, .. }
            | Diagnostic::ColumnNotInScope { location, .. }
            | Diagnostic::ColumnOfOtherTable { location, .. }
            | Diagnostic::AmbiguousColumn { location, .. }
            | Diagnostic::UnknownTable { location, .. }
            | Diagnostic::UnknownFunction { location, .. }
            | Diagnostic::RetiredFunctionName { location, .. }
            | Diagnostic::BareFunctionStem { location, .. }
            | Diagnostic::TooFewArguments { location, .. }
            | Diagnostic::MissingNamedArgument { location, .. }
            | Diagnostic::ColumnInInsertedValue { location, .. }
            | Diagnostic::RequiredColumnEmptied { location, .. }
            | Diagnostic::MissingVerb { location, .. }
            | Diagnostic::SourceNotAblative { location, .. }
            | Diagnostic::QualifierNotGenitive { location, .. }
            | Diagnostic::ParameterVerb { location, .. }
            | Diagnostic::SetOperationArity { location, .. }
            | Diagnostic::SetOperationGender { location, .. }
            | Diagnostic::OuterRowNotNamed { location, .. }
            | Diagnostic::OuterRowTwoReadings { location, .. }
            | Diagnostic::ValueKinds { location, .. }
            | Diagnostic::DateConstantForm { location, .. }
            | Diagnostic::RangeReversed { location, .. }
            | Diagnostic::PatternWithEquals { location, .. }
            | Diagnostic::OuterJoinUndone { location, .. }
            | Diagnostic::FanOutAggregate { location, .. }
            | Diagnostic::JoinKeyOfOtherTable { location, .. }
            | Diagnostic::TableNotDeclared { location, .. }
            | Diagnostic::ReservedResultName { location, .. }
            | Diagnostic::SeveralPrimaryKeys { location, .. }
            | Diagnostic::DuplicateColumnName { location, .. }
            | Diagnostic::CounterNotIntegerKey { location, .. }
            | Diagnostic::RequiredAndOptional { location, .. }
            | Diagnostic::TargetCannotAddColumn { location, .. }
            | Diagnostic::NameTooLong { location, .. }
            | Diagnostic::NoEquivalentInTarget { location, .. } => *location,
            Diagnostic::ExternalValueUnused { .. }
            | Diagnostic::ExternalValueWithoutType { .. }
            | Diagnostic::ExternalValueTwoTypes { .. } => None,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Diagnostic::CollectionNotPlural { word, stem, vachana, vibhakti, instead, one_row, location } => {
                write!(
                    f,
                    "`{}`{} is the {} of `{}`; a table or named query names a collection of rows and is read in the plural",
                    word, at(location), form_name(*vachana, *vibhakti), stem
                )?;
                if let Some(p) = instead {
                    write!(f, ": write `{}`", p)?;
                }
                if let Some(g) = one_row {
                    write!(f, " (the singular is for one row, as in `{} <column>`)", g)?;
                }
                Ok(())
            }
            Diagnostic::ValueUsedAsCollection { word, plural_declaration, location } => {
                write!(
                    f,
                    "`{}`{} names one value (it is declared singular): a value is compared or computed with, not read from, joined, written or combined; to use its rows, declare it plural",
                    word, at(location)
                )?;
                if let Some(d) = plural_declaration {
                    write!(f, ": `{}`", d)?;
                }
                Ok(())
            }
            Diagnostic::VerbNumber { verb, verb_number, action, count, expected, location } => {
                let columns = if *count == 1 { "1 column".to_string() } else { format!("{} columns", count) };
                let done = match (action, *count == 1) {
                    (VerbAction::Select, true) => "is selected",
                    (VerbAction::Select, false) => "are selected",
                    (VerbAction::Insert, true) => "is inserted",
                    (VerbAction::Insert, false) => "are inserted",
                    (VerbAction::Update, true) => "is changed",
                    (VerbAction::Update, false) => "are changed",
                };
                let wanted = match count {
                    1 => Vachana::Eka,
                    2 => Vachana::Dvi,
                    _ => Vachana::Bahu,
                };
                write!(f, "`{}`{}", verb, at(location))?;
                if let Some(n) = verb_number {
                    write!(f, " is {}", number_label(*n))?;
                } else {
                    write!(f, " is not this statement's verb")?;
                }
                write!(f, ", but {} {}: the verb is the {} `{}`", columns, done, number_label(wanted), expected)
            }
            Diagnostic::PronounAgreement { pronoun, gender, vachana, expected, location } => {
                write!(f, "`{}`{} must agree with the column, which is {}", pronoun, at(location), gender_number_label(*gender, *vachana))?;
                if let Some(e) = expected {
                    write!(f, ": write `{}`", e)?;
                }
                Ok(())
            }
            Diagnostic::ListPronounGender { pronoun, feminine, expected, location } => write!(
                f,
                "`{}`{}: the column is {}, so the list's pronoun is `{}`",
                pronoun,
                at(location),
                if *feminine { "feminine [स्त्रीलिङ्गम्]" } else { "masculine or neuter [पुंलिङ्गम् / नपुंसकलिङ्गम्]" },
                expected
            ),
            Diagnostic::AdjectiveAgreement { adjective, gender, vachana, expected, agreeing, location } => {
                write!(f, "`{}`{} must agree with the column, which is {}", adjective, at(location), gender_number_label(*gender, *vachana))?;
                if let Some(e) = expected {
                    write!(f, ": write `{}`", e)?;
                }
                if !agreeing.is_empty() {
                    let names: Vec<String> = agreeing.iter().map(|c| format!("`{}`", c)).collect();
                    write!(
                        f,
                        ". If another column was meant, {} with `{}`: {}",
                        if names.len() == 1 { "this one agrees" } else { "these agree" },
                        adjective,
                        names.join(", ")
                    )?;
                }
                Ok(())
            }
            Diagnostic::NegativeAgreement { word, noun, expected, location } => {
                write!(f, "`{}`{} must agree with `{}` in case, number and gender: write `{}`", word, at(location), noun, expected)
            }
            Diagnostic::UnknownColumn { word, table, near, columns, location } => {
                match table {
                    Some(t) => write!(f, "`{}`{} is not a column of `{}`", word, at(location), t)?,
                    None => write!(f, "`{}`{} is not a column of any table this statement reads", word, at(location))?,
                }
                if near.is_empty() && !columns.is_empty() {
                    return write!(f, "; its columns are {}", quoted(columns));
                }
                did_you_mean(f, near)
            }
            Diagnostic::NotAFormOf { word, stem, nearest, forms, location } => {
                if word == stem {
                    // A bare stem is no word in a sentence (1.4.14): its
                    // nominative, not the form nearest by spelling.
                    write!(f, "`{}`{} is the bare stem of `{}`, not a word: a word in a sentence is declined", word, at(location), stem)?;
                    if let Some(n) = forms.iter().find(|g| g.vachana == Vachana::Eka && g.vibhakti == Vibhakti::Prathama) {
                        write!(f, ", e.g. the {} `{}`", form_name(n.vachana, n.vibhakti), n.text)?;
                    }
                } else {
                    write!(f, "`{}`{} is not a form of `{}`", word, at(location), stem)?;
                }
                match nearest.as_slice() {
                    _ if word == stem => {}
                    [] => {}
                    [one] => write!(f, "; the nearest is `{}`, the {}", one.text, form_name(one.vachana, one.vibhakti))?,
                    many => write!(
                        f,
                        "; the nearest are {}",
                        many.iter().map(|n| format!("`{}` ({})", n.text, form_name(n.vachana, n.vibhakti))).collect::<Vec<_>>().join(", ")
                    )?,
                }
                for vachana in [Vachana::Eka, Vachana::Dvi, Vachana::Bahu] {
                    let these: Vec<String> = forms
                        .iter()
                        .filter(|g| g.vachana == vachana)
                        .map(|g| format!("{} ({})", g.text, case_name(g.vibhakti)))
                        .collect();
                    if !these.is_empty() {
                        write!(f, "; {} [{}]: {}", number_name(vachana), number_term(vachana), these.join(", "))?;
                    }
                }
                Ok(())
            }
            Diagnostic::ExternalValueNotAtTop { name, location } => write!(
                f,
                "`{}`{} is declared after a statement, but external values (`बाह्या सञ्ज्ञा`) are declared at the top of the file, before every statement: move `{} इति बाह्या सञ्ज्ञा ।` up",
                name, at(location), name
            ),
            Diagnostic::ColumnInPlural { word, stem, vibhakti, singular, location } => write!(
                f,
                "`{}`{} is the {} of the column `{}`; a column holds one value per row and is read in the singular: write `{}` (its genitive plural is only an aggregate's argument, `… योगः`)",
                word,
                at(location),
                form_name(Vachana::Bahu, *vibhakti),
                stem,
                singular
            ),
            Diagnostic::ColumnNotInScope { word, reads, owner, location } => write!(
                f,
                "`{}`{} is a column of `{}`, which this statement does not read (it reads {})",
                word, at(location), owner, quoted(reads)
            ),
            Diagnostic::OuterRowNotNamed { word, owner, reads, qualified, location } => {
                write!(
                    f,
                    "`{}`{} is a column of `{}`, which the enclosing query reads; this subquery reads {}. A subquery names the enclosing query's row with its genitive",
                    word, at(location), owner, quoted(reads)
                )?;
                match qualified {
                    Some(q) => write!(f, ": `{}`", q),
                    None => Ok(()),
                }
            }
            Diagnostic::OuterRowTwoReadings { qualifier, table, location } => write!(
                f,
                "`{}`{} could name a row of `{}` in this subquery or in the enclosing query, since both read `{}`: name the enclosing query's rows as a named query (`… इति आख्या`) and qualify with that name's genitive",
                qualifier, at(location), table, table
            ),
            Diagnostic::ColumnOfOtherTable { word, table, owner, location } => write!(
                f,
                "`{}`{} is not a column of `{}`; it is a column of `{}`",
                word, at(location), table, owner
            ),
            Diagnostic::AmbiguousColumn { word, tables, qualified, location } => {
                write!(f, "`{}`{} is a column of {}, which this statement joins: say whose with a row's genitive", word, at(location), both(tables))?;
                match qualified.as_slice() {
                    [] => Ok(()),
                    [one] => write!(f, ", as `{}`", one),
                    [rest @ .., last] => write!(f, ", as {} or `{}`", quoted(rest), last),
                }
            }
            Diagnostic::UnknownTable { stem, near, tables, location } => {
                write!(f, "the word{} has the stem `{}`, but no table or named query is declared with it", at(location), stem)?;
                if near.is_empty() && !tables.is_empty() {
                    return write!(f, "; the declared tables are {}", quoted(tables));
                }
                did_you_mean(f, near)
            }
            Diagnostic::UnknownFunction { name, near, location } => {
                write!(f, "`{}`{} is not a function: neither a built-in function nor a declared pure function (`शुद्धम् कार्यम्`)", name, at(location))?;
                did_you_mean(f, near)
            }
            Diagnostic::RetiredFunctionName { word, kept, location } => write!(
                f,
                "`{}`{} is no longer a function name; the function is `{}`",
                word, at(location), kept
            ),
            Diagnostic::BareFunctionStem { word, form, location } => write!(
                f,
                "`{}`{} is the bare stem of the function `{}`, not a word: write `{}`",
                word, at(location), form, form
            ),
            Diagnostic::TooFewArguments { name, needed, given, example, location } => {
                write!(f, "`{}`{} takes {} values but is given {}", name, at(location), needed, given)?;
                match example {
                    Some(e) => write!(f, ", as in `{}`", e),
                    None => Ok(()),
                }
            }
            Diagnostic::MissingNamedArgument { function, parameter, location } => write!(
                f,
                "`{}`{} is called without a value for its parameter with the stem `{}`: a call that names its parameters (`<parameter> इत्यस्य मूल्यम् <value> इति`) names every one",
                function, at(location), parameter
            ),
            Diagnostic::ColumnInInsertedValue { word, location } => write!(
                f,
                "`{}`{} names a column, which has no value in a row that is being inserted: an inserted value is a constant, an external value (`बाह्या सञ्ज्ञा`), a subquery or an expression of these",
                word, at(location)
            ),
            Diagnostic::RequiredColumnEmptied { word, location } => write!(
                f,
                "`{}`{} is declared required (`अनिवार्य`) or a key (`प्राथमिक`), so it always holds a value and cannot be made empty (`रिक्त-`)",
                word, at(location)
            ),
            Diagnostic::SourceNotAblative { word, expected, location } => {
                write!(f, "`{}`{} is the table read from, so it is the {}", word, at(location), form_name(Vachana::Bahu, Vibhakti::Panchami))?;
                match expected {
                    Some(e) => write!(f, ": write `{}`", e),
                    None => Ok(()),
                }
            }
            Diagnostic::QualifierNotGenitive { word, stem, expected, location } => write!(
                f,
                "`{}`{} names whose column follows, so it is the genitive of `{}`: write `{}`",
                word, at(location), stem, expected
            ),
            Diagnostic::ParameterVerb { function, count, verb, vachana, expected, location } => write!(
                f,
                "`{}`{} is given {}, so its verb is the {} `{}`, not `{}`",
                function,
                at(location),
                if *count == 1 { "1 parameter".to_string() } else { format!("{} parameters", count) },
                number_label(*vachana),
                expected,
                verb
            ),
            Diagnostic::SetOperationArity { first, this, location } => write!(
                f,
                "the queries a set operation combines{} select as many columns as each other: the first selects {}, this one {}",
                at(location), first, this
            ),
            Diagnostic::SetOperationGender { position, first, this, location } => write!(
                f,
                "column {} of the queries a set operation combines{} is {} in the first and {} in this one: a combined column has one gender",
                position,
                at(location),
                format!("{} [{}]", gender_name(*first), gender_term(*first)),
                format!("{} [{}]", gender_name(*this), gender_term(*this))
            ),
            Diagnostic::ValueKinds { first, first_kind, second, second_kind, meeting, location } => match meeting {
                KindMeeting::Compare => write!(
                    f,
                    "`{}`{} is {} and `{}` is {}: a comparison is between values of one kind",
                    first, at(location), first_kind.described(), second, second_kind.described()
                ),
                KindMeeting::Pattern => write!(
                    f,
                    "`{}`{} is {}: `सदृश-` matches a pattern in text",
                    first, at(location), first_kind.described()
                ),
                KindMeeting::Arithmetic => write!(
                    f,
                    "`{}`{} is {}: arithmetic is of numbers",
                    first, at(location), first_kind.described()
                ),
                KindMeeting::Assign => write!(
                    f,
                    "`{}`{} holds {} and `{}` is {}: the value written to a column is of the column's kind",
                    first, at(location), first_kind.described(), second, second_kind.described()
                ),
                KindMeeting::Combine(position) => write!(
                    f,
                    "column {} of the queries a set operation combines{} is {} in the first and {} in this one: a combined column holds one kind of value",
                    position, at(location), first_kind.described(), second_kind.described()
                ),
            },
            Diagnostic::DateConstantForm { text, instead, location } => {
                write!(f, "`\"{}\"`{} stands for a date, and a date is written year-month-day", text, at(location))?;
                match instead {
                    Some(iso) => write!(f, ": `\"{}\"`", iso),
                    None => write!(f, ", as `\"2023-06-15\"`"),
                }
            }
            Diagnostic::RangeReversed { low, high, location } => write!(
                f,
                "the range from `{}` to `{}`{} runs from the larger bound to the smaller, so it holds no value: a range names its smaller bound first, `{} च {} च इत्यनयोः मध्ये`",
                low, high, at(location), high, low
            ),
            Diagnostic::PatternWithEquals { text, location } => write!(
                f,
                "`\"{}\"`{} holds `%`, which stands for any text in a pattern, and `सम-` compares whole values: a pattern is matched with `सदृश-`, as `… \"{}\" इत्यनेन सदृशम् अस्ति`",
                text, at(location), text
            ),
            Diagnostic::OuterJoinUndone { attribute, join_word, location } => write!(
                f,
                "the rule tests `{}`{}, which a row left unmatched by the `{}` lacks, so the rule keeps only matched rows: test it inside the join's rule (`… च … च इति {}`) to keep every row, or join with `मेलनेन`",
                attribute, at(location), join_word, join_word
            ),
            Diagnostic::FanOutAggregate { aggregate, source, joined, location } => write!(
                f,
                "`{}`{} counts each row of `{}` once for every row of `{}` joined to it, since the join pairs the key of `{}` with `{}`: take it from `{}` without the join, or join a named query that gives one row for each row of `{}`",
                aggregate, at(location), source, joined, source, joined, source, source
            ),
            Diagnostic::JoinKeyOfOtherTable { attribute, names, key, key_table, location } => write!(
                f,
                "`{}`{} names a `{}`, and is compared with `{}`, the key of `{}`: a join rule pairs an attribute with the key of the table it names",
                attribute, at(location), names, key, key_table
            ),
            Diagnostic::TableNotDeclared { word, near, tables, location } => {
                write!(f, "`{}`{} is no declared table", word, at(location))?;
                if near.is_empty() && !tables.is_empty() {
                    return write!(f, "; the declared tables are {}", quoted(tables));
                }
                did_you_mean(f, near)
            }
            Diagnostic::ReservedResultName { name, location } => write!(
                f,
                "`{}`{} is the name of a built-in function, so it cannot name a result (`… इति आख्या`): choose another name",
                name, at(location)
            ),
            Diagnostic::SeveralPrimaryKeys { word, location } => write!(
                f,
                "`{}`{} is a second primary key (`प्राथमिक`): a table has one",
                word, at(location)
            ),
            Diagnostic::DuplicateColumnName { name, location } => write!(
                f,
                "two columns{} are both named `{}`",
                at(location), name
            ),
            Diagnostic::CounterNotIntegerKey { word, location } => write!(
                f,
                "`{}`{}: only an integer primary key counts by itself (`प्राथमिकी क्रमिका … पूर्णाङ्कः`)",
                word, at(location)
            ),
            Diagnostic::RequiredAndOptional { word, location } => write!(
                f,
                "`{}`{} is marked both required and optional",
                word, at(location)
            ),
            Diagnostic::TargetCannotAddColumn { word, marker, location } => write!(
                f,
                "`{}`{} is marked `{}`, and SQLite cannot add such a column to a table that already exists: add it without `{}`, or declare the table again with it",
                word, at(location), marker, marker
            ),
            Diagnostic::NameTooLong { name, bytes, location } => write!(
                f,
                "`{}`{} is {} bytes, and PostgreSQL keeps only 63 bytes of a name (about 21 Devanagari letters): use a shorter name",
                name, at(location), bytes
            ),
            Diagnostic::MissingVerb { count, verb, vachana, location } => write!(
                f,
                "the statement{} has no verb: {} selected, so it ends with the {} `{}` before `।`",
                at(location),
                if *count == 1 { "1 column is".to_string() } else { format!("{} columns are", count) },
                number_label(*vachana),
                verb
            ),
            Diagnostic::ExternalValueUnused { name } => write!(
                f,
                "`{}` is declared as an external value (`बाह्या सञ्ज्ञा`) but not used: remove the declaration, or use the value",
                name
            ),
            Diagnostic::ExternalValueWithoutType { name } => write!(
                f,
                "the external value `{}` meets no column or value to take its type from: compare it with a column, give it to one, or make it a function's operand",
                name
            ),
            Diagnostic::ExternalValueTwoTypes { name, first, second } => write!(
                f,
                "the external value `{}` stands for {} in one place and for {} in another; one external value has one type, so declare one for each",
                name, first, second
            ),
            Diagnostic::NoEquivalentInTarget { name, target, location } => write!(
                f,
                "`{}`{} has no equivalent in {}, so this query cannot be compiled for it",
                name, at(location), target
            ),
        }
    }
}

/// `` `a`, `b` `` for a list of names.
fn quoted(names: &[String]) -> String {
    names.iter().map(|n| format!("`{}`", n)).collect::<Vec<_>>().join(", ")
}

/// `` both `a` and `b` `` or `` each of `a`, `b` and `c` ``.
fn both(names: &[String]) -> String {
    match names {
        [a, b] => format!("both `{}` and `{}`", a, b),
        [rest @ .., last] if !rest.is_empty() => format!("each of {} and `{}`", quoted(rest), last),
        _ => quoted(names),
    }
}

/// `; did you mean …?` when something is spelled nearly the same.
fn did_you_mean(f: &mut fmt::Formatter<'_>, near: &[String]) -> fmt::Result {
    match near {
        [] => Ok(()),
        [one] => write!(f, "; did you mean `{}`?", one),
        many => write!(f, "; did you mean one of {}?", quoted(many)),
    }
}

impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_form_in_english_and_sanskrit() {
        assert_eq!(form_name(Vachana::Eka, Vibhakti::Tritiya), "singular instrumental [एकवचनम्, तृतीया विभक्तिः]");
        assert_eq!(gender_number_label(Linga::Feminine, Vachana::Eka), "feminine singular [स्त्रीलिङ्गम्, एकवचनम्]");
    }

    #[test]
    fn nearest_by_spelling() {
        assert_eq!(edit_distance("लेखकाणाम्", "लेखकानाम्"), 1);
        assert_eq!(nearest("लेखकाणाम्", ["लेखकः", "लेखकानाम्", "लेखकाः"]), vec!["लेखकानाम्"]);
        assert!(nearest("मूल्यम्", ["शीर्षकम्"]).is_empty());
    }

    #[test]
    fn the_owners_example() {
        let d = Diagnostic::CollectionNotPlural {
            word: "प्रवाहेण".into(),
            stem: "प्रवाह".into(),
            vachana: Vachana::Eka,
            vibhakti: Vibhakti::Tritiya,
            instead: Some("प्रवाहैः सह".into()),
            one_row: None,
            location: None,
        };
        assert!(d.to_string().starts_with("`प्रवाहेण` is the singular instrumental [एकवचनम्, तृतीया विभक्तिः] of `प्रवाह`"), "{}", d);
    }
}
