# Changelog

Each release lists what a user may have to change first. The rules for
version numbers are in [RELEASING.md](RELEASING.md).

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
