# Changelog

Each release lists what a user may have to change first. The rules for
version numbers are in [RELEASING.md](RELEASING.md).

## 0.7.0 (2026-12-17)

A source written for 0.6.1 may need the changes listed under **Breaking**.
Each was a query that compiled and then gave wrong rows, or no rows, or
failed only when the database ran it. Each refused form gets a message that
names the fix.

### Breaking

- **Values of one kind meet.** A comparison, arithmetic, a value written to
  a column and the columns a set operation combines take values of one
  kind: numbers, text, dates, or true and false. SQLite compared text with a
  number silently and kept every row; PostgreSQL refused the SQL when it ran.

  ```
  पुस्तकेभ्यः भाषा २० इत्यस्याः अधिका अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।
  ```

  now stops with "`भाषा` is text and `२०` is a number: a comparison is
  between values of one kind". Compare an attribute with a value of its own
  kind.
- **A date constant is written year-month-day.** `"15-06-2023"` compiled and
  was compared as text. It now stops, and the message gives the same date as
  `"2023-06-15"`.
- **A range names its smaller bound first.** `मूल्यम् ३० च १० च इत्यनयोः मध्ये`
  holds no value and matched no row. Write `मूल्यम् १० च ३० च इत्यनयोः मध्ये`.
- **A pattern is matched with `सदृश-`.** `शीर्षकम् "The%" इत्यनेन समम्`
  compared the title with the text `The%` and matched nothing. Write
  `शीर्षकम् "The%" इत्यनेन सदृशम्`. Text holding `%` compared with `सम-` now
  stops.
- **A left, right or full join keeps its unmatched rows.** A rule (`… इति
  नियमेन`) that tests an attribute of the optional side keeps only matched
  rows, which undid the outer join. Test it inside the join's rule:

  ```
  पुस्तकेभ्यः
      समीक्षाभिः सह समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति च समीक्षायाः मूल्याङ्कनम् ४ इत्यस्मात् न्यूनम् नास्ति च इति वाममेलनेन
      पुस्तकस्य शीर्षकम् च समीक्षायाः मूल्याङ्कनम् च
  आह्रियेताम् ।
  ```

  An emptiness test (`रिक्त-`) in the rule is kept as before.
- **A subquery names the enclosing query's row with its genitive.** Inside
  `यत् … इति`, an attribute named alone is the subquery's own. One that only
  the enclosing query's table has was silently the enclosing row's, so a
  slip read the wrong attribute (25 books where 3 were meant). It now stops:

  ```
  पुस्तकेभ्यः
      लेखकसङ्ख्या यत् लेखकेभ्यः नाम "K%" इत्यनेन सदृशम् अस्ति इति नियमेन लेखकसङ्ख्या आह्रियताम् इति इत्यासु अस्ति इति नियमेन
      शीर्षकम्
  आह्रियताम् ।
  ```

  says "`लेखकसङ्ख्या` is a column of `पुस्तक`, which the enclosing query
  reads; this subquery reads `लेखक`". Name the enclosing row as
  `पुस्तकस्य लेखकसङ्ख्या`, or the attribute of the subquery's own table that
  was meant (here `सङ्ख्या`). When the subquery reads the same table as the
  enclosing query, the genitive could name either row, so it stops too:
  name the enclosing rows as a named query and use that name's genitive.
- **An aggregate over a join counts each source row once.** A join whose rule pairs
  the source's key with an attribute of the joined table (each sale with its
  items) gives each source row once for every joined row. A sum, average or
  count of the source's own attributes counted them again (3939.66 where
  1969.83 was the total). It now stops; take the aggregate from the source
  alone, or join a named query that gives one row for each source row. A
  join to a lookup table, the joined table's attributes, `लघुतमम्`,
  `महत्तमम्` and a distinct count are unaffected.
- **A join rule pairs an attribute with the key of the table it names.**
  `पुस्तकस्य प्रकाशकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा` paired each book with
  the author whose number is its publisher's. An attribute whose stem begins
  with another table's stem (`प्रकाशक-`), or that is declared tied to another
  table (`… बद्धा`), compared with a table's key now stops.
- **`लब्धम्` is the exact quotient.** `परिमाणम् २ विभज्य लब्धम्` on a
  whole-number attribute gave the whole part (3 for 7 / 2); it now gives
  3.5. The SQL is `CAST(t1.quantity AS REAL) / 2` on SQLite and
  `CAST(t1.quantity AS DOUBLE PRECISION) / NULLIF(2, 0)` on PostgreSQL. For
  the whole quotient, write `परिमाणस्य २ इत्यनेन पूर्णलब्धिः`.

### Fixed

- **A subquery reads the table it names.** In a query that reads a named
  query made from a table, a subquery that read that table read the named
  query instead: `… यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति …` compiled
  to `(SELECT AVG(t3.price) FROM सस्त t3)`, the average over the named
  query's rows. It now reads `books`.
- A subquery may name a row of an enclosing named query with its genitive;
  it was refused as "not joined".
- The SQL importer writes a division of two whole numbers as `पूर्णलब्धिः`,
  so the imported query keeps its meaning.

### Changed

- **A disagreeing adjective names the columns it agrees with.** The slip
  may be the column: "… write `न्यूनम्`. If another
  column was meant, this one agrees with `न्यूनः`: `वस्तुसूच्याः भण्डारः`".
- **Refused slips are named where they were made.** Each of these got a
  message about another word:
  - two list items with no `च` between them (`मूल्यम् भाषा च`) now say so and
    give `मूल्यम् च भाषा च`;
  - a join with no rule (`लेखकैः सह` with no `… इति मेलनेन`) gives the
    join's form;
  - two tables in the ablative (`पुस्तकेभ्यः लेखकेभ्यः`) suggest joining the
    second with `लेखकैः सह … इति मेलनेन`;
  - an empty value compared with a pronoun (`रिक्ता इत्यनया समा`) gives
    `… रिक्ता अस्ति`;
  - a parse with several errors reports the first one, its cause.
- The quick reference says how NOT IN treats an empty value (as SQL does:
  no row is kept), how a subquery names the enclosing row, and how a join
  can repeat rows.

## 0.6.1 (2026-12-15)

Every source that compiled with 0.6.0 compiles the same way.

### Added

- **A lint for names that are words for the parts of a database.** A
  declared stem that is `स्तम्भ` (column), `पङ्क्ति` (row), `पटल` or
  `सारणी` (table), alone or ending a compound, gets a warning (LINT-006):
  a name says what the data holds, such as `शीर्षकम्` or `मूल्यम्`. Each of
  these words has a sense of its own (a pillar, a line, a layer, a
  channel), and where that sense is meant the name stays. The warning shows
  with `--lint`, in the editor and in the playground.
- **The quick reference has a Names section**: the University Bookstore's
  tables and attributes with their genders, and how to translate a SQL
  example that uses stand-in names such as `col1`. `llms.txt` gives the same
  guidance to AI assistants, with the constitution's rules for a new name.

### Changed

- **A Devanāgarī numeral inside a name gets a message that says why.** A
  name such as `मूल्यम्२` was already refused, with a message that asked to
  declare it. It now reads: "contains a numeral; a name holds no numerals:
  write the number as a word, as in `द्वितीयमूल्यम्`", as a Latin digit
  already did.
- In the examples, the scratch table of `50_drop_table.सं` is
  `अस्थायिपुस्तकानि`, temporary books.

## 0.6.0 (2026-12-15)

A source written for 0.5.3 may need the changes listed under
**Breaking**. Each refused form gets a message that names the fix.

### Breaking

- **Every name you give declares its stem, gender and number**, as tables,
  attributes and named queries already do. This covers a name given in a
  query's results, a pure function's name, and each of its parameters.
  Each names one value, so each is singular. A quoted name is the
  database's own and declares nothing.

  ```
  before: मूल्यस्य योगः सकलमूल्यम् इति आख्या
  after:  मूल्यस्य योगः सकलमूल्यम् इति आख्या सकलमूल्य इति नपुंसकलिङ्गम् एकवचनम्

  before: द्विगुणितम् इति शुद्धम् कार्यम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च
              मूल्यम् इति वास्तविकः दीयते …
  after:  द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम्
              रच्यताम् यत्र वास्तविकः प्रतिदीयते च
              मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते …
  ```

  Agreement with such a name follows its declaration: a feminine name
  takes `इत्यस्याः अधिका`. In the examples, the view's result
  `विक्रीतप्रतयः` is now `विक्रीतप्रतिसङ्ख्या` ("the number of copies
  sold"), a singular name for one value.
- **`//` is the one comment form.** SQL's `--` and `/* … */` are refused,
  with a hint to write `//`.

  ```
  before: -- the cheap books
  after:  // the cheap books
  ```
- **A name is written wholly in Devanāgarī.** A Latin digit inside a word,
  as in `मूल्य1`, is refused: write the number as a word.

  ```
  before: मूल्य1 इति आख्या …
  after:  द्वितीयमूल्यम् इति आख्या द्वितीयमूल्य इति नपुंसकलिङ्गम् एकवचनम्
  ```
- **A pure function's body is pure.** A body that reads the clock, draws a
  random number, reads a table, combines rows or uses a window is refused.
  The clock or the number becomes a parameter, and the query gives it:

  ```
  before: … दीयते अद्यतनक्षणः इति उत्तरम् प्रतिदीयताम् …
  after:  declare a parameter for the time, and call the function with
          `अद्यतनक्षणः` as its argument
  ```
- `शर्त` and `डेटा` join the words SSQL refuses as foreign: use `नियमः`
  and `दत्तांशः`.

### Fixed

- `प्ररूपितकालः` (a formatted date) gave SQLite its arguments in the
  wrong order, so it was empty on every row. It is
  `strftime(format, date)` now.
- A one-value named query used inside another named query compiled to a
  table that does not exist. It compiles to the named query now.
- A pure function's body without its parameter compiled to invalid SQL,
  `(5)(t1.price)`; it compiles to `(5)`.
- A named query holding one value, compared as a value, takes the gender
  it was declared with.

### Added

- **The quick reference**: the whole language on one page, every form
  beside its SQL, each with a complete example that compiles for both
  databases and runs on the University Bookstore. It is
  `docs/reference/quick-reference.md`, a static page on the site
  (`reference.html`), and, for AI agents, `llms.txt` and `llms-full.txt`
  at the site's root. A check in `verify_all.py` keeps every example and
  its SQL current.
- **LINT-005**: a limit (`५ इति मित्या`) with no ordering is a warning in
  the editor, the playground and `--lint`, since which rows the database
  keeps can change from run to run. The compile still succeeds. A query
  inside `विद्यते` is exempt.
- Stems in `-अस्`, `-इस्` and `-उस्` are declined in all three genders
  and numbers (`मनस्`, `हविस्`, `आयुस्`, `चन्द्रमस्`, `दीर्घायुस्`), so
  names such as `आयुः` can be declared.
- The clock words can be given to a pure function as an argument.
- Language-rules cases for nine built-ins that had none: `आदिखण्डः`,
  `अन्त्यखण्डः`, `अनावृत्तम्`, `ऊर्ध्वपूर्णाङ्कः`, `वाममार्जनम्`, `दिनम्`,
  `होरा`, `स्थानम्` and `संयोजनम्` of two attributes.

### Changed

- The constitution is rewritten as a public guide to how SSQL is
  developed: why SSQL exists, the order of priority, and the scope rule
  for new constructs. Its articles have native titles.
- A declaration whose name does not fit its gender says which gender
  fits, in native terms.
- The scalar-function example's results are named `सङ्क्षिप्तनाम`,
  `महावर्णनाम` and `लघुवर्णनाम`.

## 0.5.3 (2026-12-11)

Nothing to change in a source: every source that compiled on 0.5.2
compiles to the same SQL. No message changed.

### Changed

- `स्तम्भ` ("pillar", a calque of the English "column") is gone from the
  project. SSQL has no noun for a column: you name the attribute itself.
  - A column whose SQL name cannot be read is imported as `अनामकम्`
    ("nameless"); it was `दत्तस्तम्भम्`.
  - The playground's breakdown labels a table's declaration
    `पटलनिरूपणम्`, and the column an INSERT or UPDATE writes to
    `लक्ष्यपदम्`.
  - The Sanskrit tutorial counts the words fetched (`एकम् पदम्`), not
    "pillars".
- Sanskrit compounds are written as one word, never with a hyphen: a
  hyphen is an error in SSQL source, and a reader who copies it gets that
  error. The playground's labels are now `समूहाधारः`, `क्रमाधारः`,
  `तुलनाविशेषणम्`, `विधेयविशेषणम्` and the like. Example 02's notes wrote
  the keyword as `समूह-नियमेन`; it is `समूहनियमेन`.
- The Constitution's section ९ is `विस्तारणीयता तथा उपकरणानि`
  (Extensibility and Tools): `पारिस्थितिकी` is a Hindi coinage. It was found
  by a sweep of every Sanskrit word in the project for foreign words.
- A check in CI, `scripts/check_native_text.py`, fails on a retired word
  or a hyphenated Sanskrit word anywhere in the project's text.

## 0.5.2 (2026-12-11)

Nothing to change in a source: every source that compiled on 0.5.1
compiles to the same SQL. Some messages are worded differently. An
application that matches message text should match the new wording.

An application that reads `--lint` or the playground's `lint_warnings`
may have to change: see **Removed**.

### Removed

- **`--lint` no longer repeats compile errors.** LINT-001 (ASCII digits),
  LINT-002 (parentheses) and LINT-004 (no final `।`) are gone: each is a
  compile error, which the compiler reports with its place, and the linter
  showed the same mistake again as a warning. `--lint` reports style only
  (LINT-003, a note on standard spellings). The retired codes are not
  reused.
- **The playground's `SSQL-LINT-DML` warning is gone.** Changing or
  removing every row (`सर्वत्र`, `सर्वम् … निष्कास्यताम्`) is correct SSQL,
  said explicitly, and is not a finding. The compile response says so in
  the new field `changes_every_row`, and the playground asks before it
  runs such a statement, now for a DELETE as well as an UPDATE.

### Changed

- **Messages name a word's form and where it is.** A form is named by number
  and case in English and Sanskrit:

      `प्रवाहेण` at line 7, column 13 is the singular instrumental
      [एकवचनम्, तृतीया विभक्तिः] of `प्रवाह`; … write `प्रवाहैः सह`

  The same goes for:
  - the verb's number ("`आह्रियताम्` is singular [एकवचनम्], but 2 columns
    are selected: the verb is the dual [द्विवचनम्] `आह्रियेताम्`");
  - agreement of a pronoun or adjective with its column ("must agree with
    the column, which is feminine singular [स्त्रीलिङ्गम्, एकवचनम्]");
  - a column in the plural.
- **A word that is no form of its stem gets the nearest form.** It is named
  by number and case, and every form is listed with its case. A bare stem
  is named as one, with its nominative.
- **An unknown column is a name error.** It suggests a column spelled nearly
  the same ("did you mean `शीर्षकम्`?"), or else lists the table's columns.
  It was "Code generation failed: Cannot resolve column reference …".
- **No message says "Code generation failed".** What it reported is named by
  kind, with the word's position where it is known:
  - a **name error**: an unknown function (with a function spelled nearly
    the same), a retired function name, a column of a table the statement
    does not read or not of the table named, a column in an inserted value,
    a column of two joined tables (with the qualified forms to write:
    "as `पुस्तकस्य सङ्ख्या` or `लेखकस्य सङ्ख्या`"), an undeclared table
    (with the declared stem spelled nearly the same);
  - a **grammar error**: a function's bare stem, a built-in function given
    too few values, a named call of a pure function without one of its
    parameters;
  - a **schema error**: emptying a required or key column;
  - a **target database error**: a function the target database has no
    equivalent of.

  The playground still gives these the code `SSQL-CODEGEN`.
- **Every message of the grammar check is labelled by its kind.** Some had
  no label; the rest were all "Grammar error", including SQLite's ALTER
  TABLE limits ("Grammar error: Dialect Warning: …") and PostgreSQL's
  63-byte names. Now:
  - an index or ALTER TABLE on an undeclared table or column is a **name
    error**, with the declared table in the case written ("did you mean
    `पुस्तकानि`?") or the table's columns;
  - adding a required, key or unique column on SQLite, and a name longer
    than PostgreSQL keeps, are **target database errors**. The SQLite
    message no longer advises a DEFAULT value, which SSQL has no way to
    write;
  - a second primary key, two columns of one name, a counter on a column
    that is not an integer key, and a column both required and optional
    are **schema errors**;
  - a statement with no verb is a **syntax error**;
  - the rest are grammar errors. Their wording no longer prints internal
    names (`Feminine`, `Eka`) or SQL (`COUNT(*)`, `IN`, `FROM source
    table`, `UDF`): a pronoun, `विशिष्ट-` or a table's genitive that does
    not agree names the form to write, and the parameter verb of a pure
    function names its number.

  The playground's diagnostic code follows the label: grammar
  `SSQL-CONCORDANCE`, syntax `SSQL-PARSER`, name, schema and target
  database `SSQL-CODEGEN`. A message whose label changed may change code.
  The editor (LSP) no longer shows the token range (" at 12..13") in a
  message; it marks the place.
- **An external value declared after a statement says where it belongs.**
  External values (`बाह्या सञ्ज्ञा`) are declared at the top of the file,
  before every statement, and the message now says so and names the line to
  move. It was "found `बाह्या` where `शुद्धम्` was expected".
- **A syntax error reports one mistake, not its echoes.** A list that runs
  into a mistake after it is no longer also reported as a wrong list ("a
  single item takes no `च`"), and a generic "expected …" is dropped when a
  specific message names the same mistake.
- **More syntax errors name the mistake.** Where the parser reported only
  what it expected at the furthest word it reached, a statement that fails
  to parse is now checked for a known mistake, and the message says what
  is wrong and how it is said. For example:
  - a range with one bound or three ("a range (`… मध्ये`) has two bounds,
    each with its own `च`, and the dual pronoun");
  - a comparison without its adjective, an equality without `सम-`, `अधिक-`
    or `न्यून-` with the instrumental, a compared column in its own
    instrumental;
  - an UPDATE or DELETE that names no rows, a changed column without `इति`;
  - a result named without `आख्या`, an ordering after the select list;
  - a window ordering without its direction, `२ भागेषु` for two parts, a
    window function with no `यत्र` window;
  - `विद्यते` (EXISTS) of something not a subquery, a plural ablative used
    as a column's table, an aggregate's or date part's argument in the
    nominative, the genitive of a result with a pronoun, an index's
    closing pronoun, `प्रति` without the accusative, the old postfix part
    of a text.

  The parser's own "expected …" messages no longer print internal names
  ("Expected Identifier", "expected instrumental (Join Table)", "expected
  partition, order, or frame clause after Yatra"): each says what was
  expected, with an example where one helps.
- **The external-value messages are name errors.** A value declared and not
  used, one whose uses give it no type, and one whose uses give it two types
  were unlabelled; they are labelled `Name error`, and the playground gives
  them `SSQL-CODEGEN` (was `SSQL-COMPILER`).
- **A file with its own tables gets the same messages as one compiled
  against a schema file.** When a file did not parse, the tables it declares
  were not read, so a mistake in a query was reported by the parser alone
  ("expected a number or a quoted text") instead of by what the tables tell
  (the nearest form of a word, a column's table in the genitive). The
  declarations of the statements that do parse are now read first.
- **The playground shows the compiler's own message.** It reworded many
  messages a second time: "Grammar error" became "Grammar Concordance
  Error", a lexer error was rewritten, and lists of tables and columns were
  appended to messages that now carry their own. Its message is now the
  CLI's, with each byte offset given as a line and column.
- **A syntax error is labelled `Syntax error`.** The labels named the
  compiler's stage: "Lexer failed", "Parse errors" (plural, also for one
  error), "Incomplete statement", and "Schema Parse errors" for the schema.
  Now they are `Syntax error`, and `Syntax error in the schema`. The message
  after the label is the same, except for two: a file whose last statement
  has no `।` ("the last statement does not end with `।`: add it after its
  last word …"), and a list that mixes `च` and `वा`, which quotes with backticks. The
  playground keeps the code `SSQL-LEXER` for a source it cannot read.
- **The CLI shows the line of the mistake.** Under a message that places a
  word, the CLI prints that line of the source with the word between `»`
  and `«`:

      Grammar error: `आह्रियेताम्` at line 1, column 41 is dual …
        |
      1 | पुस्तकेभ्यः शीर्षकम् च मूल्यम् च भाषा च »आह्रियेताम्« ।

  The word is marked in the line rather than by carets under it, since
  terminals do not agree on how wide a Devanagari vowel sign is.

## 0.5.1 (2026-12-11)

Nothing to change: every source that compiled on 0.5.0 compiles to the same
SQL.

### Fixed

- **A named query whose name is a consonant stem compiles.** The plural of a
  consonant stem is spelled like the genitive and ablative singular
  (`धनिनः`, from `धनिन्`), and such a name was read as a genitive.
  `धनिनः इति आख्या धनिन् इति पुंलिङ्गम् बहुवचनम् …` failed with "found
  `आख्या` where `शुद्धम्` was expected". A row's genitive (`धनिनः शीर्षकम्`)
  and a set operation's branch (`धनिनः च सुलभाः च इत्यनयोः वर्जनम्`) failed
  as well. Since 0.5.0 every collection is plural, so such names come up more
  often.

## 0.5.0 (2026-12-10)

Three things to change, all about the number of a collection (see Changed):

- **A table is declared plural.** A table declared `एकवचनम्` was accepted
  and then read only in the plural; it is now refused, with the plural to
  declare:

  ```
  before: पुस्तकम् इति पटलम् "books" इति आख्या पुस्तक इति नपुंसकलिङ्गम् एकवचनम् …
  after:  पुस्तकानि इति पटलम् "books" इति आख्या पुस्तक इति नपुंसकलिङ्गम् बहुवचनम् …
  ```

- **A named query is plural, named by its rows,** unless it gives one value.
  A collective singular (`शिक्षकपटलम्`, `…सारः`) is now refused; name the
  rows instead:

  ```
  before: उत्तमपटलम् इति आख्या उत्तमपटल इति नपुंसकलिङ्गम् एकवचनम् … । उत्तमपटलात् …
  after:  उत्तमच्छात्राः इति आख्या उत्तमच्छात्र इति पुंलिङ्गम् बहुवचनम् … । उत्तमच्छात्रेभ्यः …
  ```

- **A table or named query is read in the plural wherever it stands as a
  collection**: read from, joined, written to, removed from, combined. A
  singular there (`पुस्तके सर्वत्र … परिवर्त्यताम्`, `पूर्वसदस्यत्वेन सह`)
  used to compile; it is now refused with the plural (`पुस्तकेषु`,
  `पूर्वसदस्यत्वैः सह`).

Every other source that compiled on 0.4.0 compiles to the same SQL, except
the miscompiles under Fixed, which are now errors.

### Changed

- **Every collection is plural.** A table, a named query (CTE), a view and a
  role for a self-join name a collection of rows. The plural names the class
  itself, which is one (Pāṇini 1.2.58, जात्याख्यायामेकस्मिन्
  बहुवचनमन्यतरस्याम्), so it holds however many rows there are. The singular
  is one row: the genitive before a column, `पुस्तकस्य शीर्षकम्`. Name a
  collection by its rows (`उत्तमच्छात्राः`, "top students"), not by a word for
  a container (`उत्तमपटलम्`), whose plural would mean several tables. This
  replaces the earlier rule that a named query was read in whatever number
  it was declared in.
- **A named query that gives one value is singular.** `मूल्यमाध्यम्`, "the
  average price", is one value, not a collection:

  ```
  मूल्यमाध्यम् इति आख्या मूल्यमाध्य इति नपुंसकलिङ्गम् एकवचनम्
      पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् ।
  पुस्तकेभ्यः मूल्यम् मूल्यमाध्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।
  ```

  The compiler checks that its query gives one value: one column, and at most
  one row, because every item is an aggregate with no grouping or the query
  is limited to one row (`१ इति मित्या`). The check is conservative: a query
  that happens to give one row on today's data is still refused. Such a named
  query is used only as a value; reading from it, joining it or combining it
  is refused.

### Fixed

- **A query used as a value that gives several rows** compiled silently.
  `मूल्यम् X इत्यस्मात् अधिकम्`, where X was a plural named query, a table,
  or an embedded `यत् … इति` query that gives a row per row or per group,
  became `price > (SELECT …)`. SQLite compared with the first row and
  returned a wrong answer without an error; PostgreSQL failed at run time. A
  two-column one failed at run time on both. Each is now refused at compile
  time, saying what to change. Membership and existence (`विद्यते`) take
  rows, as before.
- **A singular form of a table in a join, an insert, an update or a delete**
  compiled silently (`पूर्वसदस्यत्वेन सह` joined the plural view
  `पूर्वसदस्यत्वानि`). It is refused with the plural.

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
