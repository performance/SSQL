#!/usr/bin/env python3
r"""Bring the VS Code grammar's word lists in step with the compiler's own
vocabulary (`ssql_compiler vocabulary`).

Each highlighting category keeps only words SSQL has; every vocabulary word
no category lists is highlighted by one catch-all pattern, so nothing the
language has goes unhighlighted. A frame bound written as one word
(`वर्तमानपङ्क्तिपर्यन्तम्`) stays, since the lexer reads it as two SSQL words.
`tests/vocabulary_test.rs` fails when the grammar and the vocabulary differ.

Each word is also highlighted in its anusvāra spellings, which the compiler
reads the same (internal issue 0002): `सञ्ज्ञा` also as `सं` + `ज्ञा`. In the
grammar the anusvāra is written `\x{0902}`, so the file itself keeps the
standard spelling.

Usage: uv run python3 scripts/sync_editor_vocabulary.py
"""

from __future__ import annotations

import json
import re
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
COMPILER = REPO / "target" / "release" / "ssql_compiler"
GRAMMAR = REPO / "editors" / "vscode" / "syntaxes" / "ssql.tmLanguage.json"
BOUNDED = re.compile(r"^(\(\?:\^\|\(\?<=\[\\s\(\),।\]\)\)\()(.*)(\)\(\?=\[\\s\(\),।\]\|\$\))$")
PREFIX = "(?:^|(?<=[\\s(),।]))("
SUFFIX = ")(?=[\\s(),।]|$)"


def vocabulary() -> list[str]:
    out = subprocess.run([str(COMPILER), "vocabulary"], capture_output=True, text=True, check=True)
    return json.loads(out.stdout)


def is_word(word: str, vocab: set[str]) -> bool:
    return word in vocab or (word.endswith("पर्यन्तम्") and word[: -len("पर्यन्तम्")] in vocab)


VIRAMA = "\u094D"
ANUSVARA_ESCAPE = "\\x{0902}"
NASAL_CLASSES = {"ङ": "कखगघङ", "ञ": "चछजझञ", "ण": "टठडढण", "न": "तथदधन", "म": "पफबभम"}


def is_letter(c: str) -> bool:
    return "\u0900" <= c <= "\u097F" and not "\u0964" <= c <= "\u096F"


def spelling_variants(word: str) -> list[str]:
    """The other spellings of `word` the lexer reads as `word`: any class
    nasal before a stop of its class, and a final म्, written as an anusvāra
    (escaped). The inverse of `lexicon::standard_spelling`."""
    places = []
    for i, c in enumerate(word[:-1]):
        if word[i + 1] != VIRAMA:
            continue
        after = word[i + 2] if i + 2 < len(word) else None
        if c in NASAL_CLASSES and after is not None and after in NASAL_CLASSES[c]:
            places.append(i)
        elif c == "म" and (after is None or not is_letter(after)):
            places.append(i)
    variants = []
    for mask in range(1, 1 << len(places)):
        out, last = [], 0
        for bit, i in enumerate(places):
            if mask >> bit & 1:
                out.append(word[last:i])
                out.append(ANUSVARA_ESCAPE)
                last = i + 2
        out.append(word[last:])
        variants.append("".join(out))
    return variants


def alternation(words: list[str]) -> str:
    # Longest first, so no alternative is shadowed by a prefix of itself.
    words = set(words)
    words |= {v for w in words for v in spelling_variants(w)}
    return PREFIX + "|".join(sorted(words, key=lambda w: (-len(w), w))) + SUFFIX


def main() -> int:
    vocab = set(vocabulary())
    grammar = json.loads(GRAMMAR.read_text(encoding="utf-8"))
    listed: set[str] = set()
    def filtered(pattern: dict) -> dict | None:
        """The pattern with only SSQL words, or None if none are left;
        patterns that are not word lists pass through unchanged."""
        m = BOUNDED.match(pattern.get("match", ""))
        if not m:
            return pattern
        if pattern.get("name") == "keyword.other.ssql":
            return None  # the catch-all is rebuilt below
        words = [w for w in m.group(2).split("|") if ANUSVARA_ESCAPE not in w and is_word(w, vocab)]
        if not words:
            return None
        listed.update(words)
        return {**pattern, "match": alternation(words)}

    for name, rule in list(grammar["repository"].items()):
        if "patterns" in rule:
            rule["patterns"] = [p for p in map(filtered, rule["patterns"]) if p is not None]
            empty = not rule["patterns"]
        else:
            new = filtered(rule)
            empty = new is None
            if new is not None:
                grammar["repository"][name] = new
        if empty:
            del grammar["repository"][name]
            grammar["patterns"] = [p for p in grammar["patterns"] if p.get("include") != f"#{name}"]
    rest = sorted(vocab - listed)
    if rest:
        grammar["repository"]["keywords"]["patterns"].append({"name": "keyword.other.ssql", "match": alternation(rest)})
    GRAMMAR.write_text(json.dumps(grammar, ensure_ascii=False, indent=4) + "\n", encoding="utf-8")
    print(f"{len(listed)} words in categories, {len(rest)} in the catch-all")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
