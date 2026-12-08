"""Set, or check, the one version every SSQL artifact carries.

    uv run python3 scripts/bump_version.py --check     # all places agree?
    uv run python3 scripts/bump_version.py 0.3.0       # set it everywhere

The compiler, language server, Python wheel, WASM bundle, VS Code extension
and website all share one grammar, so they share one version (RELEASING.md).
Setting a version rewrites each place below and refreshes the lockfiles; the
website data and downloads are rebuilt by `website/build_site.py` afterwards.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
V = r"\d+\.\d+\.\d+"

# (file, pattern with one group around the version). Each must match at least once.
PLACES = [
    ("Cargo.toml", rf'(?m)^version = "({V})"'),
    ("ssql-lsp/Cargo.toml", rf'(?m)^version = "({V})"'),
    ("ssql-lsp/Cargo.toml", rf'ssql_compiler = \{{ path = "\.\./", version = "({V})" \}}'),
    ("ssql-py/Cargo.toml", rf'(?m)^version = "({V})"'),
    ("ssql-py/Cargo.toml", rf'ssql_compiler = \{{ path = "\.\./", version = "({V})" \}}'),
    ("ssql-py/pyproject.toml", rf'(?m)^version = "({V})"'),
    ("ssql-py/README.md", rf"ssql-({V})-cp3XX"),
    ("pyproject.toml", rf'(?m)^version = "({V})"'),
    ("website/ssql-wasm/Cargo.toml", rf'(?m)^version = "({V})"'),
    ("editors/vscode/package.json", rf'(?m)^    "version": "({V})"'),
    ("editors/vscode/package-lock.json", rf'(?m)^    "version": "({V})"'),
    ("editors/vscode/package-lock.json", rf'"": \{{\s*"name": "ssql",\s*"version": "({V})"'),
    ("website/build_site.py", rf'(?m)^VERSION = "({V})"'),
    ("website/build_site.py", rf"ssql-vscode-({V})\.vsix"),
    ("website/build_site.py", rf"ssql-({V})-\*\.whl"),
    ("website/build_site.py", rf"ssql-wasm-({V})\.tar\.gz"),
    ("website/build_site.py", rf"ssql_compiler-({V})-macos"),
    ("website/build_site.py", rf"ssql-lsp-({V})-macos"),
    ("website/index.html", rf'class="badge-version">v({V})<'),
]


def found():
    """Every (file, version) occurrence, and the places that match nothing."""
    seen, missing = [], []
    for rel, pattern in PLACES:
        versions = re.findall(pattern, (ROOT / rel).read_text(encoding="utf-8"))
        if not versions:
            missing.append(f"{rel}: {pattern}")
        seen += [(rel, v) for v in versions]
    return seen, missing


def check():
    seen, missing = found()
    versions = sorted({v for _, v in seen})
    for m in missing:
        print(f"no version found in {m}")
    if len(versions) > 1:
        for rel, v in seen:
            print(f"{v}  {rel}")
        print(f"the artifacts disagree: {', '.join(versions)}")
    if missing or len(versions) != 1:
        return 1
    print(f"every artifact is {versions[0]}")
    return 0


def bump(new):
    if not re.fullmatch(V, new):
        sys.exit(f"`{new}` is not MAJOR.MINOR.PATCH")
    for rel in sorted({rel for rel, _ in PLACES}):
        path = ROOT / rel
        text = path.read_text(encoding="utf-8")
        for place, pattern in PLACES:
            if place == rel:
                text = re.sub(pattern, lambda m: m.group(0).replace(m.group(1), new), text)
        path.write_text(text, encoding="utf-8")
    # Lockfiles record the workspace crates' and the editable package's versions.
    subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=ROOT / "website/ssql-wasm", check=True)
    subprocess.run(["uv", "lock", "--offline"], cwd=ROOT, check=True)
    return check()


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        sys.exit(check())
    if len(sys.argv) == 2:
        sys.exit(bump(sys.argv[1]))
    sys.exit(__doc__)
