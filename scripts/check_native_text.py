"""Fail if the project's own text teaches a form SSQL rejects.

Two rules, over every tracked file:

1. Retired words. Some words were chosen once and later rejected, for
   example a calque of an English term. A variable name, a label or a
   fallback that still says the word puts it back into the documents, the
   site and the paper.

   Words that the compiler must also reject belong in src/lexicon.json
   instead (tests/lexicon_ratchet_test.rs keeps those out of the text). A
   word goes here when only the project must avoid it, and a user may still
   use it as a name, or before a release that may reject it.

2. Hyphenated Sanskrit. A compound is one word (पटलनिरूपणम्, समूहाधारः).
   A hyphen between two Devanagari letters shows a form that is an error in
   SSQL source, and a reader who copies it gets that error. Digits
   (`२०२५-०१-१५`) and regex ranges (`[ऀ-ॿ]`) are not words and are allowed.

Generated artifacts (the WebAssembly bundle, the site data, the downloads)
are skipped: they are built from the sources checked here. A user may still
use a retired word as a name in their own schema; this check is about the
project's text, not about what the compiler accepts.

Run: uv run python3 scripts/check_native_text.py
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# word -> why it was retired, and what to write instead
RETIRED = {
    "स्तम्भ": (
        "'pillar', a calque of the English 'column'. SSQL has no noun for a "
        "column: name the attribute itself (पुस्तकस्य शीर्षकम्). In Sanskrit "
        "prose count the words (एकम् पदम्, पदसङ्ख्या); in English write 'column'."
    ),
    "भुगतान": "Hindi for 'payment', not Sanskrit: write शोधनम्.",
}

# A Devanagari letter or sign (not a digit) on both sides of a hyphen, not
# inside a regex character class.
LETTER = r"[ऀ-ॣ॰-ॿ]"
HYPHENATED = re.compile(rf"(?<!\[){LETTER}+-{LETTER}+")

# Built from the sources, or history that quotes the old forms on purpose.
SKIP_PREFIXES = (
    "website/pkg/",
    "website/data/",
    "website/downloads/",
    "CHANGELOG.md",
    "scripts/check_native_text.py",
    "src/linter.rs",  # LINT-006 warns against these words, so it names them
)


# The reference warns against a retired word by quoting it, e.g. "`स्तम्भः१`
# for `col1` is wrong", because that is the word an AI reaches for first. In
# these files a retired word may stand inside inline code (`…` or
# <code>…</code>); anywhere else it is still an error, and an SSQL example
# that used it would not compile against the bookstore.
QUOTED_AS_WARNING = (
    "docs/reference/quick-reference.md",
    "website/reference_page.py",
    "website/reference.html",
    "website/llms.txt",
    "website/llms-full.txt",
)
INLINE_CODE = re.compile(r"`[^`]*`|<code>.*?</code>")


def tracked_files():
    out = subprocess.run(
        ["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True
    ).stdout
    return [p for p in out.decode().split("\0") if p]


def main():
    found = 0
    retired_seen = set()
    for rel in tracked_files():
        if rel.startswith(SKIP_PREFIXES):
            continue
        try:
            text = (ROOT / rel).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue
        for number, line in enumerate(text.splitlines(), 1):
            prose = INLINE_CODE.sub("", line) if rel in QUOTED_AS_WARNING else line
            for word in RETIRED:
                if word in prose:
                    found += 1
                    retired_seen.add(word)
                    print(f"{rel}:{number}: `{word}` is retired: {line.strip()[:120]}")
            for match in HYPHENATED.finditer(line):
                found += 1
                joined = match.group(0).replace("-", "")
                print(
                    f"{rel}:{number}: `{match.group(0)}` is hyphenated: write the "
                    f"compound as one word, with its sandhi (e.g. `{joined}`)"
                )
    if found:
        print()
        for word in retired_seen:
            print(f"`{word}`: {RETIRED[word]}")
        print(f"\n{found} problem(s).")
        return 1
    print("No retired words and no hyphenated Sanskrit.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
