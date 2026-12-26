#!/usr/bin/env python3
"""Guard: the 34 system alias roles stay one list across contract, Rust, translations, and code (issue #648 step 3, plan #627 step B12).

Holds four things equal:
  1. contract/alias_roles.json and rules::AliasRole (rust/crates/rules/src/alias_roles.rs) name the exact same 34 role IDs in the same
     order, with valid templates (`boolean`, `text`, `list`, `number`).
  2. Numeric outer bounds of `experts-in-ram-gib` and `cache-ram` in contract/alias_roles.json equal ExpertBudget::LEAST_GIB..=MOST_GIB
     (rust/crates/rules/src/basalt_memory.rs) and -1..=CacheRam::MOST_MIB (rust/crates/rules/src/cell_config.rs).
  3. Every role has `aliasRoles.<id>.name` and `aliasRoles.<id>.does` in every UI language of static/js/i18n-data.js.
  4. Outside the role classes (rust/crates/rules/src/alias_roles.rs, rust/crates/admin/src/domain/aliases/, static/js/alias-roles.js),
     no working Rust or JS code names a role ID as a string literal except unrelated words in HOMONYMS, which fails when an entry stops
     matching. The direct lookups of before #650 melted in its steps B13 (the controller) and F5 (the page): none is excused now.

Negative self-test: scripts/test_guards_fail.py (--only check_alias_roles).
Run: python3 scripts/check_alias_roles.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402

CONTRACT = ROOT / "contract" / "alias_roles.json"
ENUM_RS = ROOT / "rust" / "crates" / "rules" / "src" / "alias_roles.rs"
BASALT_RS = ROOT / "rust" / "crates" / "rules" / "src" / "basalt_memory.rs"
CELL_CFG_RS = ROOT / "rust" / "crates" / "rules" / "src" / "cell_config.rs"
LANGS_JS = ROOT / "static" / "js" / "i18n-data.js"
I18N_DIR = ROOT / "static" / "js" / "i18n"

ROLE_HOMES = (
    "rust/crates/rules/src/alias_roles.rs",
    "rust/crates/admin/src/domain/aliases/",
    "static/js/alias-roles.js",
)

# Unrelated words that happen to share spelling with a role ID (not alias or meaning lookups).
HOMONYMS = {
    "rust/crates/admin/src/fleet/machine_measure.rs": {"threads"},  # disk speed measurement JSON field name
    "rust/crates/admin/src/monitoring/machine.rs": {"loop"},        # Linux /dev/loop* block device prefix
    "rust/crates/admin/src/nominations/judging/names.rs": {"loop"},  # a word models' names are made of, cut out of an answer (#779)
    "static/js/machine-models.js": {"context"},                     # table column id
    "static/js/settings-line.js": {"batch"},                        # short display word of the Settings line
    "static/js/settings-set-tiles.js": {"batch"},                   # the same short word on the tile of a set (#752)
    "static/js/card-rows.js": {"context"},                          # id of the window's fact in the row of the Power step (#676)
}


def rust_const_int(path: Path, name: str) -> int:
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*u32\s*=\s*([0-9_]+)\s*;", path.read_text(encoding="utf-8"))
    if not m:
        raise ValueError(f"{path.relative_to(ROOT)}: const {name} not found")
    return int(m.group(1).replace("_", ""))


def check_contract_and_enum(problems: list[str]) -> list[str]:
    if not CONTRACT.exists():
        problems.append("contract/alias_roles.json is missing")
        return []
    doc = json.loads(CONTRACT.read_text(encoding="utf-8"))
    rows = doc.get("roles")
    if not isinstance(rows, list) or not rows:
        problems.append("contract/alias_roles.json: `roles` must be a non-empty list")
        return []
    table_ids = []
    by_id = {}
    for idx, row in enumerate(rows):
        rid = row.get("id")
        if not isinstance(rid, str) or not rid:
            problems.append(f"contract/alias_roles.json[{idx}]: missing string `id`")
            continue
        if rid in by_id:
            problems.append(f"contract/alias_roles.json: duplicate role `{rid}`")
        by_id[rid] = row
        table_ids.append(rid)
        if not isinstance(row.get("ready"), str) or not row["ready"]:
            problems.append(f"contract/alias_roles.json[{rid}]: missing `ready` key")
        tmpl = row.get("template") or {}
        kind = tmpl.get("type")
        if kind not in ("boolean", "text", "list", "number"):
            problems.append(f"contract/alias_roles.json[{rid}]: unknown template type {kind!r}")
        elif kind == "number":
            if not isinstance(tmpl.get("integer"), bool) or "min" not in tmpl or "max" not in tmpl:
                problems.append(f"contract/alias_roles.json[{rid}]: number template needs `integer`, `min`, and `max`")

    if not ENUM_RS.exists():
        problems.append("rust/crates/rules/src/alias_roles.rs is missing")
        return table_ids
    rs_text = ENUM_RS.read_text(encoding="utf-8")
    m = re.search(r"pub const fn id\(self\)\s*->\s*&'static str\s*\{\s*match self\s*\{(.*?)\}\s*\}", rs_text, re.S)
    if not m:
        problems.append("alias_roles.rs: could not read `AliasRole::id` match arms")
        return table_ids
    enum_ids = re.findall(r'=>\s*"([^"]+)"', m.group(1))
    if enum_ids != table_ids:
        problems.append(
            f"contract/alias_roles.json ({len(table_ids)}) != AliasRole::id arms ({len(enum_ids)}): "
            f"only in table={sorted(set(table_ids) - set(enum_ids))}, only in enum={sorted(set(enum_ids) - set(table_ids))}"
        )

    # Bounds held equal to code constants.
    try:
        least_gib = rust_const_int(BASALT_RS, "LEAST_GIB")
        most_gib = rust_const_int(BASALT_RS, "MOST_GIB")
        most_mib = rust_const_int(CELL_CFG_RS, "MOST_MIB")
        gib_t = by_id.get("experts-in-ram-gib", {}).get("template", {})
        if (gib_t.get("min"), gib_t.get("max")) != (least_gib, most_gib):
            problems.append(
                f"experts-in-ram-gib bounds {(gib_t.get('min'), gib_t.get('max'))} != ExpertBudget {(least_gib, most_gib)}"
            )
        cache_t = by_id.get("cache-ram", {}).get("template", {})
        if (cache_t.get("min"), cache_t.get("max")) != (-1, most_mib):
            problems.append(f"cache-ram bounds {(cache_t.get('min'), cache_t.get('max'))} != (-1, CacheRam::MOST_MIB={most_mib})")
    except ValueError as exc:
        problems.append(str(exc))
    return table_ids


def check_i18n(role_ids: list[str], problems: list[str]) -> None:
    langs = re.findall(r'code:\s*"(\w+)"', LANGS_JS.read_text(encoding="utf-8"))
    if not langs:
        problems.append("static/js/i18n-data.js: no languages found")
        return
    key_re = re.compile(r'^\s{2}"(aliasRoles\.[^"]+)":\s*"(?:[^"\\]|\\.)*",?\s*$', re.M)
    for code in langs:
        path = I18N_DIR / f"{code}.js"
        defined = set(key_re.findall(path.read_text(encoding="utf-8")))
        for rid in role_ids:
            for suffix in ("name", "does"):
                want = f"aliasRoles.{rid}.{suffix}"
                if want not in defined:
                    problems.append(f"static/js/i18n/{code}.js: missing `{want}`")


def strip_js_comments(text: str) -> str:
    # Keep string literals intact while stripping // and /* ... */ comments.
    token_re = re.compile(r'("(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)*\'|`(?:[^`\\]|\\.)*`|//[^\n]*|/\*.*?\*/)', re.S)
    return token_re.sub(lambda m: "" if m.group(0).startswith(("//", "/*")) else m.group(0), text)


def check_direct_literals(role_ids: list[str], problems: list[str]) -> int:
    if not role_ids:
        return 0
    pat = re.compile(r'"(' + "|".join(re.escape(r) for r in sorted(role_ids, key=len, reverse=True)) + r')"')
    seen_files: dict[str, set[str]] = {}
    scanned = 0
    for crate in ("rules/src", "admin/src"):
        for rel, lines in RustSource.files(crate):
            scanned += 1
            if any(rel == h or rel.startswith(h) for h in ROLE_HOMES):
                continue
            hits = set(pat.findall("\n".join(lines)))
            if hits:
                seen_files[rel] = hits
    for path in sorted((ROOT / "static" / "js").glob("*.js")):
        rel = f"static/js/{path.name}"
        scanned += 1
        if any(rel == h or rel.startswith(h) for h in ROLE_HOMES):
            continue
        hits = set(pat.findall(strip_js_comments(path.read_text(encoding="utf-8"))))
        if hits:
            seen_files[rel] = hits

    for rel, hits in sorted(seen_files.items()):
        unexpected = sorted(hits - HOMONYMS.get(rel, set()))
        if unexpected:
            problems.append(f"{rel}: names role ID(s) directly outside AliasRoles: {', '.join(unexpected)}")
    for rel, excused in sorted(HOMONYMS.items()):
        stale = sorted(excused - seen_files.get(rel, set()))
        if stale:
            problems.append(f"HOMONYMS[{rel}]: stale excuse(s) no longer present in file: {', '.join(stale)}")
    return scanned


def main() -> int:
    problems: list[str] = []
    role_ids = check_contract_and_enum(problems)
    if role_ids:
        check_i18n(role_ids, problems)
    scanned = check_direct_literals(role_ids, problems)
    if problems:
        print(f"alias roles: FAILED ({len(problems)} problem(s)):", file=sys.stderr)
        for p in problems[:30]:
            print(f"  - {p}", file=sys.stderr)
        return 1
    print(
        f"alias roles OK: {len(role_ids)} roles in contract/alias_roles.json and rules::AliasRole, "
        f"name+does in 6 languages, bounds match ExpertBudget and CacheRam, {scanned} files scanned, "
        f"no role ID named outside the role classes"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
