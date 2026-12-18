"""The quick reference for readers without JavaScript, and for AI agents.

From `docs/reference/quick-reference.md`, written into `website/`:

- `reference.html`: the whole reference as one static page. Its text needs
  no script, so a crawler, a screen reader or an agent that fetches the page
  reads all of it. It wears the home page's header (navigation and the
  appearance controls, copied from `index.html` at build time) and the
  site's stylesheet; `theme.js` applies the reader's chosen theme.
- `llms.txt`: the site's map for language models (https://llmstxt.org): what
  SSQL is, and where the full text is.
- `llms-full.txt`: the quick reference and the constitution as Markdown, in
  one file.
- `sitemap.xml` and `robots.txt`: the pages a search engine should index.
  Each page's `lastmod` is the date of the latest release in CHANGELOG.md,
  so the files change only when a release does.

The quick reference uses a small part of Markdown (headings, paragraphs,
tables, lists, fenced code, inline code, emphasis and links); `render` covers
exactly that part.

Code is highlighted when the page is built, with the playground's colour
classes (`hl-…`), so the highlighting needs no script. An SSQL word takes its
class from the VS Code grammar, which `tests/vocabulary_test.rs` keeps in
step with the compiler's vocabulary; the SQL is the compiler's output, which
writes keywords in capitals and a function directly before its `(`.
"""

from __future__ import annotations

import hashlib
import html
import json
import re
from datetime import date
from functools import lru_cache
from pathlib import Path

SITE = "https://performance.github.io/SSQL/"
REPO = "https://github.com/performance/SSQL"
BRANCH = "research_preview"
INDEX = Path(__file__).resolve().parent / "index.html"
GRAMMAR = Path(__file__).resolve().parent.parent / "editors" / "vscode" / "syntaxes" / "ssql.tmLanguage.json"

# The grammar's scopes, as the playground's colour classes.
SCOPE_CLASSES = (
    ("keyword.other.dml", "hl-verb"),
    ("keyword.operator.comparison", "hl-comp"),
    ("keyword.operator.date", "hl-agg"),
    ("support.function", "hl-agg"),
    ("storage.type", "hl-type"),
    ("keyword", "hl-clause"),
)
WORD_PATTERN = re.compile(r"^\(\?:\^\|\(\?<=\[\\s\(\),।\]\)\)\((.*)\)\(\?=\[\\s\(\),।\]\|\$\)$")
SSQL_TOKEN = re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"|[।॥]|\s+|[^\s"।॥]+')
SSQL_NUMBER = re.compile(r"^-?[०-९]+(?:\.[०-९]+)?$")
SQL_TOKEN = re.compile(r"--[^\n]*|'(?:''|[^'])*'|\"(?:\"\"|[^\"])*\"|\s+|[A-Za-z_]\w*(?=\()|[A-Za-z_]\w*"
                       r"|[$?]\d*|\d+(?:\.\d+)?|.")
SQL_STATEMENTS = {"SELECT", "INSERT", "UPDATE", "DELETE", "CREATE", "DROP", "ALTER", "WITH", "BEGIN", "COMMIT", "ROLLBACK"}


@lru_cache(maxsize=1)
def word_classes() -> dict[str, str]:
    """Each word the VS Code grammar highlights, with its colour class. A word
    in two patterns takes the first, as in the editor."""
    grammar = json.loads(GRAMMAR.read_text(encoding="utf-8"))
    classes: dict[str, str] = {}
    for top in grammar["patterns"]:
        group = grammar["repository"].get(top.get("include", "").lstrip("#"), {})
        for pattern in group.get("patterns", [group]):
            found = WORD_PATTERN.match(pattern.get("match", ""))
            if not found:
                continue
            cls = next(c for prefix, c in SCOPE_CLASSES if pattern["name"].startswith(prefix))
            for word in found.group(1).replace("\\x{0902}", "\u0902").split("|"):
                classes.setdefault(word, cls)
    return classes


def span(cls: str, text: str) -> str:
    escaped = html.escape(text, quote=False)
    return f'<span class="{cls}">{escaped}</span>' if cls else escaped


def highlight_ssql(code: str) -> str:
    classes = word_classes()
    out = []
    for token in SSQL_TOKEN.findall(code):
        if token.startswith("//"):
            cls = "hl-comment"
        elif token.startswith('"'):
            cls = "hl-str"
        elif token in "।॥":
            cls = "hl-danda"
        elif token.isspace():
            cls = ""
        elif SSQL_NUMBER.match(token):
            cls = "hl-num"
        else:
            cls = classes.get(token, "")
            if not cls and token.endswith("पर्यन्तम्"):
                cls = "hl-clause" if classes.get(token[: -len("पर्यन्तम्")]) else ""
        out.append(span(cls, token))
    return "".join(out)


def highlight_sql(code: str) -> str:
    out = []
    for found in SQL_TOKEN.finditer(code):
        token = found.group()
        if token.startswith("--"):
            cls = "hl-comment"
        elif token.startswith("'"):
            cls = "hl-str"
        elif token == ";":
            cls = "hl-danda"
        elif token[0].isdigit() or token[0] in "$?":
            cls = "hl-num"
        elif code.startswith("(", found.end()) and (token[0].isalpha() or token[0] == "_"):
            cls = "hl-agg"
        elif token.isupper() and len(token) > 1:
            cls = "hl-verb" if token in SQL_STATEMENTS else "hl-clause"
        else:
            cls = ""
        out.append(span(cls, token))
    return "".join(out)


def absolute_link(target: str, doc_dir: str) -> str:
    """A link written relative to the Markdown file, as a GitHub URL."""
    if re.match(r"^[a-z]+:", target) or target.startswith("#"):
        return target
    parts = (doc_dir + "/" + target).split("/")
    out: list[str] = []
    for part in parts:
        if part == "..":
            out.pop()
        elif part and part != ".":
            out.append(part)
    return f"{REPO}/blob/{BRANCH}/" + "/".join(out)


def slug(text: str) -> str:
    text = re.sub(r"[`*]", "", text).lower()
    text = re.sub(r"[^\w\s-]", "", text)
    return re.sub(r"\s+", "-", text.strip())


def inline(text: str, doc_dir: str) -> str:
    """Inline Markdown: code spans first, so nothing inside them is read."""
    pieces = re.split(r"(`[^`]+`)", text)
    out = []
    for piece in pieces:
        if piece.startswith("`") and piece.endswith("`") and len(piece) > 1:
            code = piece[1:-1].replace(chr(92) + '|', '|')
            shown = highlight_ssql(code) if re.search("[\u0900-\u097F]", code) else html.escape(code)
            out.append(f"<code>{shown}</code>")
            continue
        s = html.escape(piece.replace("\\|", "|"), quote=False)
        s = re.sub(r"&lt;(https?://[^&\s]+)&gt;", lambda m: f'<a href="{m.group(1)}">{m.group(1)}</a>', s)
        s = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)",
                   lambda m: f'<a href="{html.escape(absolute_link(m.group(2), doc_dir))}">{m.group(1)}</a>', s)
        s = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", s)
        s = re.sub(r"(?<![*\w])\*([^*\s][^*]*)\*(?![*\w])", r"<em>\1</em>", s)
        out.append(s)
    return "".join(out)


def table_cells(line: str) -> list[str]:
    line = line.strip().replace("\\|", "\x00")
    return [c.strip().replace("\x00", "\\|") for c in line.strip("|").split("|")]


def render(markdown: str, doc_dir: str) -> tuple[str, list[tuple[str, str]]]:
    """The body HTML, and the contents: each `##` heading's id and text."""
    lines = markdown.splitlines()
    out: list[str] = []
    contents: list[tuple[str, str]] = []
    i = 0
    para: list[str] = []

    def flush_para():
        if para:
            out.append(f"<p>{inline(' '.join(para), doc_dir)}</p>")
            para.clear()

    while i < len(lines):
        line = lines[i]
        stripped = line.strip()
        if stripped.startswith("```"):
            flush_para()
            lang = stripped[3:].strip()
            j = i + 1
            while lines[j].strip() != "```":
                j += 1
            code = "\n".join(lines[i + 1:j])
            i = j + 1
            if lang == "ssql":
                first = code.strip().splitlines()[0].strip() if code.strip() else ""
                target = "PostgreSQL" if first == "// PostgreSQL only" else "SQLite"
                k = i
                while k < len(lines) and not lines[k].strip():
                    k += 1
                sql = None
                if k < len(lines) and lines[k].strip() == "```sql":
                    m = k + 1
                    while lines[m].strip() != "```":
                        m += 1
                    sql = "\n".join(lines[k + 1:m])
                    i = m + 1
                out.append('<figure class="example">')
                out.append(f'<div class="pane ssql"><span class="label">SSQL</span>'
                           f'<pre lang="sa"><code>{highlight_ssql(code)}</code></pre></div>')
                if sql is not None:
                    out.append(f'<div class="pane sql"><span class="label">{target}</span>'
                               f'<pre><code>{highlight_sql(sql)}</code></pre></div>')
                out.append("</figure>")
            else:
                out.append(f'<pre class="{html.escape(lang)}"><code>{html.escape(code)}</code></pre>')
            continue
        heading = re.match(r"^(#{1,4})\s+(.*)$", line)
        if heading:
            flush_para()
            level, text = len(heading.group(1)), heading.group(2).strip()
            ident = slug(text)
            if level == 2:
                contents.append((ident, text))
            out.append(f'<h{level} id="{ident}">{inline(text, doc_dir)}</h{level}>')
            i += 1
            continue
        if stripped.startswith("|"):
            flush_para()
            rows = []
            while i < len(lines) and lines[i].strip().startswith("|"):
                rows.append(lines[i])
                i += 1
            head = table_cells(rows[0])
            body = [table_cells(r) for r in rows[2:]]
            out.append('<div class="table-wrap"><table>')
            out.append("<thead><tr>" + "".join(f"<th>{inline(c, doc_dir)}</th>" for c in head) + "</tr></thead>")
            out.append("<tbody>")
            for r in body:
                out.append("<tr>" + "".join(f"<td>{inline(c, doc_dir)}</td>" for c in r) + "</tr>")
            out.append("</tbody></table></div>")
            continue
        if re.match(r"^[-*]\s+", stripped):
            flush_para()
            out.append("<ul>")
            while i < len(lines) and re.match(r"^[-*]\s+", lines[i].strip()):
                out.append(f"<li>{inline(re.sub(r'^[-*]\s+', '', lines[i].strip()), doc_dir)}</li>")
                i += 1
            out.append("</ul>")
            continue
        if not stripped:
            flush_para()
        else:
            para.append(stripped)
        i += 1
    flush_para()
    return "\n".join(out), contents


STYLE = """
.ref-layout { display: grid; grid-template-columns: 15rem minmax(0, 1fr); max-inline-size: 78rem; margin: 0 auto; }
nav.contents { position: sticky; inset-block-start: 4.5rem; align-self: start; max-block-size: calc(100vh - 4.5rem);
  overflow: auto; padding: 1.5rem 1rem; font-size: .9rem; border-inline-end: 1px solid var(--border-subtle); }
nav.contents ol { list-style: none; padding: 0; margin: 0; }
nav.contents a { color: var(--text-secondary); text-decoration: none; display: block; padding: .15rem 0; }
nav.contents a:hover { color: var(--brand-primary); }
nav.contents a { border-inline-start: 2px solid transparent; padding-inline-start: .6rem; margin-inline-start: -.6rem; }
nav.contents a[aria-current="true"] { color: var(--brand-primary); font-weight: 600; border-inline-start-color: var(--brand-primary); }
.ref-main { padding: 1.5rem 2rem 4rem; min-inline-size: 0; }
.ref-main :is(h1, h2, h3, h4) { scroll-margin-block-start: 5rem; }
.ref-main h1 { color: var(--brand-primary); margin-block: 0 .25rem; }
.ref-main h2 { color: var(--brand-primary); border-block-end: 2px solid var(--border-subtle);
  padding-block-end: .25rem; margin-block-start: 2.5rem; }
.ref-main a { color: var(--brand-primary); }
.ref-meta { color: var(--text-secondary); font-size: .85rem; margin-block: 0 1.5rem; }
.ref-main :is(p, li, td) code { background: var(--bg-elevated); padding: .05rem .3rem; border-radius: 4px; font-size: .92em; }
.table-wrap { overflow-x: auto; }
.ref-main table { margin: 1rem 0; font-size: .92rem; }
.ref-main thead { position: static; }
.ref-main th { color: var(--text-secondary); font-weight: 600; vertical-align: top; }
.ref-main td { vertical-align: top; }
figure.example { display: grid; grid-template-columns: repeat(auto-fit, minmax(20rem, 1fr)); gap: .5rem; margin: 1rem 0; }
.pane { border-radius: 8px; padding: .5rem .8rem; overflow-x: auto; border: 1px solid var(--border-subtle); }
.pane.ssql { background: var(--bg-surface); }
.pane.sql { background: var(--bg-elevated); }
.pane pre { margin: 0; font-size: .88rem; line-height: 1.5; }
.pane.ssql pre { white-space: pre-wrap; overflow-wrap: anywhere; }
.label { display: block; font-size: .7rem; letter-spacing: .08em; text-transform: uppercase; color: var(--text-secondary); }
@media (max-width: 52rem) { .ref-layout { grid-template-columns: 1fr; }
  nav.contents { position: static; max-block-size: none; border-inline-end: 0; border-block-end: 1px solid var(--border-subtle); } }
@media print { nav.contents, .site-header { display: none; } .ref-layout { display: block; }
  figure.example, tr { break-inside: avoid; } }
"""


def site_header() -> tuple[str, str]:
    """The home page's header and font link, for the reference. Links into the
    home page's sections go to `./#…`; the compiler's status, which belongs
    to the playground, is left out; Quick Reference is the current page."""
    index = INDEX.read_text(encoding="utf-8")
    header = re.search(r"  <header class=\"site-header\">.*?</header>", index, re.S).group()
    header = re.sub(r"\s*<span id=\"runtime-status\".*?</span>", "", header, flags=re.S)
    header = header.replace('href="#top"', 'href="./"').replace('href="#', 'href="./#')
    header = header.replace('<a href="reference.html">', '<a href="reference.html" aria-current="page">')
    fonts = re.search(r'<link href="https://fonts.googleapis.com/css2[^>]*>', index).group()
    return header, fonts


def reference_html(markdown: str, version: str) -> str:
    body, contents = render(markdown, "docs/reference")
    toc = "\n".join(f'<li><a href="#{ident}">{html.escape(text)}</a></li>' for ident, text in contents)
    header, fonts = site_header()
    description = ("The whole of SSQL (संस्कृतम् SQL), the SQL query language written in Samskrutam "
                   "(Sanskrit), on one page: every form beside its SQL, with a checked example "
                   "that compiles to SQLite and PostgreSQL.")
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<meta name="color-scheme" content="light dark">
<title>SSQL Quick Reference • संस्कृतम् SQL {html.escape(version)}</title>
<meta name="description" content="{html.escape(description)}">
<meta property="og:title" content="SSQL Quick Reference">
<meta property="og:description" content="{html.escape(description)}">
<link rel="canonical" href="{SITE}reference.html">
<link rel="alternate" type="text/markdown" href="llms-full.txt" title="The quick reference as Markdown">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
{fonts}
<script src="theme.js"></script>
<link rel="stylesheet" href="styles.css">
<style>{STYLE}</style>
</head>
<body>
<a href="#reference" class="skip-link">Skip to the reference</a>
{header}
<div class="ref-layout">
<nav class="contents" aria-label="Contents"><ol>
{toc}
</ol></nav>
<main id="reference" class="ref-main">
<p class="ref-meta">Version {html.escape(version)} • <a href="llms-full.txt">this page as Markdown</a></p>
{body}
</main>
</div>
</body>
</html>
"""


def markdown_with_absolute_links(markdown: str, doc_dir: str) -> str:
    return re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)",
                  lambda m: f"[{m.group(1)}]({absolute_link(m.group(2), doc_dir)})", markdown)


def llms_txt(version: str) -> str:
    return f"""# SSQL (संस्कृतम् SQL)

> SSQL is a relational query language whose every statement is a Samskrutam
> (Sanskrit) sentence, written in Devanāgarī. Cases, gender and number carry the
> meaning: the table is in the ablative ("from the books"), the filter in the
> instrumental ("by the rule that …"), and the verb agrees in number with
> what is fetched. The compiler checks that grammar and writes SQL for SQLite
> and PostgreSQL. Version {version}.

Start with the quick reference: every form of the language beside its SQL
counterpart, with a complete example for each, all compiled and run on one
sample database. The full text is in llms-full.txt.

## Writing SSQL for someone

- Copy forms from the quick reference. Each one there is compiled and run.
- Use real names. Every table and attribute is a Samskrutam noun for what it
  holds, declared with a stem, gender and number, and the sentence's grammar
  follows from those. Write examples with the University Bookstore's names
  (listed in the reference's "Names" section), or with the names in the
  user's `schema.सं`.
- A new name follows the constitution's first two rules (native script,
  native words):
  - a Samskrutam word in Devanāgarī, in a sense Samskrutam gives it. Modern
    senses are welcome; borrowed words, transliterations of English words
    and calques are kept out;
  - one word: a compound is joined by sandhi, with no hyphen, underscore or
    space;
  - no numerals anywhere in it, Devanāgarī or Latin: `स्तम्भः१` is wrong.
    Write a number in a name as a word: `द्वितीयमूल्यम्`, the second price;
  - a word for what the data holds. The words for the parts of a database
    aren't names: `पटलम्`, `स्तम्भः`, `पङ्क्तिः`.
- To translate SQL that uses stand-in names (`table_name`, `col1`, `col2`),
  first choose bookstore names that fit the example: `col1 = 'value'` is a
  text attribute such as `भाषा`, and `SUM(col)` a number such as `मूल्यम्`.
- A table read from is plural, in the ablative (`पुस्तकेभ्यः`). The verb
  agrees with the number of things fetched (`आह्रियताम्`, `आह्रियेताम्`,
  `आह्रियन्ताम्`). Every item of a list takes `च`, the last one too.
- Say whether each example was compiled. The playground compiles in the
  browser.

## Docs

- [Quick reference, full text]({SITE}llms-full.txt): the whole language as Markdown, then the constitution
- [Quick reference, web page]({SITE}reference.html): the same reference as one static page
- [Constitution]({REPO}/blob/{BRANCH}/docs/reference/constitution.md): the design principles of the language
- [SSQL for SQL developers]({REPO}/tree/{BRANCH}/docs/tutorials/ssql-for-sql-developers): a tutorial in chapters

## Examples

- [Example projects]({REPO}/tree/{BRANCH}/examples): schemas (`schema.सं`) and queries (`SAMSQL/*.सं`) for each sample database
- [University Bookstore schema]({REPO}/blob/{BRANCH}/examples/university_bookstore/SAMSQL/schema.सं): the database every quick-reference example runs on

## Optional

- [Playground]({SITE}): compile and run SSQL in the browser
- [Source]({REPO}): the compiler, the language server and the editor extension
"""


def llms_full_txt(reference_md: str, constitution_md: str, version: str) -> str:
    return (
        f"<!-- SSQL {version}: the quick reference, then the constitution. -->\n\n"
        + markdown_with_absolute_links(reference_md, "docs/reference").rstrip()
        + "\n\n---\n\n"
        + markdown_with_absolute_links(constitution_md, "docs/reference").rstrip()
        + "\n"
    )


# The pages a search engine should index, from the site's root.
SITEMAP_PAGES = ["", "reference.html", "llms.txt", "llms-full.txt"]


def page_file(page: str) -> str:
    """The file in website/ that serves a sitemap page."""
    return page or "index.html"


def page_digest(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]


def sitemap_xml(website_dir: Path, today: str | None = None) -> str:
    """The sitemap, each page dated by the day its content last changed.

    The sitemap keeps a digest of each page in a comment at its top. A page
    whose digest still matches keeps its date; a changed page, or a new one,
    takes today's date. Building twice gives the same sitemap, so the build
    check holds on any checkout."""
    path = website_dir / "sitemap.xml"
    previous = path.read_text(encoding="utf-8") if path.exists() else ""
    dates = dict(re.findall(r"<loc>([^<]+)</loc>\s*<lastmod>([^<]+)</lastmod>", previous))
    digests = dict(re.findall(r"^\s+(\S+) ([0-9a-f]{16})$", previous, flags=re.M))
    today = today or date.today().isoformat()
    lines, urls = [], []
    for page in SITEMAP_PAGES:
        name = page_file(page)
        digest = page_digest((website_dir / name).read_text(encoding="utf-8"))
        lastmod = dates.get(SITE + page) if digests.get(name) == digest else None
        lines.append(f"     {name} {digest}\n")
        urls.append(f"  <url>\n    <loc>{SITE}{page}</loc>\n    <lastmod>{lastmod or today}</lastmod>\n  </url>\n")
    return ('<?xml version="1.0" encoding="UTF-8"?>\n'
            "<!-- Each page's date is the day its content last changed; these digests\n"
            "     tell website/reference_page.py whether it has changed since.\n"
            f"{''.join(lines)}-->\n"
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
            f"{''.join(urls)}</urlset>\n")


def robots_txt() -> str:
    # Crawlers read robots.txt at a host's root; this one, under /SSQL/,
    # names the sitemap for any tool that looks here. The sitemap itself
    # is submitted in Search Console.
    return f"User-agent: *\nAllow: /\n\nSitemap: {SITE}sitemap.xml\n"


def build(repo_root: Path, website_dir: Path, version: str) -> list[Path]:
    reference_md = (repo_root / "docs" / "reference" / "quick-reference.md").read_text(encoding="utf-8")
    constitution_md = (repo_root / "docs" / "reference" / "constitution.md").read_text(encoding="utf-8")
    written = []

    def write(name: str, text: str) -> None:
        path = website_dir / name
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8")
        written.append(path)

    write("reference.html", reference_html(reference_md, version))
    write("llms.txt", llms_txt(version))
    write("llms-full.txt", llms_full_txt(reference_md, constitution_md, version))
    write("robots.txt", robots_txt())
    # Last, so it dates the pages as just written.
    write("sitemap.xml", sitemap_xml(website_dir))
    return written
