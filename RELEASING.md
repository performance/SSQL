# Versions and releases

SSQL ships as several artifacts: the compiler (`ssql_compiler`), the
language server (`ssql-lsp`), the Python package (`ssql`), the WebAssembly
bundle (`ssql-wasm`), the VS Code extension and the website playground. They
all carry one grammar, so they all carry **one version number**.
`scripts/bump_version.py --check` fails if any of them disagree, and CI runs
that check.

## What a release is

A release is a push to `research_preview`, the public branch, that changes
anything a user downloads or runs, i.e. any of the artifacts above. A change
that touches only documentation or website text is not a release and keeps the
version.

**Never publish changed artifacts under a version that was already
published.** Someone who has `0.2.1` must be able to trust that `0.2.1` is
what they have. This rule was broken once: the INSERT/OFFSET/parameter
changes of 2026-12-08 first went out as a rebuilt `0.2.1`. `0.3.0` corrects
that.

## Which number to raise

Versions are `MAJOR.MINOR.PATCH`. While SSQL is a research preview, MAJOR
stays `0`, and MINOR plays the part MAJOR plays after 1.0.

Raise **MINOR** (and reset PATCH: `0.2.1` → `0.3.0`) when a user may have to
change something:

- source that compiled before is now rejected, e.g. a form is removed, a rule
  is made strict, or a word becomes reserved;
- source that compiled before now compiles to SQL that behaves differently;
- the contract of the generated SQL changes, e.g. how placeholders are
  numbered or in what order values are bound;
- a public interface changes incompatibly: a CLI flag, the Python API
  (`Compiler`, `CompilationResult`) or the WASM exports;
- the way the lexer reads every word changes (its spelling or character
  rules), even when it only accepts more. Such a change reaches every
  source, so it is not one new form. Example: 0.4.0 reads an anusvāra as
  the standard spelling's nasal.

Raise **PATCH** (`0.3.0` → `0.3.1`) for everything else that changes an
artifact:

- a bug fix after which source that should have compiled now does, e.g. a
  name that was wrongly rejected;
- a wrong translation fixed, i.e. a miscompile. In the changelog, say what
  the old SQL did, because a user may have relied on it;
- new forms or features that leave all existing source as it was;
- clearer messages, speed, and dependency updates.

If a release has both kinds of change, the MINOR rule wins.

**1.0.0** marks the point where the grammar is declared stable. That is the
project owner's decision, not something a release reaches by itself. After
1.0, the usual rules apply: MAJOR for breaking changes, MINOR for additions,
PATCH for fixes.

## How to release

1. Make sure `main` has everything that is to go out, and that it is green:
   - `cargo test --release -p ssql_compiler -p ssql-lsp`;
   - `cargo test --release` in `website/ssql-wasm`;
   - `cargo audit`, and `cargo audit --file website/ssql-wasm/Cargo.lock`
     (the WebAssembly crate has its own lockfile);
   - `uv run verify_all.py --dialect all`;
   - `uv run pytest`;
   - `uv run python3 scripts/check_frontend_parity.py`;
   - `uv run python3 scripts/check_native_text.py`.
   Use `--no-fail-fast` with the first: without it, cargo stops at the
   first failing test binary and the tests after it do not run.
2. Read what the messages say: `git diff <previous tag> --
   tests/messages/catalog.md` shows every message that changed since the
   last release. A changed message goes in the changelog under
   **Changed**; one that got worse is fixed before the release.
3. Decide the number with the rules above.
4. `uv run python3 scripts/bump_version.py X.Y.Z`. It sets every place and
   refreshes the lockfiles.
5. Add the release to `CHANGELOG.md`:
   - under **Breaking**, say what to change and give a before/after example
     for each item;
   - then **Fixed**, **Added** and **Changed**.
6. Rebuild the artifacts: `uv run python3 website/build_site.py`. Delete the
   previous version's files from `website/downloads/`, so that the download
   list offers only the release.
7. Run step 1 again on the result, and commit.
8. Publish:
   - put `main`'s tree onto `research_preview` as one commit;
   - tag that commit `vX.Y.Z`;
   - push the branch and the tag;
   - watch CI and the Pages deploy until both finish.
9. Check the public downloads:
   - install the wheel from
     `https://performance.github.io/SSQL/downloads/` into a fresh
     environment;
   - compile one query with it;
   - confirm that the website badge shows the new version.
10. Search engines: the Pages deploy sends the pages the push changed to
    IndexNow (Bing and the engines that share it); its step
    "Announce changed pages (IndexNow)" says what it sent. For Google,
    request indexing of the changed pages in Search Console. A new page is
    added to `SITEMAP_PAGES` in `website/reference_page.py`, so the sitemap
    and IndexNow both list it.

## Before 0.3.0

`0.2.1` was the first public research preview (2026-11-05). Releases before
it were not published.
