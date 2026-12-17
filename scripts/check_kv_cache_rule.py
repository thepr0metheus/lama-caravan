#!/usr/bin/env python3
"""The flash-attention / V-cache rule lives in one place per language, and both copies run one table.

The defect this guard is for: the rule gets a second copy in JS that never reads contract/kv_cache.json.
The copies then drift, and Apply says one thing while the program refuses another — the rule's own
history (2026-10-14: the form offered a pair the server stops at). Issue #202 extended the rule to the
draft model's V cache; a second copy would extend only itself, and the table would hold half the rule.

Three accounts:
  1. The browser's rule is defined once — static/js/kv-cache.js alone defines refusedType/refusedField
     and holds the PLAIN vocabulary; every caller imports KvCache from ./kv-cache.js.
  2. Both copies run the ONE table: rust/crates/admin/tests/contract.rs reads table("kv_cache"),
     scripts/test_js_kv_cache.py reads contract/kv_cache.json.
  3. The program's rule is defined once — rules/cell_config.rs owns refused_type/refused_field; the
     runners read it through KvCache::check, no second Rust copy of the decision.

Run: python3 scripts/check_kv_cache_rule.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RULE_JS = "kv-cache.js"
PLAIN = '["", "f32", "f16", "bf16"]'


def main():
    problems = []
    js_dir = ROOT / "static/js"
    definers, plain_holders = [], []
    for path in sorted(js_dir.glob("*.js")):
        text = path.read_text(encoding="utf-8")
        if re.search(r"static\s+(refusedType|refusedField)\s*\(", text):
            definers.append(path.name)
        if PLAIN in text:
            plain_holders.append(path.name)
        if re.search(r"KvCache\.(refusedType|refusedField)\s*\(", text) and path.name != RULE_JS:
            if not re.search(r'import\s*\{[^}]*\bKvCache\b[^}]*\}\s*from\s*"\./kv-cache\.js"', text):
                problems.append(f"{path.name} asks KvCache without importing it from ./kv-cache.js — a second home of the rule")
    if definers != [RULE_JS]:
        problems.append(f"the rule is defined in {definers}, not once in {RULE_JS}: a second copy drifts from the table")
    if plain_holders != [RULE_JS]:
        problems.append(f"the PLAIN vocabulary stands in {plain_holders}, not once in {RULE_JS}: the rule's words have a second home")

    contract = (ROOT / "rust/crates/admin/tests/contract.rs").read_text(encoding="utf-8")
    if 'table("kv_cache")' not in contract:
        problems.append("rust/crates/admin/tests/contract.rs no longer runs the kv_cache table: the program's copy is held to nothing")
    js_pin = (ROOT / "scripts/test_js_kv_cache.py").read_text(encoding="utf-8")
    if '"kv_cache.json"' not in js_pin:
        problems.append("scripts/test_js_kv_cache.py no longer reads contract/kv_cache.json: the browser's copy is held to nothing")

    rust_definers = []
    for path in sorted((ROOT / "rust/crates").rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        if re.search(r"fn\s+(refused_type|refused_field)\s*\(", text):
            rust_definers.append(str(path.relative_to(ROOT)))
    if rust_definers != ["rust/crates/rules/src/cell_config.rs"]:
        problems.append(f"the program's rule is defined in {rust_definers}, not once in rules/src/cell_config.rs")

    if problems:
        print("kv-cache rule: FAILED — the rule has a second home, or a copy runs no table")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"kv-cache rule OK: one definition per language ({RULE_JS}, rules/src/cell_config.rs), both copies run contract/kv_cache.json")
    return 0


if __name__ == "__main__":
    sys.exit(main())