# Chapter 7: Pure User-Defined Functions & Tooling

## Pure User-Defined Functions (`शुद्धम् कार्यम्`)

SSQL supports native, side-effect-free User-Defined Functions (`शुद्धम् कार्यम्`) inspired by the *Sopānam* Sanskrit programming specification. Pure UDFs are expanded at compile time into standard SQL expressions across both SQLite and PostgreSQL.

### Declaring a Pure UDF

The function is created with `रच्यताम्`, like every other object. Its return type is stated with `प्रतिदीयते` ("is returned"), its parameters with the passive `दीयते` ("is given"), which agrees in number (`वचन`) with the parameter count, and its result with `इति उत्तरम् प्रतिदीयताम्` ("let the answer be returned"):
- **1 parameter (Ekavachana):** `दीयते` ("is given")
- **2 parameters (Dvivachana):** `दीयेते` ("both are given")
- **3+ parameters (Bahuvachana):** `दीयन्ते` ("are given")

The function's name and each parameter are declared as a table's attributes are: `इति आख्या`, then the stem, gender and number (`मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम्`). Each names one value, so each is singular.

At the call site the arguments are supplied with `प्रदाय` ("having supplied").

```ssql
द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च
    मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते
    मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम्
इति कार्यम् ।

न्यूनीकृतम् इति शुद्धम् कार्यम् इति आख्या न्यूनीकृत इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च
    मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
    मूल्यह्रासः इति वास्तविकः इति आख्या मूल्यह्रास इति पुंलिङ्गम् एकवचनम् च
    दीयेते
    मूल्यात् मूल्यह्रासम् विशोध्य अवशिष्टम् इति उत्तरम् प्रतिदीयताम्
इति कार्यम् ।

पुस्तकेभ्यः
    शीर्षकम् च
    मूल्यस्य द्विगुणितम् द्विगुणितमूल्यम् इति आख्या द्विगुणितमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
    मूल्यम् च १० च प्रदाय न्यूनीकृतम् न्यूनीकृतमूल्यम् इति आख्या न्यूनीकृतमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

### Calling Conventions

1. **Single-Argument Genitive (`षष्ठी`):**
   - `मूल्यस्य द्विगुणितम्` ("the doubled value of price")
   - `मूल्यम् प्रदाय द्विगुणितम्` ("having supplied price, doubled")
2. **Multi-Argument Positional (`प्रदाय`):**
   - `मूल्यम् च १० च प्रदाय न्यूनीकृतम्`
3. **Multi-Argument Named (`प्रदाय <param> इत्यस्य मूल्यम् <val> इति`):**
   - Allows arguments in any order with full Kāraka clarity.

## Developer Tooling (`--from-sql`, `--fmt`, `--lint`)

- **Reverse Transpiler (`--from-sql`):** Automatically translates existing `.sql` schemas and queries into strict-mode, Kāraka-concordant `.सं` files:
  ```sql
  -- ssql_compiler --from-sql legacy_queries.sql --schema schema.सं -o queries.सं
  SELECT title, price FROM books WHERE price > 25 ORDER BY price DESC LIMIT 10;
  ```
- **Canonical Formatter (`--fmt`):** Formats `.सं` files in place with canonical DDL, UDF, and DQL indentation (`ssql_compiler --fmt query.सं`).
- **Style Linter (`--lint`):** Notes, without failing, each word written with an anusvāra where the standard spelling has `म्` or a class nasal (`LINT-003`). The compiler reads both spellings the same. It warns when a query keeps a number of rows (`५ इति मित्या`) without ordering them (`LINT-005`), since the database may then keep different rows on each run. It also warns when a declared stem is a word for a part of a database, such as the word for a column or `पङ्क्ति` (row), alone or at the end of a compound (`LINT-006`): a name says what the data holds. These words have senses of their own (a pillar, a line), so the warning can be ignored when that's the sense meant. ASCII numerals, parentheses and a missing daṇḍa `।` are compile errors, which the compiler reports with their place.

## Next Steps

- [Track B, Chapter 1: विभक्तिपरिचयः (Vibhakti Overview)](../samskrutam-through-ssql/01-vibhakti-overview.md)
