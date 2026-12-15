#!/usr/bin/env python3
"""Check docs/reference/quick-reference.md, the whole language on one page.

Every example in it is a complete SSQL statement (a ```ssql block). Each one:
- compiles for SQLite and for PostgreSQL (a block whose first line is
  `// PostgreSQL only` or `// SQLite only` compiles for that database, and
  the other must refuse it);
- runs on a fresh copy of the seeded University Bookstore database, unless
  it binds external values or is for PostgreSQL only;
- is followed by a ```sql block holding exactly what the compiler writes for
  SQLite (or for PostgreSQL, for a PostgreSQL-only example). `--write`
  rewrites those blocks from the compiler.

Every form a table shows (each `code` span in the SSQL column of a table
whose first heading is `SQL`) appears,
word for word, in an example of the same section; a form written with `…`
appears piece by piece, in order, in one example. So no form on the page is
left unchecked.

Usage: uv run python3 scripts/check_quick_reference.py [--write]
"""

from __future__ import annotations

import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DOC = REPO / "docs" / "reference" / "quick-reference.md"
COMPILER = REPO / "target" / "release" / "ssql_compiler"
BOOKSTORE = REPO / "examples" / "university_bookstore" / "SAMSQL"
DEVANAGARI = re.compile(r"[ऀ-ॿ]")


def compile_ssql(source: str, dialect: str, work: Path) -> tuple[bool, str]:
    """The SQL the compiler writes for `source`, without its header comment."""
    query = work / "q.सं"
    out = work / "q.sql"
    query.write_text(source, encoding="utf-8")
    if out.exists():
        out.unlink()
    env = os.environ.copy()
    env["SSQL_CACHE_DIR"] = str(work / "cache" / dialect)
    res = subprocess.run(
        [str(COMPILER), "--dialect", dialect, "--output", str(out), str(query)],
        capture_output=True, text=True, env=env, timeout=60,
    )
    if res.returncode != 0:
        return False, (res.stderr + res.stdout).strip()
    sql = out.read_text(encoding="utf-8")
    body = [line for line in sql.splitlines() if not line.startswith("-- ")]
    return True, "\n".join(body).strip()


def build_bookstore(work: Path) -> Path:
    """The seeded University Bookstore, compiled from its own SSQL."""
    db = work / "bookstore.db"
    con = sqlite3.connect(db)
    for name in ("schema.सं", "seed.सं"):
        src = work / name
        shutil.copyfile(BOOKSTORE / name, src)
        out = work / (name + ".sql")
        env = os.environ.copy()
        env["SSQL_CACHE_DIR"] = str(work / "cache")
        res = subprocess.run([str(COMPILER), "--dialect", "sqlite", "--output", str(out), str(src)],
                             capture_output=True, text=True, env=env, timeout=120)
        if res.returncode != 0:
            sys.exit(f"the bookstore's {name} does not compile:\n{res.stderr}{res.stdout}")
        con.executescript(out.read_text(encoding="utf-8"))
    con.commit()
    con.close()
    return db


def blocks(text: str):
    """Each section (## heading): its title, its table forms and its
    examples. An example is (line number, SSQL, the ```sql block after it or
    None, and that block's line span)."""
    sections = []
    title, forms, examples = "(top)", [], []
    maps_sql = False
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("## "):
            sections.append((title, forms, examples))
            title, forms, examples = line[3:].strip(), [], []
        elif line.startswith("|") and not re.match(r"^\|[\s:|-]+\|$", line):
            cells = [c.strip().replace("\x00", "|") for c in line.replace("\\|", "\x00").strip().strip("|").split("|")]
            if not lines[i - 1].startswith("|"):
                # A table's header: one that maps SQL to SSQL has its forms
                # checked; a paradigm (the verbs by number, say) has none.
                maps_sql = cells[0] == "SQL"
            elif maps_sql and len(cells) >= 2 and DEVANAGARI.search(cells[1]):
                for span in re.findall(r"`([^`]+)`", cells[1]):
                    if DEVANAGARI.search(span):
                        forms.append((i + 1, span))
        elif line.strip() == "```ssql":
            start = i + 1
            j = i + 1
            while lines[j].strip() != "```":
                j += 1
            ssql = "\n".join(lines[i + 1:j]) + "\n"
            # The SQL the compiler writes, right after (blank lines between).
            k = j + 1
            while k < len(lines) and not lines[k].strip():
                k += 1
            sql, sql_span = None, None
            if k < len(lines) and lines[k].strip() == "```sql":
                m = k + 1
                while lines[m].strip() != "```":
                    m += 1
                sql, sql_span = "\n".join(lines[k + 1:m]), (k + 1, m)
                j = m
            examples.append((start, ssql, sql, sql_span))
            i = j
        i += 1
    sections.append((title, forms, examples))
    return [s for s in sections if s[1] or s[2]]


def words(s: str) -> str:
    return " ".join(s.split())


def form_is_shown(form: str, examples) -> bool:
    pieces = [words(p) for p in form.split("…") if p.strip()]
    for _, ssql, _, _ in examples:
        text = words(ssql)
        at = 0
        for piece in pieces:
            found = text.find(piece, at)
            if found < 0:
                break
            at = found + len(piece)
        else:
            return True
    return False


def main() -> int:
    write = "--write" in sys.argv
    if not COMPILER.exists():
        print(f"❌ {COMPILER} is missing: cargo build --release", flush=True)
        return 1
    text = DOC.read_text(encoding="utf-8")
    lines = text.splitlines()
    failures: list[str] = []
    replacements: list[tuple[tuple[int, int] | None, int, str]] = []
    checked = 0
    with tempfile.TemporaryDirectory(prefix="ssql_quickref_") as tmp:
        work = Path(tmp)
        shutil.copyfile(BOOKSTORE / "schema.सं", work / "schema.सं")
        dbdir = work / "db"
        dbdir.mkdir()
        template = build_bookstore(dbdir)
        for title, forms, examples in blocks(text):
            for line_no, form in forms:
                if not form_is_shown(form, examples):
                    failures.append(f"line {line_no} ({title}): `{form}` appears in no example of its section")
            for line_no, ssql, shown_sql, sql_span in examples:
                checked += 1
                first = ssql.strip().splitlines()[0].strip()
                only = {"// PostgreSQL only": "postgres", "// SQLite only": "sqlite"}.get(first)
                where = f"line {line_no} ({title})"
                results = {}
                for dialect in ("sqlite", "postgres"):
                    ok, out = compile_ssql(ssql, dialect, work)
                    results[dialect] = (ok, out)
                    if only and dialect != only:
                        if ok:
                            failures.append(f"{where}: marked `{first}`, but it compiles for {dialect} too")
                    elif not ok:
                        failures.append(f"{where}: does not compile for {dialect}:\n{out}")
                shown_dialect = only or "sqlite"
                ok, compiled = results[shown_dialect]
                if not ok:
                    continue
                if (shown_sql or "").strip() != compiled:
                    if write:
                        replacements.append((sql_span, line_no, compiled))
                    else:
                        failures.append(f"{where}: the SQL shown is not what the compiler writes; run with --write\n  compiler: {compiled}")
                if only == "postgres" or "बाह्या सञ्ज्ञा" in ssql:
                    continue
                db = work / "run.db"
                shutil.copyfile(template, db)
                con = sqlite3.connect(db)
                try:
                    con.executescript(compiled)
                except sqlite3.Error as e:
                    failures.append(f"{where}: the compiled SQL fails in SQLite: {e}")
                finally:
                    con.close()
    if write and replacements:
        # From the bottom up, so earlier line numbers stay valid.
        for sql_span, line_no, compiled in sorted(replacements, key=lambda r: r[1], reverse=True):
            new = compiled.splitlines()
            if sql_span:
                a, b = sql_span
                lines[a:b] = new
            else:
                # After the ```ssql block's closing fence.
                end = line_no
                while lines[end].strip() != "```":
                    end += 1
                lines[end + 1:end + 1] = ["", "```sql", *new, "```"]
        DOC.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"✍️  rewrote {len(replacements)} SQL block(s) in {DOC.relative_to(REPO)}")
        return main_check_after_write()
    for f in failures:
        print(f"❌ [QUICK REFERENCE] {f}", flush=True)
    print(f"📇 Quick Reference Verified: {checked - len([f for f in failures if 'compile' in f or 'fails' in f or 'SQL shown' in f])}/{checked} examples; {len(failures)} problem(s)", flush=True)
    return 1 if failures else 0


def main_check_after_write() -> int:
    sys.argv = [a for a in sys.argv if a != "--write"]
    return main()


if __name__ == "__main__":
    sys.exit(main())
