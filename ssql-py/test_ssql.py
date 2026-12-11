"""Tests for the SSQL Python binding (`ssql`).

Run with: uv run --frozen pytest ssql-py/test_ssql.py
"""

import pytest
import ssql

BOOKS_SCHEMA = """
पुस्तकानि इति पटलम् "books" इति आख्या पुस्तक इति नपुंसकलिङ्गम् बहुवचनम् रच्यताम् यत्र
    प्राथमिकी क्रमिका सङ्ख्या इति पूर्णाङ्कः "id" इति आख्या सङ्ख्या इति स्त्रीलिङ्गम् एकवचनम् च
    शीर्षकम् इति वाक्यम् "title" इति आख्या शीर्षक इति नपुंसकलिङ्गम् एकवचनम् च
    मूल्यम् इति वास्तविकः "price" इति आख्या मूल्य इति नपुंसकलिङ्गम् एकवचनम् च
  इति पटलम् ।
"""

DOC_WORDS_SCHEMA = """
लेखशब्दाः इति पटलम् "doc_words" इति आख्या लेखशब्द इति पुंलिङ्गम् बहुवचनम् रच्यताम् यत्र
    लेखपरिचयः इति वाक्यम् "doc_uuid" इति आख्या लेखपरिचय इति पुंलिङ्गम् एकवचनम्
  इति पटलम् ।
"""


def sql_body(sql: str) -> str:
    """The generated SQL without header comments, whitespace-normalised."""
    return " ".join(" ".join(l for l in sql.splitlines() if not l.startswith("--")).split())


@pytest.fixture
def books():
    return ssql.Compiler(BOOKS_SCHEMA, "sqlite")


def test_basic_select(books):
    assert sql_body(books.compile("पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।")) == "SELECT t1.title FROM books t1;"


def test_compile_safe_reports_success_and_failure(books):
    ok = books.compile_safe("पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।")
    assert ok.success and ok.error is None and "SELECT" in ok.sql
    bad = books.compile_safe("पुस्तकेभ्यः शीर्षकम् ।")
    assert not bad.success and bad.sql is None
    assert "the statement has no verb" in bad.error


def test_postgres_dialect():
    pg = ssql.Compiler(BOOKS_SCHEMA, "postgres")
    assert "price NUMERIC" in pg.compile(BOOKS_SCHEMA)


def test_external_parameter_becomes_placeholder():
    c = ssql.Compiler(DOC_WORDS_SCHEMA, "sqlite")
    sql = sql_body(c.compile(
        "लक्ष्यपरिचयः इति बाह्या सञ्ज्ञा । "
        "लेखशब्देभ्यः लेखपरिचयः लक्ष्यपरिचयः इत्यनेन समः अस्ति इति नियमेन लेखपरिचयस्य गणना आह्रियताम् ।"
    ))
    assert "COUNT(t1.doc_uuid)" in sql and "?" in sql


def test_parameters_and_their_types_in_binding_order(books):
    # Numbered in declaration order, each statement from 1; the types are
    # the schema's, the same as the `-- Bind:` comment shows.
    r = books.compile_safe(
        "नवशीर्षकम् इति बाह्या सञ्ज्ञा । नवमूल्यम् इति बाह्या सञ्ज्ञा । पृष्ठपरिमाणम् इति बाह्या सञ्ज्ञा ।\n"
        "पुस्तकेषु शीर्षकम् नवशीर्षकम् इति च मूल्यम् नवमूल्यम् इति च निवेश्येताम् ।\n"
        "पुस्तकेभ्यः मूल्यम् नवमूल्यम् इत्यस्मात् अधिकम् अस्ति इति नियमेन पृष्ठपरिमाणम् इति मित्या शीर्षकम् आह्रियताम् ।"
    )
    assert r.success, r.error
    assert r.parameters == [["नवशीर्षकम्", "नवमूल्यम्"], ["नवमूल्यम्", "पृष्ठपरिमाणम्"]]
    assert r.parameter_types == [["text", "numeric"], ["numeric", "integer"]]
    assert "?1 = नवमूल्यम् (numeric), ?2 = पृष्ठपरिमाणम् (integer)" in r.sql


def test_parameter_used_twice_is_listed_once(books):
    r = books.compile_safe(
        "लक्ष्यमूल्यम् इति बाह्या सञ्ज्ञा ।\n"
        "पुस्तकेभ्यः मूल्यम् लक्ष्यमूल्यम् इत्यस्मात् अधिकम् अस्ति वा मूल्यम् लक्ष्यमूल्यम् इत्यनेन समम् अस्ति वा इति नियमेन शीर्षकम् आह्रियताम् ।"
    )
    assert r.success, r.error
    assert r.parameters == [["लक्ष्यमूल्यम्"]] and r.parameter_types == [["numeric"]]


def test_parameter_with_no_column_has_no_type(books):
    # Only a function's operand: nothing in the schema gives it a type.
    r = books.compile_safe(
        "अङ्कसङ्ख्या इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः मूल्यस्य अङ्कसङ्ख्या इत्यनेन सन्निकटनम् आह्रियताम् ।"
    )
    assert r.success, r.error
    assert r.parameters == [["अङ्कसङ्ख्या"]] and r.parameter_types == [[None]]


def test_anusvara_spellings_compile_to_the_same_sql(books):
    # Owner decision 2026-12-09 (internal issue 0002): an anusvāra before a
    # stop is read as the class nasal, a final one as म्.
    standard = books.compile_safe(
        "नवसङ्ख्या इति बाह्या सञ्ज्ञा । पुस्तकेभ्यः सङ्ख्या नवसङ्ख्या इत्यनया समा अस्ति इति नियमेन "
        "शीर्षकम् च मूल्यम् च आह्रियेताम् ।"
    )
    typed = books.compile_safe(
        "नवसंख्या इति बाह्या संज्ञा । पुस्तकेभ्यः संख्या नवसंख्या इत्यनया समा अस्ति इति नियमेन "  # lexicon-allow
        "शीर्षकं च मूल्यं च आह्रियेतां ।"  # lexicon-allow
    )
    assert typed.success, typed.error
    assert typed.sql == standard.sql
    # Names are reported in the standard spelling; standard_spelling() turns
    # an application's own key into it.
    assert typed.parameters == [["नवसङ्ख्या"]]
    assert ssql.standard_spelling("नवसंख्या") == "नवसङ्ख्या"  # lexicon-allow
    assert ssql.standard_spelling("शीर्षकं") == "शीर्षकम्"  # lexicon-allow
    assert ssql.standard_spelling("संस्कृतम्") == "संस्कृतम्"


def test_no_parameters_and_failures_give_empty_lists(books):
    ok = books.compile_safe("पुस्तकेभ्यः शीर्षकम् आह्रियताम् ।")
    assert ok.parameters == [[]] and ok.parameter_types == [[]]
    bad = books.compile_safe("पुस्तकेभ्यः शीर्षकम् ।")
    assert bad.parameters == [] and bad.parameter_types == []


def test_count_and_select_all(books):
    assert "COUNT(*)" in books.compile("पुस्तकेभ्यः पङ्क्तीनाम् गणना आह्रियताम् ।")
    assert sql_body(books.compile("पुस्तकेभ्यः सर्वम् आह्रियताम् ।")) == "SELECT * FROM books t1;"


def test_explicit_field_access():
    c = ssql.Compiler(DOC_WORDS_SCHEMA, "sqlite")
    sql = sql_body(c.compile(
        'लेखशब्देभ्यः लेखशब्दस्य लेखपरिचयः "123" इत्यनेन समः अस्ति इति नियमेन लेखशब्दस्य लेखपरिचयः आह्रियताम् ।'
    ))
    assert "WHERE t1.doc_uuid = '123'" in sql


def test_errors_raise_compile_error_with_cause(books):
    with pytest.raises(ssql.CompileError) as err:
        books.compile("Invalid SSQL Garbage")
    # The full cause chain, not just the outermost context.
    assert "Syntax error:" in str(err.value) and "Unexpected character" in str(err.value)


def test_calls_do_not_leak_ctes_into_later_calls(books):
    with_cte = (
        "गृहीतपुस्तकानि इति आख्या गृहीतपुस्तक इति नपुंसकलिङ्गम् बहुवचनम् पुस्तकेभ्यः शीर्षकम् च मूल्यम् च आह्रियेताम् । "
        "गृहीतपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।"
    )
    assert "WITH गृहीतपुस्तक AS" in books.compile(with_cte)
    # A later query that only names the CTE must not compile on the strength
    # of the earlier call (a fresh compiler rejects it too).
    with pytest.raises(ssql.CompileError):
        books.compile("गृहीतपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।")
    with pytest.raises(ssql.CompileError):
        ssql.Compiler(BOOKS_SCHEMA, "sqlite").compile("गृहीतपुस्तकेभ्यः शीर्षकम् आह्रियताम् ।")
