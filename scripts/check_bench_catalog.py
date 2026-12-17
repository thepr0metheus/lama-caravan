#!/usr/bin/env python3
"""Guard: the benchmarks page's catalogue is one table, and its words exist in every language.

The catalogue lives in ONE Rust table (rust/crates/admin/src/benchmarks/benches.rs, read by
catalog.rs); the explanations and anchors live in the shared dictionary under the keys the table
names. A benchmark added to the table without its words in all six dictionaries would render its
own key as the explanation — the defect check_i18n_calls.py catches for t() calls, but the
catalogue's keys are DATA, not calls, so that guard never sees them. This one reads both sides.

What fails:
- a key twice in the table, or a row whose group/source the catalogue does not name;
- a row that shows no kind of work, a kind twice, or a kind the catalogue's KINDS does not name
  (issue #331: under every benchmark the page says in plain words what work it shows);
- a row with no snapshot, no unit, or a url that is not https;
- a desc/anchors/group/kind/source word missing from ANY of the six dictionaries;
- a group with no benchmark, or one of the issue's named keys gone;
- the table unreadable (then the guard is looking at nothing, and says so).

Run: python3 scripts/check_bench_catalog.py
Negative self-test: scripts/test_guards_fail.py.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BENCHES = ROOT / "rust/crates/admin/src/benchmarks/benches.rs"
CATALOG = ROOT / "rust/crates/admin/src/benchmarks/catalog.rs"
LANG_DIR = ROOT / "static/js/i18n"
LANGS = ["en", "ru", "zh", "es", "de", "ar"]

#: The keys the issue named (2026-11-12): a catalogue that loses one has lost the page's point.
REQUIRED = ["aa_coding_agent", "frontiercode", "terminal_bench", "swe_atlas_qna", "swe_bench_verified",
            "osworld", "tau_bench", "arena_elo", "livebench_overall", "aa_intelligence", "open_llm_avg"]


def rows_of(text):
    """The table's rows: each `Bench { … }` block's fields, whether it names a snapshot, and the kinds it
    shows — `None` when the row has no `shows` at all, an empty list when it names none."""
    out = []
    for block in re.findall(r"Bench \{(.*?)\}", text, re.S):
        fields = dict(re.findall(r'(\w+): "([^"]*)"', block))
        if "key" in fields:
            fields["_snapshot"] = bool(re.search(r"snapshot: (BenchCatalog::CHECKED|\")", block))
            shows = re.search(r"shows: &\[([^\]]*)\]", block)
            fields["_shows"] = re.findall(r'"([^"]+)"', shows.group(1)) if shows else None
            out.append(fields)
    return out


def named(text, const):
    """The ids a `pub const NAME: […] = [ … ]` table names by `id: "…"`."""
    block = re.search(rf"pub const {const}[^=]*= \[(.*?)\];", text, re.S)
    return re.findall(r'id: "([^"]+)"', block.group(1)) if block else []


def words_of(lang):
    """The keys one dictionary defines at the top level."""
    text = (LANG_DIR / f"{lang}.js").read_text(encoding="utf-8")
    return set(re.findall(r"^  ([A-Za-z]\w*):", text, re.M))


def problems():
    found = []
    if not BENCHES.exists() or not CATALOG.exists():
        return ["the catalogue's files are not where the guard reads them"]
    rows = rows_of(BENCHES.read_text(encoding="utf-8"))
    if len(rows) < 20:
        return [f"the table parsed to only {len(rows)} rows — the guard is looking at nothing"]
    catalog = CATALOG.read_text(encoding="utf-8")
    groups = named(catalog, "GROUPS")
    sources = named(catalog, "SOURCES")
    kinds = named(catalog, "KINDS")
    if not groups or not sources or not kinds:
        return ["the catalogue's GROUPS, KINDS or SOURCES did not parse"]
    dictionaries = {lang: words_of(lang) for lang in LANGS}
    seen = set()
    for row in rows:
        key = row["key"]
        if key in seen:
            found.append(f"{key}: twice in the table")
        seen.add(key)
        if row.get("group") not in groups:
            found.append(f"{key}: group {row.get('group')!r} the catalogue does not name")
        if row.get("source") not in sources:
            found.append(f"{key}: source {row.get('source')!r} the catalogue does not name")
        if not row.get("_snapshot"):
            found.append(f"{key}: no snapshot")
        if not row.get("unit"):
            found.append(f"{key}: no unit")
        if not row.get("url", "").startswith("https://"):
            found.append(f"{key}: url is not https")
        shows = row.get("_shows")
        if not shows:
            found.append(f"{key}: shows no kind of work")
        for place, kind in enumerate(shows or []):
            if kind not in kinds:
                found.append(f"{key}: shows kind {kind!r} the catalogue does not name")
            if kind in shows[:place]:
                found.append(f"{key}: shows kind {kind!r} twice")
        for field in ("desc_key", "anchors_key"):
            word = row.get(field, "")
            if not word:
                found.append(f"{key}: no {field}")
                continue
            for lang in LANGS:
                if word not in dictionaries[lang]:
                    found.append(f"{key}: {word} missing from {lang}.js")
    for group in groups:
        if not any(row.get("group") == group for row in rows):
            found.append(f"group {group}: no benchmark stands in it")
    for key in REQUIRED:
        if key not in seen:
            found.append(f"{key}: the issue named it, and the table has lost it")
    # The group, kind and source words are data too: every one of them in every language.
    for const, field in (("GROUPS", "label_key"), ("GROUPS", "desc_key"), ("KINDS", "label_key"), ("KINDS", "desc_key"),
                         ("SOURCES", "desc_key")):
        block = re.search(rf"pub const {const}[^=]*= \[(.*?)\];", catalog, re.S)
        for word in re.findall(rf'{field}: "([^"]+)"', block.group(1) if block else ""):
            for lang in LANGS:
                if word not in dictionaries[lang]:
                    found.append(f"{const}: {word} missing from {lang}.js")
    return found


def main():
    found = problems()
    if found:
        print(f"bench catalogue: FAILED ({len(found)})")
        for problem in found[:30]:
            print(f"  - {problem}")
        return 1
    rows = rows_of(BENCHES.read_text(encoding="utf-8"))
    print(f"bench catalogue OK: {len(rows)} benchmarks, every word in {len(LANGS)} languages")
    return 0


if __name__ == "__main__":
    sys.exit(main())
