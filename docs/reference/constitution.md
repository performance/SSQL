### **SSQL (संस्कृतम् SQL): The Constitution**

This constitution guides how SSQL the language is developed and how this project is managed. It is meant to help resolve design conflicts that arise during language development. It describes the core guiding principles.
For a comprehensive, up-to-date list of what SSQL can do today, please see the reference documentation.

#### **`प्रस्तावना` (Why SSQL exists)**

All Samskrutam speakers who tried my earlier experiments with programming in Samskrutam
unambiguously said the same thing: braces, brackets and borrowed keywords made
programming look foreign and daunting. They expressed a very strong preference for a language
that is wholly Samskrutam.

SSQL is one such language for relational data. It is a relational query
language in its own right. Its words and sentences are all valid Samskrutam,
and its meaning comes from the relational model. SSQL compiles to the query
languages of existing databases, which store the data and run the queries,
and it aims to support as many of them as it can. Today it compiles to SQL
for SQLite and PostgreSQL, and more targets will be added over time.

It is written primarily for Samskrutam speakers wishing to
work with data. It also happens to be a very good way for someone to learn Samskrutam through a language
whose ideas they already know or can easily try out by themselves. The purpose of any language is communication. SSQL enables communication between people and databases, and among people about data.

#### **१. `मूलदृष्टिः` (The Core Vision)**

The core abstraction is that a person writing a statement in this language is speaking to a person or an agent who will go and do it: for example, as a
`स्थपतिः` (master architect of buildings) instructs a `सहायकः` (assistant). That sets the tone of the whole language. A
query is a courteous **instruction**, given in the passive imperative
(`कर्मणि लोट्`), so the sentence is about the thing to be done:
`आह्रियताम्` "let it be fetched", `निवेश्यताम्` "let it be put in",
`परिवर्त्यताम्` "let it be changed", `निष्कास्यताम्` "let it be removed",
`रच्यताम्` "let it be made".

SSQL leans heavily on and uses the grammar of Samskrutam.
A case ending (*vibhakti*) states the role (*kāraka*) a word plays: the
source of the data, the condition, the owner of a value. It subscribes to the belief that stating the role
in the word itself expresses intent more naturally than placing a keyword
in a fixed position. (SSQL still keeps one order of clauses for now, so that
every query reads the same way; the meaning is carried by the endings.)

**The founding axiom: every valid SSQL program is valid Samskrutam.**
Grammatical correctness is non-negotiable. With it comes a second promise:
**every valid program has exactly one reading.** The compiler turns that
reading into SQL written for the chosen database, using that database's own
form for each construct. When a database has no form for a construct, the
compiler refuses the query for that database and says why. Each database
runs its own SQL in its own way, for example in how precisely it stores
fractions or how it compares text; the reference documentation lists the
known differences.

#### **२. `अनुल्लङ्घनीयाः नियमाः` (The Inviolables)**

These rules hold above every aim in §३. Where a rule has exceptions, they are listed with the rule itself.

1. **Native script.** SSQL is written in Devanāgarī letters, Devanāgarī
   numerals (`०`–`९`) and the daṇḍa (`।`). The goal is to eventually remove
   every exception. Some are allowed now, because SSQL is early in its
   adoption and must work with the databases and tools that exist. An
   exception is allowed only where it is the pragmatic choice, and each must
   give a reason and a path to removing it. The list is kept as short as
   possible: it may change, and any exception may be removed once a native
   form is found. These are the current exceptions:

   | Exception | Why | Said aloud | Toward removing it |
   |---|---|---|---|
   | `" "` around a text value | a value is data, and data may be in any language | the value itself | none needed |
   | `" "` around the stored name of a table or attribute (`"books" इति आख्या`) | to work with databases whose names already exist | the name, understood as quoted | a database created in SSQL can store Samskrutam names (`"पुस्तकानि" इति आख्या`) |
   | comments (`//`) | notes for a reader | skipped when the query is read | to be decided |
   | the decimal point (`०.९०`) | numbers with fractions | being settled with Samskrutam scholars | a native form, if one is found |
   | the minus sign of a negative constant (`-५`) | a numeral written in digits shows no gender for a declined word to agree with | being settled with Samskrutam scholars | the declined `ऋणात्मक`, already used for attributes (`ऋणात्मकम् मूल्यम्`) |
   | `\"` and `\\` inside a text value (a quote or a backslash) | part of the data | skipped when the query is read | none needed |

   The compiler rejects parentheses, commas, semicolons, Latin digits,
   underscores and hyphens, and shows the Samskrutam way to write each one,
   where there is one.
2. **Native words.** Every word is Samskrutam, well formed, and used in a
   sense Samskrutam gives it. Words of Samskrutam origin in their modern
   senses are welcome (`उत्पादः`, `कक्षा`). Borrowed words,
   transliterations, badly formed words and calques (a Samskrutam word
   forced into an English word's sense when Samskrutam says it differently)
   are kept out. A compound is one word, joined by sandhi.
3. **Speakable.** A query can be read aloud and written down again from
   dictation, by a person or by speech recognition. Every form outside the
   exceptions above meets this criterion. A form that two listeners would
   write down differently is a candidate for simplification or removal.
4. **Grammar is enforced.** Errors in case, gender and number stop
   compilation. Every name a writer introduces is declared with its stem,
   gender and number, so the compiler knows them for certain. Every SSQL
   tool follows the same grammar: the compiler, the playground, the editor
   support and the Python package.
5. **The source is SSQL.** A program's meaning lives in its Samskrutam
   text. The SQL the compiler produces is output, like a compiler's machine
   code.

#### **३. `प्राथम्यक्रमः` (The Order of Priority)**

The founding axiom, the inviolables (§२), grammar as meaning (§४) and
safety (§६) always hold. The aims below, and the clarity guidance in §५ that
serves them, are ranked: when two conflict, the earlier one wins:

1. **Natural speech.** A construct is said the way a speaker would say it. Natural Samskrutam is a settled
   standard, largely defined by the grammar itself. Learners grow toward
   it, and the language holds to it.
2. **Clarity for a beginner reading aloud.** This governs how examples,
   tutorials and messages are written. For instance, they name the parts of
   a query one by one, even where nesting is possible or is the usual idiom
   in English-based SQL.
3. **One form per construct:** a well-defined vocabulary, and one canonical way to say each
   thing.
4. **Ease of implementation.**
5. **Compatibility with earlier SSQL.** This comes last. A wrong form is
   removed, even if old queries use it. Each such change is released under a
   new version number, so users know that something which compiled before
   is now refused.

#### **४. `व्याकरणमूलः अर्थः` (Grammar as Meaning)**

A construct takes the grammatical form that a speaker would naturally use for its role
in the operation. Every new construct is argued from its role, and must be
consistent with the cases below.

| Case | Role | Example |
|---|---|---|
| `प्रथमा` (nominative) | what is fetched; the subject of the passive verb; a name given with `इति` | `शीर्षकम् च मूल्यम् च आह्रियेताम्` |
| `द्वितीया` (accusative) | the object of a verb of action that has been completed (an absolutive, such as `विशोध्य` "having subtracted") | `मूल्यात् अपकर्षम् विशोध्य अवशिष्टम्` |
| `तृतीया` (instrumental) | the table joined; the condition; grouping and order; the measure of equality; the divisor | `इति नियमेन`, `इति समूहेन`, `इत्यनेन समम्` |
| `चतुर्थी` (dative) | the one to whom something is given, such as a permission | (no construct uses it yet) |
| `पञ्चमी` (ablative) | the source of the data, and the table rows are removed from; the baseline of a comparison; what is subtracted from | `पुस्तकेभ्यः`, `२० इत्यस्मात् अधिकम्` |
| `षष्ठी` (genitive) | the owner of a value; what a function works on | `पुस्तकस्य शीर्षकम्`, `मूल्यस्य योगः` |
| `सप्तमी` (locative) | the table that rows are put into or changed in; the set a value is looked for among | `पुस्तकेषु … निवेश्यताम्`, `… इत्येषु अस्ति` |

Grammatical number follows meaning. A table is a collection, so its name is
plural. A name for a single value is singular. Tables, attributes and named
queries are declared in the singular or the plural; the dual appears where
exactly two things are joined, as in the verb `आह्रियेताम्`.

#### **५. `स्पष्टतायाः सिद्धान्तः` (Clarity)**

- **Name the parts.** A query built from parts names each part first
  (`इति आख्या`) and then uses it, so that it reads aloud as a sequence of
  sentences. A view (`इति दृश्यम्`) names a part that several queries
  share.
- **Group only where grouping changes the meaning.** Where words must be
  read together, for example when an "or" must apply before an "and", the
  group is quoted with `यत् … इति`. A group that changes nothing is an
  error. (`इति समूहेन`, which groups rows, is a separate construct.)
- **Errors teach.** A message points at the word, says what is wrong in
  terms a learner understands, and shows the correct Samskrutam.

#### **६. `सुरक्षा नियतता च` (Safety and Predictability)**

- Every name in a query is checked against the declared schema before
  anything runs.
- The same query always compiles to the same SQL.
- A function (`शुद्धम् कार्यम्`) is pure: given the same values it always
  returns the same one value, and returning it is its only effect.

#### **७. `परिवर्तनस्य विधानम्` (The Law of Change)**

- A new SSQL construct is added only if it is needed to say something about
  relational data. It earns a form of its own only when what it says cannot
  be said clearly by naming its parts with forms that already exist. A new
  construct is never added only to support one particular database.
- A change to the grammar or the vocabulary begins as a written proposal
  (`प्रस्तावः`). It is reviewed for its Samskrutam and for its relational
  meaning, and the maintainer decides.
- This constitution changes the same way. Where it is silent or unclear,
  the maintainer's decision is added to it, so the same question is
  settled only once.

This is our constitution. It is a charter for SSQL, the language, its
compiler and the project, and an invitation to explore relational computing through the precision and
beauty of Samskrutam.
