# Changelog

Each release lists what a user may have to change first. The rules for
version numbers are in [RELEASING.md](RELEASING.md).

## 0.4.0 (2026-12-10)

Three things to change. The first: a table is never dual (see Changed). A
table or named query declared `द्विवचनम्` is now an error; declare it in the
plural:

```
before: दम्पती इति पटलम् "couples" इति आख्या दम्पति इति पुंलिङ्गम् द्विवचनम् …
after:  दम्पतयः इति पटलम् "couples" इति आख्या दम्पति इति पुंलिङ्गम् बहुवचनम् …
```

and read it in the plural (`दम्पतिभ्यः`, not `दम्पतिभ्याम्`). The other two
are for stems that were declined wrongly (see Fixed):
- a stem ending in ऊ: a declaration that followed the old error and wrote
  `वधुः … वधू इति स्त्रीलिङ्गम्` must now write `वधूः`;
- a one-syllable feminine in ई (`श्री`, `धी`) and `लक्ष्मी`, `तन्त्री`, `तरी`,
  `अवी`: the nominative singular has a visarga, `श्रीः … श्री इति
  स्त्रीलिङ्गम्`, and `श्री` gives `श्रिया`, no longer `श्र्या`.

Every other source that compiled on 0.3.1 compiles to the same SQL. The version is MINOR because the lexer now reads every word
differently (RELEASING.md).

### Changed

- **A table is never dual.** The dual says exactly two: `ग्रन्थाभ्याम्` is
  "from the two books", true only of a table with exactly two rows. A table
  names a class of rows, however many it holds, and the plural does that even
  for one (Pāṇini 1.2.58, जात्याख्यायामेकस्मिन् बहुवचनमन्यतरस्याम्). A word
  whose sense is a pair is no exception: `दम्पती` is one couple, and a table
  of couples is `दम्पतयः`. So:
  - a table or named query declared `द्विवचनम्` is refused, with the plural
    to declare instead;
  - a dual form of a table or named query is refused wherever it stands, with
    the form that place takes:

    ```
    `ग्रन्थाभ्याम्` is the dual of `ग्रन्थ`, and the dual says exactly two; a table or named query names a class of rows, however many it holds: write `ग्रन्थैः सह`
    ```

    Before, such a form was taken without any error in a join, an insert, an
    update or a delete, and failed with an unrelated parse error elsewhere.

  The dual stays for what is two: two columns (`आह्रियेताम्`), a range's two
  bounds (`इत्यनयोः`). `ssql decline` still prints every dual form.
- **A nasal may be typed as an anusvāra.** Keyboards and speech input write
  `संख्या`, `शीर्षकं`; the compiler used to reject both. It now reads each
  word in the standard spelling before anything else:
  - an anusvāra before a stop is that stop's nasal (`संख्या` is read as
    `सङ्ख्या`, `संज्ञा` as `सञ्ज्ञा`);
  - an anusvāra at the end of a word is `म्` (`शीर्षकं` is read as
    `शीर्षकम्`);
  - before श ष स ह र य ल व it stays an anusvāra (`संस्कृतम्`).

  The letter after the anusvāra alone decides, so nothing is guessed, and
  both spellings compile to the same SQL. Quoted text is data and is kept as
  typed. Chandrabindu, nukta and `_` are still rejected.
- **Names are reported in the standard spelling:** `parameters`, the
  `-- Bind:` comment and error messages. An application that binds values by
  name can turn its own keys into that spelling with the new
  `ssql.standard_spelling(word)` (Python) or `standard_spelling_wasm(word)`.
- **`--lint` LINT-003 is a note, not a warning.** It names each word typed
  with an anusvāra where the standard spelling has `म्` or a class nasal,
  with the standard spelling, and no longer makes `--lint` exit with 1. The
  linter no longer looks inside `--` comments.
- **In VS Code (LSP),** such a word has an information note with two quick
  fixes: the word, and every such word in the file. In the playground it has a
  ℹ️ note. Both editors highlight either spelling of a keyword.

### Added

- **A hint for a word missing its final virāma.** Phonetic keyboards drop
  it. When a source fails to compile, the error now also names each word that
  is an SSQL word with a final virāma:

  ```
  Hint: `शीर्षकम` at line 1, column 13 is not an SSQL word here, but `शीर्षकम्` is; did you mean `शीर्षकम्`, with a virāma?
  ```

  - The hint is given only when the virāma form is a keyword, a form of a
    schema table or column, or a name the source declares. A word like `पूरक`
    gets none.
  - A source that compiles never gets one.
  - In VS Code the hint is on the word, with a quick fix.
- **The vocative, and all 24 forms.** `ssql decline <stem> <gender>`, with no
  number, prints every form of the stem: seven cases and the vocative
  (`sambodhana`) in each of the three numbers. With a number it prints that
  number's eight. No place in a query takes a vocative, so the compiler never
  reads one as a name.
- The WASM lint JSON gains `severity` (`"warning"` or `"info"`) and, for a
  note about one word, `span` (its byte range). The `tokens` command gives
  each token's `source_len`, its length as typed.

### Fixed

- **A stem ending in ऊ was declined as if it ended in उ:** `वधू` gave `वधुः`,
  `वधोः`, `वधौ`, and a correct declaration was refused with "the nominative is
  `वधुः`". It is now declined by its own paradigm, in all three genders:
  - feminine nouns as `वधू` (`वधूः`, `वध्वाः`, `वध्वाम्`); `पुनर्भू` and the
    other -भू words that take यण् keep it before every vowel ending
    (`पुनर्भ्वम्`);
  - a one-syllable stem, a stem ending in the root `भू` and a word ending in
    `भ्रू` as `भ्रू` and `स्वयम्भू` (`स्वयम्भुवः`);
  - other masculine stems as `खलपू` (`खलप्वः`);
  - a neuter stem shortens to उ (`खलपु`), as before.
- **Every feminine ई-stem was declined as `नदी`.** It still is, unless:
  - it has one syllable (`श्री`, `धी`): `श्रीः`, `श्रियम्`, `श्रिया`, `श्रियः`;
  - it is `लक्ष्मी`, `तन्त्री`, `तरी` or `अवी`: `लक्ष्मीः`, then `नदी` forms;
  - it ends in `श्री` or `ह्री` (`सुश्री`): as `श्री`;
  - it is `स्त्री`: `स्त्री`, `स्त्रियम्`, `स्त्रियै`.
- **Neuter इ- and ई-stems** were refused as "not supported yet". They are now
  declined: `वारि` (`वारिणा`, `वारीणि`), `दधि` (`दध्ना`); a neuter ई-stem
  shortens to इ (`ग्रामणि`).
- **Masculine ई-stems built on a root in ई** are now declined: `ग्रामणी`
  (`ग्रामणीः`, `ग्रामण्यः`, `ग्रामण्याम्`), `सुधी` (`सुधियः`), `नी`, and words
  ending in `क्री`, `श्री`, `प्री`, `ह्री`. Any other masculine in ई is
  still refused, now with the stem to declare: a word like `कर्मचारी` is the
  nominative of the इन्-stem `कर्मचारिन्`.
- **A word whose form has several readings** fills the slot of each.
  `ग्रामण्याम्` is the genitive plural and the locative singular of
  `ग्रामणी`; `ग्रामण्याम् योगः` was a parse error, because the compiler kept
  only one reading of each word, chosen in a fixed order. A word now keeps
  every reading, and a slot whose case that order could hide reads it in its
  own case.
- **A column declared plural or dual** gets an error that says what to declare
  for that stem: its singular, or, for a count, `<stem>सङ्ख्या` (`दृष्टयः`
  → `दृष्टिसङ्ख्या`, as `viewCount` for `views`), or a table of their own.
- **A keyword used as a declared name or stem** (`सूची`) is named in the
  error. It used to be "Expected Identifier at byte offset 850".
- Positions in lexer errors, and the ranges of words in the editor and the
  playground, now point into the text as typed. Before, a word holding an
  invisible character (ZWJ, ZWNJ) could shift them.

## 0.3.1 (2026-12-08)

Nothing to change: every source that compiled on 0.3.0 compiles to the same
SQL.

### Added

- **Each external value's type, as data.** The Python
  `CompilationResult.parameter_types` has the same shape as `parameters`: one
  list per SQL statement, one entry per value, in binding order. Each entry is
  the type the schema gives the value (`"integer"`, `"text"`, `"numeric"`,
  `"date"`), or `None` for a value nothing gives a type, i.e. one used only as
  a function's operand. These are the types the `-- Bind:` comment shows, so
  an application no longer needs to parse that comment.

  ```python
  r = compiler.compile_safe(source)
  r.parameters       # [["नवशीर्षकम्", "नवमूल्यम्"]]
  r.parameter_types  # [["text", "numeric"]]
  ```

- **The WebAssembly `compile_ssql_wasm` JSON** gains the same two fields,
  `parameters` and `parameter_types` (`null` for an untyped value). Both are
  empty lists when `ok` is false.

### Changed

- **Dependency updates:**
  - serde 1.0.230, pin-project-lite 0.2.19 and tokio 1.54.1; the earlier
    versions had been yanked, and tokio also had RUSTSEC-2026-0386;
  - in the WebAssembly bundle, serde_json 1.0.157, for RUSTSEC-2026-0649,
    -0650 and -0659. The 0.3.0 bundle shipped 1.0.154, because the release
    audit checked only the main lockfile; it now checks both.

## 0.3.0 (2026-12-08)

### Breaking

- **An inserted value is given as UPDATE gives a changed one,
  `<column> <value> इति`.** The bare pair `<column> <value> च` is no longer
  valid. With several pairs, each one ends `इति च`; a single pair takes no
  `च`.

  ```
  0.2.1:  पुस्तकेषु शीर्षकम् "नवग्रन्थः" च मूल्यम् ३० च निवेश्येताम् ।
  0.3.0:  पुस्तकेषु शीर्षकम् "नवग्रन्थः" इति च मूल्यम् ३० इति च निवेश्येताम् ।
  ```

- **OFFSET takes `इति`, as LIMIT does:** `१० इति मित्या २० इति अपसारेण`
  (was `… २० अपसारेण`).
- **A raw `?` in SSQL source is an error.** Declare a named external value
  (`लक्ष्यम् इति बाह्या सञ्ज्ञा ।`) and write its name where the value goes.
- **External values are numbered in declaration order, in each SQL statement
  separately:** `?1, ?2, …` for SQLite, `$1, $2, …` for PostgreSQL. A value
  used twice keeps its number. Before 0.3.0, placeholders were numbered in the
  order the SQL used them, so an UPDATE's values could come out swapped.
  **Check the order your application binds in.** A `-- Bind:` comment above
  each statement gives the order, and the Python `CompilationResult.parameters`
  gives the same as data.
- **New errors for external values:**
  - a value that is declared but never used;
  - a value with a column's name;
  - a value that nothing gives a type to;
  - a value used as text in one place and as a number in another.
- **The compound `बाह्यसञ्ज्ञा` is an error:** the declaration is two words,
  `बाह्या सञ्ज्ञा`.

### Added

- External values work as INSERT values, LIMIT and OFFSET (as whole numbers),
  and as a function's further operand (`मूल्यस्य नवमूल्यम् इत्यनेन सन्निकटनम्`).
- `CompilationResult.parameters` in the Python package: one list of value
  names per SQL statement, in binding order.
- A column used as an INSERT value is a compile error. It used to compile to
  SQL that failed when it ran.

### Fixed

- A long INSERT no longer takes exponential time to parse. Before the fix, 20
  columns took about 50 s; now they take about 10 ms.
- Parsing now stops, with an error, when a statement tries far more readings
  than its length allows. This also applies in the browser playground, which
  has no timeout.
- An external value or alias whose name ends in `-तः`, `-नः`, `-याः` or `-सु`
  (e.g. `नवस्रोतः`, `लक्ष्यजनः`) is now accepted. Its case had been guessed
  from its ending.
- Dependency updates for security advisories in the bundled SQLite (test-only),
  `serde_json` and `url`.

## 0.2.1 (2026-11-05)

First public research preview.
