# SSQL Quick Reference

The whole of SSQL (संस्कृतम् SQL) on one page: every form, with its SQL
counterpart and a complete example. SSQL is a relational query language
whose every statement is a Samskrutam sentence; it compiles to SQL for
SQLite and PostgreSQL.

Every example below runs on the University Bookstore database
(`examples/university_bookstore/SAMSQL/schema.सं`). The SQL under each example
is what the compiler writes for SQLite. A check (`scripts/check_quick_reference.py`)
compiles every example for both databases, runs it, and confirms that every
form in the tables appears in an example.

To translate a SQL example that uses stand-in names such as `col1` or
`table_name`, first give it real names from the bookstore: see
[Names](#names).

- Playground: <https://performance.github.io/SSQL/>
- Constitution (the design principles): [constitution.md](constitution.md)
- Tutorials: [SSQL for SQL developers](../tutorials/ssql-for-sql-developers/01-introduction.md)

## How a statement reads

A query is a polite instruction in the passive imperative: "from the books,
let the title be fetched". Each clause is marked by its case ending, and the
clauses come in this order, which is close to the order the database runs
them:

| Step | SQL | SSQL | Case |
|---|---|---|---|
| 1 | `FROM books` | `पुस्तकेभ्यः` | ablative: the source |
| 2 | `JOIN … ON …` | `लेखकैः सह … इति मेलनेन` | instrumental + `सह` |
| 3 | `WHERE …` | `… इति नियमेन` | instrumental: "by the rule" |
| 4 | `GROUP BY …` | `… इति समूहेन` | instrumental: "by the group" |
| 5 | `HAVING …` | `… इति समूहनियमेन` | instrumental: "by the group rule" |
| 6 | `ORDER BY …` | `… इति क्रमेण` | instrumental: "by the order" |
| 7 | `LIMIT n` | `५ इति मित्या` | instrumental: "by the measure" |
| 8 | `SELECT …` | `लेखकस्य नाम च पङ्क्तीनाम् गणना च` | nominative: what is fetched |
| 9 | (end) | `आह्रियेताम् ।` | the verb, then the daṇḍa |

```ssql
पुस्तकेभ्यः
    लेखकैः सह पुस्तकस्य लेखकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन
    पुस्तकस्य मूल्यम् १० इत्यस्मात् अधिकम् अस्ति इति नियमेन
    लेखकस्य नाम इति समूहेन
    पङ्क्तीनाम् गणना १ इत्यस्याः अधिका अस्ति इति समूहनियमेन
    लेखकस्य नाम आरोहः इति क्रमेण
    ५ इति मित्या
    लेखकस्य नाम च पङ्क्तीनाम् गणना च
आह्रियेताम् ।
```

```sql
SELECT
    t2.name,
    COUNT(*)
FROM
    books t1
JOIN authors t2 ON t1.author_id = t2.id
WHERE
    t1.price > 10
GROUP BY t2.name
HAVING COUNT(*) > 1
ORDER BY t2.name ASC NULLS LAST
LIMIT 5;
```

## Writing SSQL

| SQL | SSQL | Note |
|---|---|---|
| `;` | `।` | every statement ends with the daṇḍa |
| `-- note` | `// note` | a comment runs to the end of the line |
| `20`, `0.9` | `२०`, `०.९` | Devanāgarī numerals |
| `-5` | `-५` | the sign of a negative constant |
| `'text'` | `"text"` | a text value, in any script |
| `a, b, c` | `शीर्षकम् च मूल्यम् च भाषा च` | every item of a list takes `च`, the last one too |
| `SELECT a` / `a, b` / `a, b, c` | `आह्रियताम्` / `आह्रियेताम्` / `आह्रियन्ताम्` | the verb agrees with the number of items: one, two, three or more |
| `(a OR b) AND c` | `यत् … वा … वा इति च … च` | `यत् … इति` groups words where grouping changes the meaning |

A name is written in Devanāgarī. Parentheses, commas, semicolons, Latin
digits, underscores and hyphens are refused, and the compiler shows the
SSQL way to write each one.

```ssql
// The three verbs: one, two and three things fetched.
पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।
पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् ।
पुस्तकेभ्यः शीर्षकम् च मूल्यम् च भाषा च आह्रियन्ताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1;

SELECT
    t2.title,
    t2.price
FROM
    books t2;

SELECT
    t3.title,
    t3.price,
    t3.language
FROM
    books t3;
```

```ssql
पुस्तकेभ्यः
    मूल्यम् ०.९ इत्यस्मात् अधिकम् अस्ति च मूल्यम् -५ इत्यस्मात् अधिकम् अस्ति च भाषा "Sanskrit" इत्यनया समा अस्ति च इति नियमेन
    शीर्षकम् च मूल्यम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t1.price
FROM
    books t1
WHERE
    ((t1.price > 0.9 AND t1.price > -5) AND t1.language = 'Sanskrit');
```

```ssql
पुस्तकेभ्यः
    यत् भाषा "Sanskrit" इत्यनया समा अस्ति वा भाषा "Hindi" इत्यनया समा अस्ति वा इति च
    मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति च
    इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    ((t1.language = 'Sanskrit' OR t1.language = 'Hindi') AND t1.price < 20);
```

## Names

Every table and attribute is named by a Samskrutam noun for what it holds,
declared once in `schema.सं` with its stem, gender and number. The rest of
the sentence follows from that declaration:
- the case endings;
- the gender of `समः` / `समा` / `समम्`;
- the number of the verb.

A table read from is plural, in the ablative: `पुस्तकेभ्यः`, "from the books".

Every example on this page uses the University Bookstore's names
(m. masculine, f. feminine, n. neuter):

| Table | Attributes |
|---|---|
| `पुस्तकानि` books (n.) | `शीर्षकम्` title (n.), `मूल्यम्` price (n.), `भाषा` language (f.), `विधा` genre (f.), `प्रकाशनवर्षम्` publication_year (n.), `अङ्कः` isbn (m.), `लेखकसङ्ख्या` author_id (f.), `प्रकाशकसङ्ख्या` publisher_id (f.), `सङ्ख्या` id (f.) |
| `लेखकाः` authors (m.) | `नाम` name (n.), `सङ्ख्या` id (f.) |
| `प्रकाशकाः` publishers (m.) | `नाम` name (n.), `सङ्ख्या` id (f.) |
| `ग्राहकाः` customers (m.) | `नाम` name (n.), `विद्युत्पत्रम्` email (n.), `सदस्यतास्तरः` membership_level (m.), `सङ्ख्या` id (f.) |
| `विक्रयणानि` sales (n.) | `विक्रयणदिनाङ्कः` sale_date (m.), `सकलमूल्यम्` total_amount (n.), `ग्राहकसङ्ख्या` customer_id (f.), `आपणसङ्ख्या` store_id (f.), `विक्रयाधिकारिसङ्ख्या` sales_rep_id (f.), `सङ्ख्या` id (f.) |
| `विक्रयणवस्तूनि` sale_items (n.) | `विक्रयणसङ्ख्या` sale_id (f.), `पुस्तकसङ्ख्या` book_id (f.), `परिमाणम्` quantity (n.), `विक्रयणसमयमूल्यम्` price_at_sale (n.), `सङ्ख्या` id (f.) |
| `आपणाः` stores (m.) | `नाम` name (n.), `नगरम्` city (n.), `सङ्ख्या` id (f.) |
| `वस्तुसूच्यः` inventory (f.) | `आपणसङ्ख्या` store_id (f.), `पुस्तकसङ्ख्या` book_id (f.), `भण्डारः` quantity (m.), `सङ्ख्या` id (f.) |
| `समीक्षाः` reviews (f.) | `पुस्तकसङ्ख्या` book_id (f.), `ग्राहकसङ्ख्या` customer_id (f.), `मूल्याङ्कनम्` rating (n.), `टिप्पणी` comment (f.), `समीक्षादिनाङ्कः` review_date (m.), `सङ्ख्या` id (f.) |
| `विक्रयाधिकारिणः` sales_reps (m.) | `नाम` name (n.), `विद्युत्पत्रम्` email (n.), `आपणसङ्ख्या` store_id (f.), `प्रबन्धकसङ्ख्या` manager_id (f.), `सङ्ख्या` id (f.) |

### Translating SQL that uses stand-in names

SQL tutorials and cheat sheets often use stand-in names such as
`table_name`, `col1`, `col2` and `x`. SSQL has no stand-in names, because a
name is a declared word with a gender and a number. To translate such an
example:

1. **Give it a meaning.** Choose a bookstore table and attributes that fit:
   - text for `col1 = 'value'`;
   - a number for `SUM(col)`;
   - a date for a date function;
   - two tables that share an id for a join.
2. **Write the sentence** with those names, using the forms on this page.
3. **Compile it** in the playground or with `ssql`.

A new name is a Samskrutam word in Devanāgarī (the
[constitution](constitution.md)'s native script and native words):
- one word, its compound joined by sandhi;
- no hyphen, underscore or space;
- no borrowed word, transliteration or calque.

A name holds no numerals. `स्तम्भः१` for `col1` is wrong, and so is any
word with a digit in it. Write a number in a name as a word:
`द्वितीयमूल्यम्`, the second price.

The words for the parts of a database aren't names either: `पटलम्` (table),
`स्तम्भः` (column), `पङ्क्तिः` (row). Name what the data is: `शीर्षकम्`, the
title; `मूल्यम्`, the price.

So `SELECT col1, col2 FROM table_name WHERE col1 = 'value' ORDER BY col2
DESC LIMIT 10` becomes a question about books: the titles and prices of the
ten dearest books in Sanskrit.

```ssql
पुस्तकेभ्यः
    भाषा "Sanskrit" इत्यनया समा अस्ति इति नियमेन
    मूल्यम् अवरोहः इति क्रमेण
    १० इति मित्या
    शीर्षकम् च मूल्यम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t1.price
FROM
    books t1
WHERE
    t1.language = 'Sanskrit'
ORDER BY t1.price DESC NULLS LAST
LIMIT 10;
```

## Basics

| SQL | SSQL | Note |
|---|---|---|
| `SELECT title FROM books` | `पुस्तकेभ्यः शीर्षकम् आह्रियताम्` | the table in the ablative plural |
| `SELECT *` | `सर्वम् आह्रियताम्` | "let everything be fetched" |
| `SELECT DISTINCT language` | `पुनरुक्तिम् विना भाषा` | "without repetition", before the select list |
| `price AS full_price` | `मूल्यम् पूर्णमूल्यम् इति आख्या पूर्णमूल्य इति नपुंसकलिङ्गम् एकवचनम्` | a new name declares its stem, gender and number |
| `price AS "full_price"` | `मूल्यम् "full_price" इति आख्या` | a quoted name is the database's own, and declares nothing |
| `ORDER BY price` | `मूल्यम् आरोहः इति क्रमेण` | ascending |
| `ORDER BY price DESC` | `मूल्यम् अवरोहः इति क्रमेण` | descending |
| `ORDER BY a, b DESC` | `भाषा आरोहः च मूल्यम् अवरोहः च इति क्रमेण` | several keys |
| `LIMIT 5` | `५ इति मित्या` | after the ordering |
| `LIMIT 5 OFFSET 10` | `५ इति मित्या १० इति अपसारेण` | "setting ten aside" |
| `books.title` | `पुस्तकस्य शीर्षकम्` | the table in the genitive singular |

```ssql
पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः सर्वम् आह्रियताम् ।
```

```sql
SELECT
    *
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः पुनरुक्तिम् विना भाषा आह्रियताम् ।
```

```sql
SELECT DISTINCT
    t1.language
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    भाषा आरोहः च मूल्यम् अवरोहः च इति क्रमेण
    ५ इति मित्या १० इति अपसारेण
    पुस्तकस्य शीर्षकम् च
    मूल्यम् पूर्णमूल्यम् इति आख्या पूर्णमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t1.price AS पूर्णमूल्यम्
FROM
    books t1
ORDER BY t1.language ASC NULLS LAST, t1.price DESC NULLS LAST
LIMIT 5 OFFSET 10;
```

```ssql
पुस्तकेभ्यः मूल्यम् आरोहः इति क्रमेण ५ इति मित्या शीर्षकम् च मूल्यम् "full_price" इति आख्या च आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t1.price AS full_price
FROM
    books t1
ORDER BY t1.price ASC NULLS LAST
LIMIT 5;
```

```ssql
पुस्तकेभ्यः मूल्यम् अवरोहः इति क्रमेण ५ इति मित्या शीर्षकम् आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
ORDER BY t1.price DESC NULLS LAST
LIMIT 5;
```

## Filtering

The comparison word and its pronoun agree with the attribute compared:
`मूल्यम्` is neuter (`इत्यस्मात् अधिकम्`), `भाषा` feminine (`इत्यस्याः अधिका`),
`भण्डारः` masculine (`इत्यस्मात् अधिकः`).

| SQL | SSQL | Note |
|---|---|---|
| `price = 20` | `मूल्यम् २० इत्यनेन समम् अस्ति` | "is equal to this" |
| `price <> 30` | `मूल्यम् ३० इत्यनेन समम् नास्ति` | `नास्ति` negates |
| `price > 50` | `मूल्यम् ५० इत्यस्मात् अधिकम् अस्ति` | the ablative of comparison |
| `price < 20` | `मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति` | |
| `price >= 20` | `मूल्यम् २० इत्यस्मात् न्यूनम् नास्ति` | "is not less than" |
| `price <= 50` | `मूल्यम् ५० इत्यस्मात् अधिकम् नास्ति` | "is not more than" |
| `language = 'Hindi'` | `भाषा "Hindi" इत्यनया समा अस्ति` | feminine: `इत्यनया समा` |
| `quantity > 3` | `भण्डारः ३ इत्यस्मात् अधिकः अस्ति` | masculine: `अधिकः` |
| `price BETWEEN 10 AND 30` | `मूल्यम् १० च ३० च इत्यनयोः मध्ये अस्ति` | both bounds included; `नास्ति` for NOT BETWEEN |
| `language IN ('a', 'b', 'c')` | `भाषा "Sanskrit" च "Hindi" च "Tamil" च इत्यासु अस्ति` | `इत्येषु` (masculine, neuter), `इत्यासु` (feminine), `इत्यनयोः` (two values) |
| `title LIKE 'A%'` | `शीर्षकम् "A%" इत्यनेन सदृशम् अस्ति` | `सदृशः` / `सदृशी` / `सदृशम्` |
| `genre IS NULL` | `विधा रिक्ता अस्ति` | "is empty" |
| `genre IS NOT NULL` | `विधा रिक्ता नास्ति` | |
| `a AND b` | `… अस्ति च … अस्ति च इति नियमेन` | every condition takes `च` |
| `a OR b` | `… अस्ति वा … अस्ति वा इति नियमेन` | every condition takes `वा` |

```ssql
पुस्तकेभ्यः मूल्यम् २० इत्यनेन समम् अस्ति इति नियमेन शीर्षकम् आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.price = 20;
```

The cheap books and the dear ones:

```ssql
पुस्तकेभ्यः
    मूल्यम् २० इत्यस्मात् न्यूनम् अस्ति वा मूल्यम् ५० इत्यस्मात् अधिकम् अस्ति वा इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    (t1.price < 20 OR t1.price > 50);
```

```ssql
पुस्तकेभ्यः
    मूल्यम् २० इत्यस्मात् न्यूनम् नास्ति च
    मूल्यम् ५० इत्यस्मात् अधिकम् नास्ति च
    मूल्यम् ३० इत्यनेन समम् नास्ति च
    शीर्षकम् "A%" इत्यनेन सदृशम् अस्ति च
    इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    (((t1.price >= 20 AND t1.price <= 50) AND t1.price <> 30) AND t1.title LIKE 'A%');
```

```ssql
पुस्तकेभ्यः
    मूल्यम् १० च ३० च इत्यनयोः मध्ये अस्ति च
    भाषा "Sanskrit" च "Hindi" च "Tamil" च इत्यासु अस्ति च
    विधा रिक्ता नास्ति च
    इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    ((t1.price BETWEEN 10 AND 30 AND t1.language IN ('Sanskrit', 'Hindi', 'Tamil')) AND t1.genre IS NOT NULL);
```

```ssql
पुस्तकेभ्यः
    भाषा "Hindi" इत्यनया समा अस्ति च
    विधा रिक्ता अस्ति च
    इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    (t1.language = 'Hindi' AND t1.genre IS NULL);
```

```ssql
वस्तुसूचीभ्यः भण्डारः ३ इत्यस्मात् अधिकः अस्ति इति नियमेन पुस्तकसङ्ख्या आह्रियताम् ।
```

```sql
SELECT
    t1.book_id
FROM
    inventory t1
WHERE
    t1.quantity > 3;
```

## Aggregation

An aggregate takes what it works on in the genitive: `मूल्यस्य योगः`,
"the sum of the price".

| SQL | SSQL | Note |
|---|---|---|
| `COUNT(*)` | `पङ्क्तीनाम् गणना` | "the count of the rows" |
| `COUNT(genre)` | `विधायाः गणना` | the rows where it is not empty |
| `COUNT(DISTINCT language)` | `विशिष्टायाः भाषायाः गणना` | "of the distinct language" |
| `SUM(price)` | `मूल्यस्य योगः` | |
| `AVG(price)` | `मूल्यस्य माध्यम्` | |
| `MAX(price)` | `मूल्यस्य महत्तमम्` | |
| `MIN(price)` | `मूल्यस्य लघुतमम्` | |
| `GROUP BY language` | `भाषा इति समूहेन` | |
| `HAVING COUNT(*) > 1` | `पङ्क्तीनाम् गणना १ इत्यस्याः अधिका अस्ति इति समूहनियमेन` | `गणना` is feminine, `योगः` masculine, the rest neuter |

```ssql
पुस्तकेभ्यः
    पङ्क्तीनाम् गणना च
    विधायाः गणना च
    विशिष्टायाः भाषायाः गणना च
    मूल्यस्य योगः च
    मूल्यस्य माध्यम् च
    मूल्यस्य महत्तमम् च
    मूल्यस्य लघुतमम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    COUNT(*),
    COUNT(t1.genre),
    COUNT(DISTINCT t1.language),
    SUM(t1.price),
    AVG(t1.price),
    MAX(t1.price),
    MIN(t1.price)
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    भाषा इति समूहेन
    पङ्क्तीनाम् गणना १ इत्यस्याः अधिका अस्ति इति समूहनियमेन
    भाषा च
    पङ्क्तीनाम् गणना पुस्तकगणना इति आख्या पुस्तकगणना इति स्त्रीलिङ्गम् एकवचनम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.language,
    COUNT(*) AS पुस्तकगणना
FROM
    books t1
GROUP BY t1.language
HAVING COUNT(*) > 1;
```

## Arithmetic and numbers

A result takes the case of the slot it fills, and the cases alone show how a
compound expression nests: `मूल्यम् च २ च इत्यनयोः योगात् १ विशोध्य अवशिष्टम्` is
`(price + 2) - 1`.

| SQL | SSQL | Note |
|---|---|---|
| `price + 2` | `मूल्यम् च २ च इत्यनयोः योगः` | three or more operands: `इत्येषाम्` |
| `price * 2` | `मूल्यम् च २ च इत्यनयोः गुणनम्` | |
| `price - 5` | `मूल्यात् ५ विशोध्य अवशिष्टम्` | "having subtracted 5 from the price, the remainder" |
| `price / 2` | `मूल्यम् २ विभज्य लब्धम्` | "having divided the price by 2, the quotient": the exact quotient, 7 / 2 is 3.5 |
| `(price + 2) - 1` | `मूल्यम् च २ च इत्यनयोः योगात् १ विशोध्य अवशिष्टम्` | the sum, in the ablative |
| `-price` | `ऋणात्मकम् मूल्यम्` | agrees with the attribute |
| `price % 3` | `मूल्यस्य ३ इत्यनेन शेषः` | a further operand in the instrumental |
| `price DIV 2` | `मूल्यस्य २ इत्यनेन पूर्णलब्धिः` | the whole quotient |
| `POWER(price, 2)` | `मूल्यस्य २ इत्यनेन घातः` | |
| `ROUND(price, 1)` | `मूल्यस्य १ इत्यनेन सन्निकटनम्` | |
| `ABS(x)` | `मूल्यस्य निरपेक्षमानम्` | |
| `CEIL(x)` / `FLOOR(x)` | `मूल्यस्य ऊर्ध्वपूर्णाङ्कः` / `मूल्यस्य अधःपूर्णाङ्कः` | |
| `SQRT(x)` | `मूल्यस्य वर्गमूलम्` | |
| `EXP(x)` / `LN(x)` / `LOG(x)` | `मूल्यस्य घाताङ्कः` / `मूल्यस्य प्राकृतिकलघुगणकः` / `मूल्यस्य लघुगणकः` | |
| `SIGN(x)` | `मूल्यस्य धनर्णचिह्नम्` | |
| `SIN(x)`, `COS(x)`, `TAN(x)` | `मूल्यस्य ज्या` / `मूल्यस्य कोज्या` / `मूल्यस्य स्पर्शज्या` | also `चापज्या` (asin), `कोणांशः` (degrees), `चापमानम्` (radians) |
| `RANDOM()` | `यादृच्छिकः` | a number from 0 to 1 |
| `CAST(price AS INTEGER)` | `मूल्यस्य पूर्णाङ्करूपेण परिणामः` | also `वाक्यरूपेण` (text), `वास्तविकरूपेण` (real), `दिनाङ्करूपेण` (date) |

```ssql
पुस्तकेभ्यः
    मूल्यम् च २ च इत्यनयोः योगः च
    मूल्यम् च २ च इत्यनयोः गुणनम् च
    मूल्यात् ५ विशोध्य अवशिष्टम् च
    मूल्यम् २ विभज्य लब्धम् च
    मूल्यम् च २ च इत्यनयोः योगात् १ विशोध्य अवशिष्टम् च
    ऋणात्मकम् मूल्यम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    t1.price + 2,
    t1.price * 2,
    t1.price - 5,
    CAST(t1.price AS REAL) / 2,
    t1.price + 2 - 1,
    (-(t1.price))
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    मूल्यस्य ३ इत्यनेन शेषः च
    मूल्यस्य २ इत्यनेन पूर्णलब्धिः च
    मूल्यस्य २ इत्यनेन घातः च
    मूल्यस्य १ इत्यनेन सन्निकटनम् च
    मूल्यस्य निरपेक्षमानम् च
    मूल्यस्य ऊर्ध्वपूर्णाङ्कः च
    मूल्यस्य अधःपूर्णाङ्कः च
    मूल्यस्य वर्गमूलम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    mod(t1.price, 3),
    CAST((t1.price) / (2) AS INTEGER),
    power(t1.price, 2),
    round(t1.price, 1),
    abs(t1.price),
    ceil(t1.price),
    floor(t1.price),
    sqrt(t1.price)
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    मूल्यस्य घाताङ्कः च
    मूल्यस्य प्राकृतिकलघुगणकः च
    मूल्यस्य लघुगणकः च
    मूल्यस्य धनर्णचिह्नम् च
    मूल्यस्य ज्या च
    मूल्यस्य कोज्या च
    मूल्यस्य स्पर्शज्या च
    यादृच्छिकः च
    मूल्यस्य पूर्णाङ्करूपेण परिणामः च
आह्रियन्ताम् ।
```

```sql
SELECT
    exp(t1.price),
    ln(t1.price),
    log(t1.price),
    sign(t1.price),
    sin(t1.price),
    cos(t1.price),
    tan(t1.price),
    (abs(random()) / 9223372036854775807.0),
    CAST(t1.price AS INTEGER)
FROM
    books t1;
```

## Text

`खण्डः` and `स्थानम्` take the text in the locative ("in the title").

| SQL | SSQL | Note |
|---|---|---|
| `UPPER(title)` / `LOWER(title)` | `शीर्षकस्य महावर्णरूपम्` / `शीर्षकस्य लघुवर्णरूपम्` | "the capital-letter form" |
| `LENGTH(title)` | `शीर्षकस्य दैर्घ्यम्` | |
| `TRIM(title)` | `शीर्षकस्य मार्जनम्` | also `वाममार्जनम्` (LTRIM), `दक्षिणमार्जनम्` (RTRIM) |
| `SUBSTR(title, 1, 3)` | `शीर्षके १ स्थानात् आरभ्य ३ वर्णानाम् खण्डः` | "in the title, beginning at place 1, a piece of 3 letters" |
| `LEFT(title, 3)` / `RIGHT(title, 3)` | `शीर्षकस्य ३ इत्यनेन आदिखण्डः` / `शीर्षकस्य ३ इत्यनेन अन्त्यखण्डः` | |
| `INSTR(title, 'a')` | `शीर्षके "a" इत्यस्य स्थानम्` | "the place of 'a' in the title"; 0 when absent |
| `title \|\| language` | `शीर्षकस्य भाषया संयोजनम्` | "the joining of the title with the language" |
| `title \|\| ' - ' \|\| language` | `शीर्षकस्य " - " इत्यनेन भाषया संयोजनम्` | more parts, each in the instrumental |
| `REPLACE(title, 'a', 'o')` | `शीर्षकस्य "a" इत्यस्य "o" इत्यनेन प्रतिस्थापनम्` | what is replaced, in the genitive |
| `INITCAP(title)` | `शीर्षकस्य आद्यमहावर्णरूपम्` | PostgreSQL only |
| `REVERSE(title)` | `शीर्षकस्य विपरीतम्` | PostgreSQL only |

```ssql
पुस्तकेभ्यः
    शीर्षकस्य महावर्णरूपम् च
    शीर्षकस्य लघुवर्णरूपम् च
    शीर्षकस्य दैर्घ्यम् च
    शीर्षकस्य मार्जनम् च
    शीर्षके १ स्थानात् आरभ्य ३ वर्णानाम् खण्डः च
    शीर्षकस्य ३ इत्यनेन आदिखण्डः च
    शीर्षकस्य ३ इत्यनेन अन्त्यखण्डः च
आह्रियन्ताम् ।
```

```sql
SELECT
    upper(t1.title),
    lower(t1.title),
    length(t1.title),
    trim(t1.title),
    substr(t1.title, 1, 3),
    substr(t1.title, 1, 3),
    substr(t1.title, -(3))
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    शीर्षके "a" इत्यस्य स्थानम् च
    शीर्षकस्य भाषया संयोजनम् च
    शीर्षकस्य " - " इत्यनेन भाषया संयोजनम् च
    शीर्षकस्य "a" इत्यस्य "o" इत्यनेन प्रतिस्थापनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    instr(t1.title, 'a'),
    concat(t1.title, t1.language),
    concat(t1.title, ' - ', t1.language),
    replace(t1.title, 'a', 'o')
FROM
    books t1;
```

```ssql
// PostgreSQL only
पुस्तकेभ्यः शीर्षकस्य आद्यमहावर्णरूपम् च शीर्षकस्य विपरीतम् च आह्रियेताम् ।
```

```sql
SELECT
    initcap(t1.title),
    reverse(CAST(t1.title AS TEXT))
FROM
    books t1;
```

## Dates and times

| SQL | SSQL | Note |
|---|---|---|
| `CURRENT_DATE` | `अद्यतनदिनाङ्कः` | in UTC |
| `CURRENT_TIMESTAMP` | `अद्यतनक्षणः` | in UTC, to the second |
| `CURRENT_TIME` | `अद्यतनसमयः` | |
| `EXTRACT(YEAR FROM d)` | `विक्रयणदिनाङ्कस्य वर्षम्` | an integer |
| `EXTRACT(MONTH FROM d)` | `विक्रयणदिनाङ्कस्य मासः` | |
| `EXTRACT(DAY FROM d)` | `विक्रयणदिनाङ्कस्य दिनम्` | |
| `EXTRACT(HOUR FROM d)` | `विक्रयणदिनाङ्कस्य होरा` | |
| `DATE(d)` / `TIME(d)` / `DATETIME(d)` | `विक्रयणदिनाङ्कस्य दिनाङ्कः` / `विक्रयणदिनाङ्कस्य समयः` / `विक्रयणदिनाङ्कस्य दिनाङ्कसमयः` | |
| days from `d` to today | `विक्रयणदिनाङ्कस्य अन्तरम्` | whole days |
| seconds since 1970 | `विक्रयणदिनाङ्कस्य युगसमयः` | |
| `strftime('%Y-%m', d)` | `विक्रयणदिनाङ्कस्य "%Y-%m" इत्यनेन प्ररूपितकालः` | SQLite only |
| `d > '2024-01-01'` | `विक्रयणदिनाङ्कः "2024-01-01" इत्यस्मात् अधिकः अस्ति` | a date is compared as text in ISO form |

```ssql
विक्रयणेभ्यः
    विक्रयणदिनाङ्कः "2024-01-01" इत्यस्मात् अधिकः अस्ति इति नियमेन
    विक्रयणदिनाङ्कस्य वर्षम् च
    विक्रयणदिनाङ्कस्य मासः च
    विक्रयणदिनाङ्कस्य दिनम् च
    विक्रयणदिनाङ्कस्य होरा च
    विक्रयणदिनाङ्कस्य दिनाङ्कः च
    विक्रयणदिनाङ्कस्य समयः च
    विक्रयणदिनाङ्कस्य दिनाङ्कसमयः च
    विक्रयणदिनाङ्कस्य अन्तरम् च
    विक्रयणदिनाङ्कस्य युगसमयः च
आह्रियन्ताम् ।
```

```sql
SELECT
    CAST(strftime('%Y', t1.sale_date) AS INTEGER),
    CAST(strftime('%m', t1.sale_date) AS INTEGER),
    CAST(strftime('%d', t1.sale_date) AS INTEGER),
    CAST(strftime('%H', t1.sale_date) AS INTEGER),
    date(t1.sale_date),
    time(t1.sale_date),
    datetime(t1.sale_date),
    CAST(julianday(date('now')) - julianday(date(t1.sale_date)) AS INTEGER),
    unixepoch(t1.sale_date)
FROM
    sales t1
WHERE
    t1.sale_date > '2024-01-01';
```

```ssql
विक्रयणेभ्यः अद्यतनदिनाङ्कः च अद्यतनक्षणः च अद्यतनसमयः च आह्रियन्ताम् ।
```

```sql
SELECT
    date('now'),
    datetime('now'),
    time('now')
FROM
    sales t1;
```

```ssql
// SQLite only
विक्रयणेभ्यः विक्रयणदिनाङ्कस्य "%Y-%m" इत्यनेन प्ररूपितकालः आह्रियताम् ।
```

```sql
SELECT
    strftime('%Y-%m', t1.sale_date)
FROM
    sales t1;
```

## Empty values (NULL)

| SQL | SSQL | Note |
|---|---|---|
| `x IS NULL` | `विधा रिक्ता अस्ति` | `रिक्तः` / `रिक्ता` / `रिक्तम्` agree with the attribute |
| `x IS NOT NULL` | `टिप्पणी रिक्ता नास्ति` | |
| `COALESCE(genre, 'none')` | `विधायाः "none" इत्यनया विकल्पः` | "the alternative": the pronoun agrees with the first value |
| `NULLIF(price, 0)` | `मूल्यस्य ० इत्यनेन अनावृत्तम्` | empty where the two are equal |
| `SET genre = NULL` | `विधा रिक्ता इति परिवर्त्यताम्` | |

```ssql
पुस्तकेभ्यः
    विधा रिक्ता अस्ति इति नियमेन
    विधायाः "none" इत्यनया विकल्पः च
    मूल्यस्य ० इत्यनेन अनावृत्तम् च
आह्रियेताम् ।
```

```sql
SELECT
    coalesce(t1.genre, 'none'),
    nullif(t1.price, 0)
FROM
    books t1
WHERE
    t1.genre IS NULL;
```

```ssql
समीक्षाभ्यः टिप्पणी रिक्ता नास्ति इति नियमेन मूल्याङ्कनम् आह्रियताम् ।
```

```sql
SELECT
    t1.rating
FROM
    reviews t1
WHERE
    t1.comment IS NOT NULL;
```

```ssql
पुस्तकेषु विधा रिक्ता अस्ति इति नियमेन विधा रिक्ता इति परिवर्त्यताम् ।
```

```sql
UPDATE books SET genre = NULL WHERE genre IS NULL;
```

## Choosing a value (CASE)

`वरणम्` ("the choice"): `यस्मिन्` "in which [case]" gives a condition,
`तस्मिन्` "in that" its value, and `अन्यस्मिन्` "in another" the default.

| SQL | SSQL | Note |
|---|---|---|
| `CASE` … `END` | `वरणम् …` | |
| `WHEN price > 30` | `यस्मिन् मूल्यम् ३० इत्यस्मात् अधिकम् अस्ति` | |
| `THEN 'high'` | `तस्मिन् "high"` | |
| `ELSE 'low'` | `अन्यस्मिन् "low"` | |

```ssql
पुस्तकेभ्यः
    शीर्षकम् च
    वरणम्
        यस्मिन् मूल्यम् ३० इत्यस्मात् अधिकम् अस्ति तस्मिन् "high"
        यस्मिन् मूल्यम् १० इत्यस्मात् अधिकम् अस्ति तस्मिन् "mid"
        अन्यस्मिन् "low"
        मूल्यवर्गः इति आख्या मूल्यवर्ग इति पुंलिङ्गम् एकवचनम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    CASE WHEN t1.price > 30 THEN 'high' WHEN t1.price > 10 THEN 'mid' ELSE 'low' END AS मूल्यवर्गः
FROM
    books t1;
```

## Joins

A joined table is in the instrumental with `सह` ("together with"); its
attributes are named with the table in the genitive singular.

| SQL | SSQL | Note |
|---|---|---|
| `JOIN authors ON …` | `लेखकैः सह … इति मेलनेन` | |
| `LEFT JOIN` | `… इति वाममेलनेन` | "by the left joining" |
| `RIGHT JOIN` | `… इति दक्षिणमेलनेन` | |
| `FULL OUTER JOIN` | `… इति पूर्णमेलनेन` | |
| `CROSS JOIN stores` | `आपणैः सह सर्वमेलनेन` | no condition |
| self-join | a named query for the second role | see *Named queries* |

A join rule pairs an attribute with the key of the table it names:
`पुस्तकस्य लेखकसङ्ख्या` with `लेखकस्य सङ्ख्या`. A join that pairs the source's
key with an attribute of the joined table gives each source row once for every
joined row; a sum, average or count of the source's own attributes is taken
from the source alone, or from a named query that gives one row for each
source row.

```ssql
पुस्तकेभ्यः
    लेखकैः सह पुस्तकस्य लेखकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन
    पुस्तकस्य शीर्षकम् च लेखकस्य नाम च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t2.name
FROM
    books t1
JOIN authors t2 ON t1.author_id = t2.id;
```

```ssql
पुस्तकेभ्यः
    समीक्षाभिः सह समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति वाममेलनेन
    पुस्तकस्य शीर्षकम् च समीक्षायाः मूल्याङ्कनम् च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t2.rating
FROM
    books t1
LEFT JOIN reviews t2 ON t2.book_id = t1.id;
```

```ssql
पुस्तकेभ्यः
    लेखकैः सह पुस्तकस्य लेखकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा अस्ति इति दक्षिणमेलनेन
    पुस्तकस्य शीर्षकम् च लेखकस्य नाम च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t2.name
FROM
    books t1
RIGHT JOIN authors t2 ON t1.author_id = t2.id;
```

```ssql
पुस्तकेभ्यः
    लेखकैः सह पुस्तकस्य लेखकसङ्ख्या लेखकस्य सङ्ख्या इत्यनया समा अस्ति इति पूर्णमेलनेन
    पुस्तकस्य शीर्षकम् च लेखकस्य नाम च
आह्रियेताम् ।
```

```sql
SELECT
    t1.title,
    t2.name
FROM
    books t1
FULL OUTER JOIN authors t2 ON t1.author_id = t2.id;
```

```ssql
विक्रयाधिकारिभ्यः आपणैः सह सर्वमेलनेन विक्रयाधिकारिणः नाम च आपणस्य नगरम् च आह्रियेताम् ।
```

```sql
SELECT
    t1.name,
    t2.city
FROM
    sales_reps t1
CROSS JOIN stores t2;
```

## Subqueries

A query inside another is quoted with `यत् … इति`, and takes the case its
place needs.

Inside it, an attribute of the enclosing query's row is named with that
table's genitive singular, as in a join: `पुस्तकस्य लेखकसङ्ख्या`. An
attribute named alone belongs to the inner query's own tables. An existence
test (`विद्यते`) names the row it is asked for in this way.

| SQL | SSQL | Note |
|---|---|---|
| `price > (SELECT AVG(price) …)` | `मूल्यम् यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति` | a single value |
| `id IN (SELECT book_id …)` | `सङ्ख्या यत् … इति इत्यासु अस्ति` | `इत्येषु` for a masculine or neuter attribute |
| `EXISTS (SELECT …)` | `यत् … इति विद्यते` | "exists" |
| `NOT IN (SELECT …)` | `सङ्ख्या यत् … इति इत्यासु नास्ति` | as in SQL: when the inner query gives an empty value, no row is kept |
| `NOT EXISTS (SELECT …)` | `यत् … इति न विद्यते` | "has no matching row", for an inner query that may give an empty value |
| `FROM (SELECT …)` | `यत् … इति आश्रित्य` | "having taken" the result as the source |

```ssql
पुस्तकेभ्यः
    मूल्यम् यत् पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् इति इत्यस्मात् अधिकम् अस्ति इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.price > (SELECT
    AVG(t2.price)
FROM
    books t2);
```

```ssql
पुस्तकेभ्यः
    सङ्ख्या यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या आह्रियताम् इति इत्यासु अस्ति इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.id IN (SELECT
    t2.book_id
FROM
    sale_items t2);
```

```ssql
पुस्तकेभ्यः
    सङ्ख्या यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या आह्रियताम् इति इत्यासु नास्ति इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.id NOT IN (SELECT
    t2.book_id
FROM
    sale_items t2);
```

```ssql
पुस्तकेभ्यः
    यत् समीक्षाभ्यः समीक्षायाः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति नियमेन सर्वम् आह्रियताम् इति विद्यते इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    EXISTS (SELECT
    *
FROM
    reviews t2
WHERE
    t2.book_id = t1.id);
```

```ssql
पुस्तकेभ्यः
    यत् विक्रयणवस्तुभ्यः विक्रयणवस्तुनः पुस्तकसङ्ख्या पुस्तकस्य सङ्ख्या इत्यनया समा अस्ति इति नियमेन सर्वम् आह्रियताम् इति न विद्यते इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    NOT EXISTS (SELECT
    *
FROM
    sale_items t2
WHERE
    t2.book_id = t1.id);
```

```ssql
यत् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् इति आश्रित्य
    मूल्यम् २० इत्यस्मात् अधिकम् अस्ति इति नियमेन
    शीर्षकम्
आह्रियताम् ।
```

```sql
WITH derived_1 AS (
SELECT
    t1.title,
    t1.price
FROM
    books t1
)
SELECT
    t2.title
FROM
    derived_1 t2
WHERE
    t2.price > 20;
```

## Named queries (WITH)

A query built from parts names each part first, so it reads aloud as a
sequence of sentences. A name for rows is plural; a name for one value is
singular.

| SQL | SSQL | Note |
|---|---|---|
| `WITH dear AS (…)` | `महार्घाणि इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम् …` | the name, its stem, gender and number, then the query |
| a single value | `माध्यमूल्यम् इति आख्या माध्यमूल्य इति नपुंसकलिङ्गम् एकवचनम्` | a one-value name is used as a value |
| `WITH RECURSIVE` | `… आवर्तिका सञ्ज्ञा …` | the base query and the step, joined by `सङ्गमः` |
| guard against cycles | `सङ्ख्या चक्रनिवारणेन` | "by preventing a cycle" on this attribute |
| `CREATE VIEW v AS …` | `महार्घाणि इति दृश्यम् "dear_books" इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत् … इति दृश्यम्` | a named query kept in the database |

```ssql
माध्यमूल्यम् इति आख्या माध्यमूल्य इति नपुंसकलिङ्गम् एकवचनम्
    पुस्तकेभ्यः मूल्यस्य माध्यम् आह्रियताम् ।

महार्घाणि इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम्
    पुस्तकेभ्यः
        मूल्यम् माध्यमूल्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन
        शीर्षकम् च मूल्यम् च
    आह्रियेताम् ।

महार्घेभ्यः मूल्यम् अवरोहः इति क्रमेण शीर्षकम् आह्रियताम् ।
```

```sql
WITH माध्यमूल्य AS (
SELECT
    AVG(t1.price)
FROM
    books t1
),
महार्घ AS (
SELECT
    t2.title,
    t2.price
FROM
    books t2
WHERE
    t2.price > (SELECT * FROM माध्यमूल्य)
)
SELECT
    t3.title
FROM
    महार्घ t3
ORDER BY t3.price DESC NULLS LAST;
```

```ssql
स्तरस्थाः इति आख्या स्तरस्थ इति पुंलिङ्गम् बहुवचनम् आवर्तिका सञ्ज्ञा
    विक्रयाधिकारिभ्यः
        प्रबन्धकसङ्ख्या रिक्ता अस्ति इति नियमेन
        सङ्ख्या च नाम च १ स्तरः इति आख्या स्तर इति पुंलिङ्गम् एकवचनम् च
    आह्रियन्ताम् च
    विक्रयाधिकारिभ्यः
        स्तरस्थैः सह विक्रयाधिकारिणः प्रबन्धकसङ्ख्या स्तरस्थस्य सङ्ख्या इत्यनया समा अस्ति इति मेलनेन
        विक्रयाधिकारिणः सङ्ख्या च विक्रयाधिकारिणः नाम च
        स्तरस्थस्य स्तरः च १ च इत्यनयोः योगः स्तरः इति आख्या स्तर इति पुंलिङ्गम् एकवचनम् च
    आह्रियन्ताम् च
इत्यनयोः सङ्गमः सङ्ख्या चक्रनिवारणेन ।

स्तरस्थेभ्यः नाम च स्तरः च आह्रियेताम् ।
```

```sql
WITH RECURSIVE स्तरस्थ AS (
SELECT
    t1.id,
    t1.name,
    1 AS स्तरः,
    CHAR(31) || t1.id || CHAR(31) AS path
FROM
    sales_reps t1
WHERE
    t1.manager_id IS NULL UNION ALL SELECT
    t2.id,
    t2.name,
    t3.स्तरः + 1 AS स्तरः,
    t3.path || t2.id || CHAR(31) AS path
FROM
    sales_reps t2
JOIN स्तरस्थ t3 ON t2.manager_id = t3.id
WHERE
    instr(t3.path, CHAR(31) || t2.id || CHAR(31)) = 0
)
SELECT
    t4.name,
    t4.स्तरः
FROM
    स्तरस्थ t4;
```

```ssql
महार्घाणि इति दृश्यम् "dear_books" इति आख्या महार्घ इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम्
    यत् पुस्तकेभ्यः मूल्यम् ३० इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् आह्रियताम्
इति दृश्यम् ।
```

```sql
CREATE VIEW dear_books AS
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.price > 30;
```

## Combining results

Two queries are joined like two nouns, with `च … च इत्यनयोः`, and the
operation is a noun.

| SQL | SSQL | Note |
|---|---|---|
| `UNION` | `… च … च इत्यनयोः सङ्गमः` | "the meeting of the two" |
| `UNION ALL` | `… इत्यनयोः सर्वसङ्गमः` | keeps repeated rows |
| `INTERSECT` | `… इत्यनयोः प्रतिच्छेदः` | |
| `EXCEPT` | `… इत्यनयोः वर्जनम्` | "the leaving out" |

```ssql
ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सङ्गमः आह्रियताम् ।
```

```sql
SELECT
    t1.name
FROM
    customers t1 UNION SELECT
    t2.name
FROM
    authors t2;
```

```ssql
ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः सर्वसङ्गमः आह्रियताम् ।
```

```sql
SELECT
    t1.name
FROM
    customers t1 UNION ALL SELECT
    t2.name
FROM
    authors t2;
```

```ssql
ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः प्रतिच्छेदः आह्रियताम् ।
```

```sql
SELECT
    t1.name
FROM
    customers t1 INTERSECT SELECT
    t2.name
FROM
    authors t2;
```

```ssql
ग्राहकेभ्यः नाम आह्रियताम् च लेखकेभ्यः नाम आह्रियताम् च इत्यनयोः वर्जनम् आह्रियताम् ।
```

```sql
SELECT
    t1.name
FROM
    customers t1 EXCEPT SELECT
    t2.name
FROM
    authors t2;
```

## Window functions

A window is given after the function with `यत्र` ("where"): the partition
with `आधारेण विभाजनम्`, the order with `अनुसारम् आरोहक्रमेण` /
`अवरोहक्रमेण`.

| SQL | SSQL | Note |
|---|---|---|
| `OVER (PARTITION BY language …)` | `यत्र भाषायाः आधारेण विभाजनम्` | "division on the basis of the language" |
| `OVER (… ORDER BY price DESC)` | `मूल्यस्य अनुसारम् अवरोहक्रमेण` | |
| `ROW_NUMBER()` | `पङ्क्तिसङ्ख्या` | |
| `RANK()` / `DENSE_RANK()` | `श्रेणी` / `सघनश्रेणी` | |
| `NTILE(4)` | `४ भागेषु भागाङ्कः` | "the part number, in 4 parts" |
| `LAG(price)` / `LEAD(price)` | `पूर्वपङ्क्तेः मूल्यम्` / `अनन्तरपङ्क्तेः मूल्यम्` | "the previous row's price" |
| `LAG(price, 2)` | `द्वितीयपूर्वपङ्क्तेः मूल्यम्` | `तृतीय-` … `दशम-` for 3 to 10 rows |
| `SUM(price) OVER (…)` | `मूल्यस्य योगः यत्र …` | any aggregate |
| `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW` | `पङ्क्तयः अपरिमितपूर्ववर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम्` | a running total |
| `ROWS BETWEEN 2 PRECEDING AND CURRENT ROW` | `पङ्क्तयः २ पूर्ववर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम्` | a moving window |

```ssql
पुस्तकेभ्यः
    शीर्षकम् च
    पङ्क्तिसङ्ख्या यत्र भाषायाः आधारेण विभाजनम् मूल्यस्य अनुसारम् अवरोहक्रमेण क्रमाङ्कः इति आख्या क्रमाङ्क इति पुंलिङ्गम् एकवचनम् च
    श्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण मूल्यश्रेणी इति आख्या मूल्यश्रेणी इति स्त्रीलिङ्गम् एकवचनम् च
    सघनश्रेणी यत्र मूल्यस्य अनुसारम् अवरोहक्रमेण सघनक्रमः इति आख्या सघनक्रम इति पुंलिङ्गम् एकवचनम् च
    ४ भागेषु भागाङ्कः यत्र मूल्यस्य अनुसारम् आरोहक्रमेण भागः इति आख्या भाग इति पुंलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    t1.title,
    ROW_NUMBER() OVER (PARTITION BY t1.language ORDER BY t1.price DESC NULLS LAST) AS क्रमाङ्कः,
    RANK() OVER (ORDER BY t1.price DESC NULLS LAST) AS मूल्यश्रेणी,
    DENSE_RANK() OVER (ORDER BY t1.price DESC NULLS LAST) AS सघनक्रमः,
    NTILE(4) OVER (ORDER BY t1.price ASC NULLS LAST) AS भागः
FROM
    books t1;
```

```ssql
पुस्तकेभ्यः
    शीर्षकम् च
    पूर्वपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण पूर्वमूल्यम् इति आख्या पूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
    अनन्तरपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण अनन्तरमूल्यम् इति आख्या अनन्तरमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
    द्वितीयपूर्वपङ्क्तेः मूल्यम् यत्र मूल्यस्य अनुसारम् आरोहक्रमेण द्वितीयपूर्वमूल्यम् इति आख्या द्वितीयपूर्वमूल्य इति नपुंसकलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    t1.title,
    LAG(t1.price) OVER (ORDER BY t1.price ASC NULLS LAST) AS पूर्वमूल्यम्,
    LEAD(t1.price) OVER (ORDER BY t1.price ASC NULLS LAST) AS अनन्तरमूल्यम्,
    LAG(t1.price, 2) OVER (ORDER BY t1.price ASC NULLS LAST) AS द्वितीयपूर्वमूल्यम्
FROM
    books t1;
```

```ssql
विक्रयणेभ्यः
    विक्रयणदिनाङ्कः च
    सकलमूल्यस्य योगः यत्र विक्रयणदिनाङ्कस्य अनुसारम् आरोहक्रमेण पङ्क्तयः अपरिमितपूर्ववर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम् क्रमिकयोगः इति आख्या क्रमिकयोग इति पुंलिङ्गम् एकवचनम् च
    सकलमूल्यस्य माध्यम् यत्र विक्रयणदिनाङ्कस्य अनुसारम् आरोहक्रमेण पङ्क्तयः २ पूर्ववर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम् चलमाध्यम् इति आख्या चलमाध्य इति नपुंसकलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    t1.sale_date,
    SUM(t1.total_amount) OVER (ORDER BY t1.sale_date ASC NULLS LAST ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS क्रमिकयोगः,
    AVG(t1.total_amount) OVER (ORDER BY t1.sale_date ASC NULLS LAST ROWS BETWEEN 2 PRECEDING AND CURRENT ROW) AS चलमाध्यम्
FROM
    sales t1;
```

## Changing data

The table changed is in the locative ("in the books"), except for removal,
which takes the ablative ("from the customers"). The verb agrees with the
number of attributes set.

| SQL | SSQL | Note |
|---|---|---|
| `INSERT INTO books (isbn, title, price) VALUES (…)` | `पुस्तकेषु अङ्कः "978-0-00-000000-1" इति च शीर्षकम् "नवग्रन्थः" इति च मूल्यम् ३० इति च निवेश्यन्ताम्` | each attribute, then its value with `इति` |
| `INSERT INTO … SELECT …` | `प्रकाशकेषु नाम यत् लेखकेभ्यः नाम आह्रियताम् इति निवेश्यताम्` | the query gives the rows |
| `UPDATE books SET price = 25 WHERE …` | `पुस्तकेषु … इति नियमेन मूल्यम् २५ इति परिवर्त्यताम्` | |
| `UPDATE books SET price = 25` | `पुस्तकेषु सर्वत्र मूल्यम् २५ इति परिवर्त्यताम्` | every row: `सर्वत्र`, "everywhere" |
| `DELETE FROM … WHERE …` | `ग्राहकेभ्यः … इति नियमेन निष्कास्यताम्` | |
| `DELETE FROM customers` | `ग्राहकेभ्यः सर्वम् निष्कास्यताम्` | every row: `सर्वम्` |

```ssql
पुस्तकेषु अङ्कः "978-0-00-000000-1" इति च शीर्षकम् "नवग्रन्थः" इति च मूल्यम् ३० इति च निवेश्यन्ताम् ।
```

```sql
INSERT INTO books (isbn, title, price) VALUES ('978-0-00-000000-1', 'नवग्रन्थः', 30);
```

```ssql
प्रकाशकेषु नाम यत् लेखकेभ्यः नाम आह्रियताम् इति निवेश्यताम् ।
```

```sql
INSERT INTO publishers (name) SELECT
    t1.name
FROM
    authors t1;
```

```ssql
पुस्तकेषु भाषा "Sanskrit" इत्यनया समा अस्ति इति नियमेन मूल्यम् २५ इति परिवर्त्यताम् ।
```

```sql
UPDATE books SET price = 25 WHERE language = 'Sanskrit';
```

```ssql
पुस्तकेषु सर्वत्र मूल्यम् २५ इति परिवर्त्यताम् ।
```

```sql
UPDATE books SET price = 25;
```

```ssql
ग्राहकेभ्यः सङ्ख्या ५ इत्यस्याः अधिका अस्ति इति नियमेन निष्कास्यताम् ।
```

```sql
DELETE FROM customers WHERE id > 5;
```

```ssql
ग्राहकेभ्यः सर्वम् निष्कास्यताम् ।
```

```sql
DELETE FROM customers;
```

## Defining tables

A table is declared with its stem, gender and number (plural: a table holds
rows); each attribute is declared singular (it holds one value in a row).

| SQL | SSQL | Note |
|---|---|---|
| `CREATE TABLE shelves (…)` | `फलकाः इति पटलम् "shelves" इति आख्या फलक इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र … इति पटलम्` | |
| `name TEXT` | `नाम इति वाक्यम् "name" इति आख्या नामन् इति नपुंसकलिङ्गम् एकवचनम्` | types: `पूर्णाङ्कः`, `वास्तविकः`, `वाक्यम्`, `दिनाङ्कः`, `द्वैतम्` (true/false) |
| `id INTEGER PRIMARY KEY AUTOINCREMENT` | `प्राथमिकी क्रमिका सङ्ख्या इति पूर्णाङ्कः` | the constraint agrees with the attribute |
| `NOT NULL` | `अनिवार्यम् नाम` | "required" |
| `UNIQUE` | `अद्वितीयः अङ्कः` | |
| `REFERENCES stores` | `आपणेषु बद्धा आपणसङ्ख्या` | "tied to the stores" |
| `CREATE TEMPORARY TABLE` | `फलकाः इति तात्कालिकम् पटलम्` | for this session only |
| `DROP TABLE shelves` | `फलकाः इति पटलम् लुप्यताम्` | |
| `DROP VIEW IF EXISTS` | `महार्घाणि इति दृश्यम् विद्यते चेत् लुप्यताम्` | "if it exists" |
| `ALTER TABLE books ADD pages INTEGER` | `पुस्तकानि इति पटले पृष्ठसङ्ख्या इति पूर्णाङ्कः "pages" इति आख्या पृष्ठसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् योज्यताम्` | "let it be added" |
| `ALTER TABLE … DROP COLUMN genre` | `पुस्तकानि इति पटले विधा इति लुप्यताम्` | |
| `ALTER TABLE … RENAME COLUMN` | `पुस्तकानि इति पटले विधा इति तस्मात् "category" इति अभिधीयताम्` | "from that, let it be called" |
| `CREATE INDEX idx ON books (title)` | `पुस्तकानाम् शीर्षकम् आरोहः च मूल्यम् अवरोहः च इत्यनयोः आधारे "idx_tp" इति सूची रच्यताम्` | |
| `DROP INDEX IF EXISTS idx` | `विद्यते चेत् "idx_tp" इति सूची लुप्यताम्` | |

```ssql
फलकाः इति पटलम् "shelves" इति आख्या फलक इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र
    प्राथमिकी क्रमिका सङ्ख्या इति पूर्णाङ्कः "id" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    अनिवार्यम् नाम इति वाक्यम् "name" इति आख्या नामन् इति नपुंसकलिङ्गम् एकवचनम् च
    अद्वितीयः अङ्कः इति वाक्यम् "code" इति आख्या अङ्क इति पुंलिङ्गम् एकवचनम् च
    आपणेषु बद्धा आपणसङ्ख्या इति पूर्णाङ्कः "store_id" इति आख्या आपणसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
इति पटलम् ।
फलकाः इति पटलम् लुप्यताम् ।
```

```sql
CREATE TABLE shelves (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    code TEXT UNIQUE,
    store_id INTEGER REFERENCES stores(id)
);

DROP TABLE shelves;
```

```ssql
फलकाः इति तात्कालिकम् पटलम् "shelves" इति आख्या फलक इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र
    अनिवार्यम् नाम इति वाक्यम् "name" इति आख्या नामन् इति नपुंसकलिङ्गम् एकवचनम्
इति पटलम् ।
```

```sql
CREATE TEMPORARY TABLE shelves (
    name TEXT NOT NULL
);
```

```ssql
पुस्तकानि इति पटले पृष्ठसङ्ख्या इति पूर्णाङ्कः "pages" इति आख्या पृष्ठसङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् योज्यताम् ।
पुस्तकानि इति पटले विधा इति तस्मात् "category" इति अभिधीयताम् ।
```

```sql
ALTER TABLE books ADD COLUMN pages INTEGER;

ALTER TABLE books RENAME COLUMN genre TO category;
```

```ssql
पुस्तकानि इति पटले विधा इति लुप्यताम् ।
```

```sql
ALTER TABLE books DROP COLUMN genre;
```

```ssql
पुस्तकानाम् शीर्षकम् आरोहः च मूल्यम् अवरोहः च इत्यनयोः आधारे "idx_tp" इति सूची रच्यताम् ।
विद्यते चेत् "idx_tp" इति सूची लुप्यताम् ।
महार्घाणि इति दृश्यम् विद्यते चेत् लुप्यताम् ।
```

```sql
CREATE INDEX idx_tp ON books (title ASC, price DESC);

DROP INDEX IF EXISTS idx_tp;

DROP VIEW IF EXISTS महार्घाणि;
```

## Transactions and plans

| SQL | SSQL | Note |
|---|---|---|
| `BEGIN` | `व्यवहारः प्रारभ्यताम्` | "let the transaction be begun" |
| `COMMIT` | `व्यवहारः स्थिरीक्रियताम्` | "be made firm" |
| `ROLLBACK` | `व्यवहारः प्रत्याह्रियताम्` | "be withdrawn" |
| `SAVEPOINT sp` | `"sp" इति सङ्ग्रहबिन्दुः स्थाप्यताम्` | |
| `ROLLBACK TO SAVEPOINT sp` | `"sp" इति सङ्ग्रहबिन्दुम् प्रति व्यवहारः प्रत्याह्रियताम्` | |
| `EXPLAIN QUERY PLAN …` | `… विशदीक्रियताम्` | in place of the verb: "let it be explained" |

```ssql
व्यवहारः प्रारभ्यताम् ।
"sp" इति सङ्ग्रहबिन्दुः स्थाप्यताम् ।
पुस्तकेषु सर्वत्र मूल्यम् २५ इति परिवर्त्यताम् ।
"sp" इति सङ्ग्रहबिन्दुम् प्रति व्यवहारः प्रत्याह्रियताम् ।
व्यवहारः स्थिरीक्रियताम् ।
```

```sql
BEGIN;
SAVEPOINT sp;
UPDATE books SET price = 25;
ROLLBACK TO SAVEPOINT sp;
COMMIT;
```

```ssql
व्यवहारः प्रारभ्यताम् ।
ग्राहकेभ्यः सर्वम् निष्कास्यताम् ।
व्यवहारः प्रत्याह्रियताम् ।
```

```sql
BEGIN;
DELETE FROM customers;
ROLLBACK;
```

```ssql
पुस्तकेभ्यः मूल्यम् २० इत्यस्मात् अधिकम् अस्ति इति नियमेन शीर्षकम् विशदीक्रियताम् ।
```

```sql
EXPLAIN QUERY PLAN SELECT
    t1.title
FROM
    books t1
WHERE
    t1.price > 20;
```

## External values (parameters)

A value the program supplies at run time is declared first, then used like
any value. They bind in the order declared: `?1`, `?2` on SQLite, `$1`, `$2`
on PostgreSQL.

| SQL | SSQL | Note |
|---|---|---|
| `?1` / `$1` | `सीमा इति बाह्या सञ्ज्ञा ।` | "an outside name" |
| `WHERE price > ?1` | `मूल्यम् सीमा इत्यस्मात् अधिकम् अस्ति` | |
| `LIMIT ?2` | `पृष्ठपरिमाणम् इति मित्या` | |

```ssql
सीमा इति बाह्या सञ्ज्ञा ।
पृष्ठपरिमाणम् इति बाह्या सञ्ज्ञा ।
पुस्तकेभ्यः
    मूल्यम् सीमा इत्यस्मात् अधिकम् अस्ति इति नियमेन
    मूल्यम् आरोहः इति क्रमेण
    पृष्ठपरिमाणम् इति मित्या
    शीर्षकम्
आह्रियताम् ।
```

```sql
SELECT
    t1.title
FROM
    books t1
WHERE
    t1.price > ?1
ORDER BY t1.price ASC NULLS LAST
LIMIT ?2;
```

## Pure functions

A pure function is defined once and copied into each query that calls it. It
gives the same value for the same inputs, so its body works only on its
parameters: the clock or a random number is passed in as a parameter.

| SQL | SSQL | Note |
|---|---|---|
| define | `द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च` | the name declared, then the type returned |
| parameter | `मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते` | `दीयते` / `दीयेते` / `दीयन्ते` for one, two, more |
| result | `… इति उत्तरम् प्रतिदीयताम् इति कार्यम्` | "let the answer be returned" |
| call, one value | `मूल्यस्य द्विगुणितम्` | the genitive, as for a built-in |
| call, several values | `मूल्यम् च ५ च प्रदाय करसहितमूल्यम्` | "having supplied" |

```ssql
द्विगुणितम् इति शुद्धम् कार्यम् इति आख्या द्विगुणित इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च
    मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् दीयते
    मूल्यम् च २ च इत्यनयोः गुणनम् इति उत्तरम् प्रतिदीयताम्
इति कार्यम् ।

करसहितमूल्यम् इति शुद्धम् कार्यम् इति आख्या करसहितमूल्य इति नपुंसकलिङ्गम् एकवचनम् रच्यताम् यत्र वास्तविकः प्रतिदीयते च
    मूल्यम् इति वास्तविकः इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
    करः इति वास्तविकः इति आख्या कर इति पुंलिङ्गम् एकवचनम् च
    दीयेते
    मूल्यम् च करः च इत्यनयोः योगः इति उत्तरम् प्रतिदीयताम्
इति कार्यम् ।

पुस्तकेभ्यः मूल्यस्य द्विगुणितम् च मूल्यम् च ५ च प्रदाय करसहितमूल्यम् च आह्रियेताम् ।
```

```sql
SELECT
    ((t1.price) * 2),
    ((t1.price) + (5))
FROM
    books t1;
```

## Common patterns

### Top N in each group

The three dearest books in each language: rank them in a named query, then
keep the first three.

```ssql
क्रमितानि इति आख्या क्रमित इति नपुंसकलिङ्गम् बहुवचनम्
    पुस्तकेभ्यः
        भाषा च शीर्षकम् च मूल्यम् च
        पङ्क्तिसङ्ख्या यत्र भाषायाः आधारेण विभाजनम् मूल्यस्य अनुसारम् अवरोहक्रमेण क्रमाङ्कः इति आख्या क्रमाङ्क इति पुंलिङ्गम् एकवचनम् च
    आह्रियन्ताम् ।

क्रमितेभ्यः क्रमाङ्कः ३ इत्यस्मात् अधिकः नास्ति इति नियमेन भाषा च शीर्षकम् च मूल्यम् च आह्रियन्ताम् ।
```

```sql
WITH क्रमित AS (
SELECT
    t1.language,
    t1.title,
    t1.price,
    ROW_NUMBER() OVER (PARTITION BY t1.language ORDER BY t1.price DESC NULLS LAST) AS क्रमाङ्कः
FROM
    books t1
)
SELECT
    t2.language,
    t2.title,
    t2.price
FROM
    क्रमित t2
WHERE
    t2.क्रमाङ्कः <= 3;
```

### Repeated values

E-mail addresses used by more than one customer.

```ssql
ग्राहकेभ्यः
    विद्युत्पत्रम् इति समूहेन
    पङ्क्तीनाम् गणना १ इत्यस्याः अधिका अस्ति इति समूहनियमेन
    विद्युत्पत्रम् च पङ्क्तीनाम् गणना च
आह्रियेताम् ।
```

```sql
SELECT
    t1.email,
    COUNT(*)
FROM
    customers t1
GROUP BY t1.email
HAVING COUNT(*) > 1;
```

### The second-highest value

```ssql
महत्तममूल्यम् इति आख्या महत्तममूल्य इति नपुंसकलिङ्गम् एकवचनम्
    पुस्तकेभ्यः मूल्यस्य महत्तमम् आह्रियताम् ।

पुस्तकेभ्यः
    मूल्यम् महत्तममूल्यम् इत्यस्मात् न्यूनम् अस्ति इति नियमेन
    मूल्यस्य महत्तमम्
आह्रियताम् ।
```

```sql
WITH महत्तममूल्य AS (
SELECT
    MAX(t1.price)
FROM
    books t1
)
SELECT
    MAX(t2.price)
FROM
    books t2
WHERE
    t2.price < (SELECT * FROM महत्तममूल्य);
```

### Each row against its group

Each book's price beside the average of its language.

```ssql
पुस्तकेभ्यः
    शीर्षकम् च
    मूल्यम् च
    मूल्यस्य माध्यम् यत्र भाषायाः आधारेण विभाजनम् भाषामाध्यम् इति आख्या भाषामाध्य इति नपुंसकलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    t1.title,
    t1.price,
    AVG(t1.price) OVER (PARTITION BY t1.language) AS भाषामाध्यम्
FROM
    books t1;
```

### Sales per month

```ssql
विक्रयणेभ्यः
    विक्रयणदिनाङ्कस्य वर्षम् च विक्रयणदिनाङ्कस्य मासः च इति समूहेन
    विक्रयणदिनाङ्कस्य वर्षम् आरोहः च विक्रयणदिनाङ्कस्य मासः आरोहः च इति क्रमेण
    विक्रयणदिनाङ्कस्य वर्षम् च
    विक्रयणदिनाङ्कस्य मासः च
    सकलमूल्यस्य योगः मासिकयोगः इति आख्या मासिकयोग इति पुंलिङ्गम् एकवचनम् च
आह्रियन्ताम् ।
```

```sql
SELECT
    CAST(strftime('%Y', t1.sale_date) AS INTEGER),
    CAST(strftime('%m', t1.sale_date) AS INTEGER),
    SUM(t1.total_amount) AS मासिकयोगः
FROM
    sales t1
GROUP BY CAST(strftime('%Y', t1.sale_date) AS INTEGER), CAST(strftime('%m', t1.sale_date) AS INTEGER)
ORDER BY CAST(strftime('%Y', t1.sale_date) AS INTEGER) ASC NULLS LAST, CAST(strftime('%m', t1.sale_date) AS INTEGER) ASC NULLS LAST;
```

## Grammar at a glance

The verb agrees with how many things it is said of:

| Number | Fetch | Insert | Change | Parameters given |
|---|---|---|---|---|
| one | `आह्रियताम्` | `निवेश्यताम्` | `परिवर्त्यताम्` | `दीयते` |
| two | `आह्रियेताम्` | `निवेश्येताम्` | `परिवर्त्येताम्` | `दीयेते` |
| three or more | `आह्रियन्ताम्` | `निवेश्यन्ताम्` | `परिवर्त्यन्ताम्` | `दीयन्ते` |

The pronoun `इति …` points at the value before it, and takes the gender of
the attribute it is compared with:

| Case | Use | Masculine / neuter | Feminine |
|---|---|---|---|
| instrumental | equal to, like, a further operand | `इत्यनेन` | `इत्यनया` |
| ablative | more than, less than | `इत्यस्मात्` | `इत्यस्याः` |
| genitive | of (what is replaced) | `इत्यस्य` | `इत्यस्याः` |
| locative plural | among (IN) | `इत्येषु` | `इत्यासु` |
| dual | between, among two, two queries | `इत्यनयोः` | `इत्यनयोः` |

The words that agree with an attribute:

| Word | Masculine | Feminine | Neuter |
|---|---|---|---|
| equal | `समः` | `समा` | `समम्` |
| more | `अधिकः` | `अधिका` | `अधिकम्` |
| less | `न्यूनः` | `न्यूना` | `न्यूनम्` |
| like | `सदृशः` | `सदृशी` | `सदृशम्` |
| empty | `रिक्तः` | `रिक्ता` | `रिक्तम्` |
| negative | `ऋणात्मकः` | `ऋणात्मिका` | `ऋणात्मकम्` |
