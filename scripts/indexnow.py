#!/usr/bin/env python3
"""Tell the IndexNow search engines (Bing and the others that share it) that
the site's pages changed, so they recrawl them.

The site lives under https://performance.github.io/SSQL/, so its key file is
there too (website/<key>.txt), and each submission names it as
`keyLocation`: IndexNow then accepts URLs under /SSQL/. The URLs are those
of website/sitemap.xml. The Pages deploy runs it after each push, with
`--changed-since <the commit before the push>`, so only the pages that
changed are sent, as IndexNow asks; when none changed, nothing is sent.
Without that option every page is sent.

Usage: python3 scripts/indexnow.py [--changed-since REV] [--dry-run]
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WEBSITE = REPO / "website"
SITE = "https://performance.github.io/SSQL/"
ENDPOINT = "https://api.indexnow.org/indexnow"


def page_file(url: str) -> str:
    """The file in website/ that serves a sitemap URL."""
    return "website/" + (url[len(SITE):] or "index.html")


def changed_pages(since: str) -> set[str] | None:
    """The files under website/ that changed since `since`, or None when
    that commit is unknown (a first push, say)."""
    if not since or set(since) == {"0"}:
        return None
    res = subprocess.run(["git", "diff", "--name-only", since, "HEAD", "--", "website/"],
                         cwd=REPO, capture_output=True, text=True)
    if res.returncode != 0:
        return None
    return set(res.stdout.split())


def main() -> int:
    keys = [p for p in WEBSITE.glob("*.txt") if re.fullmatch(r"[0-9a-f]{32}\.txt", p.name)]
    if len(keys) != 1:
        print(f"expected one IndexNow key file in website/, found {len(keys)}")
        return 1
    key_file = keys[0]
    key = key_file.read_text(encoding="utf-8").strip()
    if key != key_file.stem:
        print(f"{key_file.name} must hold its own name as the key")
        return 1
    urls = re.findall(r"<loc>([^<]+)</loc>", (WEBSITE / "sitemap.xml").read_text(encoding="utf-8"))
    if "--changed-since" in sys.argv:
        since = sys.argv[sys.argv.index("--changed-since") + 1]
        changed = changed_pages(since)
        if changed is None:
            print(f"cannot compare with {since!r}; sending every page")
        else:
            urls = [u for u in urls if page_file(u) in changed]
            if not urls:
                print("no page in the sitemap changed; nothing to send")
                return 0
    payload = {
        "host": "performance.github.io",
        "key": key,
        "keyLocation": SITE + key_file.name,
        "urlList": urls,
    }
    print(json.dumps(payload, indent=2))
    if "--dry-run" in sys.argv:
        return 0
    request = urllib.request.Request(
        ENDPOINT,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json; charset=utf-8"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            print(f"IndexNow: HTTP {response.status} for {len(urls)} URL(s)")
            return 0 if response.status in (200, 202) else 1
    except urllib.error.HTTPError as e:
        print(f"IndexNow refused the submission: HTTP {e.code} {e.read().decode(errors='replace')}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
