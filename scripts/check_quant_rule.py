#!/usr/bin/env python3
"""The quant read off a file's name is the dictionary's rule, standing once (issue #217).

The defect this guard is for: the extraction pattern lives as its own text beside the dictionary
that names the quants, and the two drift. contract/hf_quant.json's cases carried UD- names while
the pattern knew no UD-: `…-UD-Q4_K_XL-…` and `…-Q4_K_XL-…` — different quants until a hash proves
otherwise (#178, the owner: «Хочу видеть их отдельными») — read as one label, and the operator
could not tell the two library folders apart. A THIRD copy (model-meta.js parseModelName) had
drifted further still: it read a bare Q4 the /hf rule never read. The rule now is the dictionary:
`quants` (base schemes) and `prefixes` (vendor prefixes, UD = Unsloth Dynamic); the server embeds
the file and builds its pattern from the two lists, the browser builds its own from word-for-word
mirrors this guard holds equal to the file, and parseModelName asks HfQuant.fromName.

Seven accounts:
  1. The dictionary holds the vocabulary: `quants` and `prefixes` are non-empty lists, and every
     label a case expects is one the vocabulary can say (a base, or a prefix joined to a base) —
     a case outside it would pin a label the rule is forbidden to invent.
  2. The browser's mirrors equal the dictionary word for word: QUANT_BASES == `quants`, PREFIXES'
     texts == `prefixes`, both in hf-repo-view.js.
  3. The pattern is built, not written: hf/quant.rs embeds contract/hf_quant.json and builds the
     regex from it, HubMemory asks QuantRule; hf-repo-view.js builds QUANT_IN_NAME_RE with
     new RegExp from QUANT_BASES; model-meta.js asks HfQuant.fromName.
  4. No second home of the extraction rule in the Rust or the JS: no quant-family pattern
     (IQ\\d_…, Q\\d[_-]…) and no alternation of two vocabulary labels anywhere else. Three written
     exemptions, each a different fact that happens to name quant words:
     - domain/runner/strata.rs — its pack patterns serve Strata's OWN table of measured packs
       (the GiB of experts a pack leaves in RAM, ARENA_GIB), not the label a listing shows;
     - domain/runner/strata_ds.rs — the measured six-part sets of issue #213 (the runner's
       parts_brought rule, guarded by check_listing_parts_rule.py), full file names, not labels;
     - static/js/llama-edit.js — the ternary Bonsai pair (PQ2_0/PTQ1_0) as the RUNNER's question:
       llama-server refuses it, prism names it (the server's twin is llama.rs's refusal). It tests
       the whole path, folders included, which the labeling rule never reads.
  5. The vendor prefixes stand once, in hf-repo-view.js beside the vocabulary; quant-name.js asks
     HfQuant.prefixes() and HfQuant.base(, keeping no list of its own.
  6. Both copies run the ONE table of cases: rust/crates/admin/tests/contract.rs reads
     table("hf_quant"), scripts/test_js_hf_repo_view.py reads Contract.table("hf_quant").
  7. The measured case is pinned on both sides and on the board's reading: the Rust hf tests,
     test_js_hf_repo_view.py, test_js_machine_models.py, test_js_machine_build.py and
     test_js_model_meta.py carry the UD-Q4_K_XL pair of issue #217.

Run: python3 scripts/check_quant_rule.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTRACT = "contract/hf_quant.json"
RULE_JS = "static/js/hf-repo-view.js"
RULE_RS = "rust/crates/admin/src/models/hf/quant.rs"
BROWSER_RS = "rust/crates/admin/src/models/hf.rs"
META_JS = "static/js/model-meta.js"
READING_JS = "static/js/quant-name.js"
#: The written exemptions of account 4: different facts that happen to name quant words, each with its reason.
EXEMPT = {
    "rust/crates/admin/src/domain/runner/strata.rs":
        "Strata's pack patterns serve its own table of measured packs (ARENA_GIB, the GiB of experts in RAM), not the label a listing shows",
    "rust/crates/admin/src/domain/runner/strata_ds.rs":
        "the measured six-part sets of issue #213 (parts_brought, guarded by check_listing_parts_rule.py): full file names, not labels",
    "static/js/llama-edit.js":
        "the ternary Bonsai pair as the runner's question (llama-server refuses it, prism names it; llama.rs is the server's twin): the whole path, folders included",
}
#: The family shapes a hand-written quant pattern carries, as they stand in source text.
FAMILY_NEEDLES = ["IQ\\d_", "Q\\d[_-]", "Q\\d[_\\-]"]


def sources():
    for path in sorted((ROOT / "rust/crates").rglob("*.rs")):
        yield str(path.relative_to(ROOT)), path.read_text(encoding="utf-8")
    for path in sorted((ROOT / "static/js").rglob("*.js")):
        yield str(path.relative_to(ROOT)), path.read_text(encoding="utf-8")


def js_array(text, name):
    """The words of a `const <name> = [ … ];` mirror, or None when the shape is gone."""
    found = re.search(r"const\s+" + name + r"\s*=\s*\[(.*?)\];", text, re.S)
    if not found:
        return None
    try:
        return json.loads("[" + found.group(1) + "]")
    except ValueError:
        return None


def main():
    problems = []
    table = json.loads((ROOT / CONTRACT).read_text(encoding="utf-8"))
    bases, prefixes = table.get("quants"), table.get("prefixes")
    if not isinstance(bases, list) or not bases or not all(isinstance(w, str) for w in bases):
        problems.append(f"{CONTRACT}: `quants` is not a non-empty list of words — the vocabulary is the rule, and it is gone")
        bases = []
    if not isinstance(prefixes, list) or not prefixes or not all(isinstance(w, str) for w in prefixes):
        problems.append(f"{CONTRACT}: `prefixes` is not a non-empty list of words — the UD- variants have no home")
        prefixes = []
    labels = set(bases) | {f"{p}-{b}" for p in prefixes for b in bases}
    for row in table.get("cases", []):
        quant = row.get("quant", "")
        if quant and quant not in labels:
            problems.append(f"{CONTRACT}: case {row.get('name')} expects `{quant}`, no label the vocabulary can say — the table pins an invention")
    for pair in (("UD", "Q4_K_XL"), ("UD", "IQ4_XS")):
        if f"{pair[0]}-{pair[1]}" not in labels:
            problems.append(f"{CONTRACT}: the vocabulary cannot say {pair[0]}-{pair[1]} — the measured pair of issue #217 is one label again")

    rule_js = (ROOT / RULE_JS).read_text(encoding="utf-8")
    mirror = js_array(rule_js, "QUANT_BASES")
    if mirror != bases:
        problems.append(f"{RULE_JS}: QUANT_BASES is not the dictionary's `quants` word for word — the browser's copy has drifted from the rule")
    prefix_block = re.search(r"const\s+PREFIXES\s*=\s*\[(.*?)\];", rule_js, re.S)
    mirror_prefixes = re.findall(r'text:\s*"([^"]+)"', prefix_block.group(1)) if prefix_block else None
    if mirror_prefixes != prefixes:
        problems.append(f"{RULE_JS}: PREFIXES' texts are not the dictionary's `prefixes` word for word — a prefix has a second home")

    rule_rs = (ROOT / RULE_RS).read_text(encoding="utf-8")
    if "contract/hf_quant.json" not in rule_rs or "include_str!" not in rule_rs:
        problems.append(f"{RULE_RS} no longer embeds {CONTRACT}: the server's pattern is its own text again, and the dictionary goes unread")
    if "QuantRule::new()" not in (ROOT / BROWSER_RS).read_text(encoding="utf-8"):
        problems.append(f"{BROWSER_RS} no longer asks QuantRule: HubMemory keeps a pattern of its own beside the rule")
    if not re.search(r"QUANT_IN_NAME_RE\s*=\s*new RegExp\(", rule_js) or "QUANT_BASES" not in rule_js:
        problems.append(f"{RULE_JS}: QUANT_IN_NAME_RE is not built from QUANT_BASES — a written pattern beside the dictionary is the defect back")
    if "HfQuant.fromName(" not in (ROOT / META_JS).read_text(encoding="utf-8"):
        problems.append(f"{META_JS} no longer asks HfQuant.fromName: parseModelName keeps a third copy of the rule, and it drifts")

    alternation = re.compile(r"\b(?:" + "|".join(re.escape(w) for w in sorted(labels, key=len, reverse=True)) + r")\|(?:"
                             + "|".join(re.escape(w) for w in sorted(labels, key=len, reverse=True)) + r")\b")
    for rel, text in sources():
        if rel in EXEMPT:
            continue
        for needle in FAMILY_NEEDLES:
            if needle in text:
                problems.append(f"{rel} carries the quant-family pattern `{needle}`: a second home of the extraction rule, beside the dictionary")
        if alternation.search(text):
            problems.append(f"{rel} alternates two vocabulary labels in one pattern: a written copy of the rule, not the dictionary's words")

    prefix_holders = [rel for rel, text in sources() if re.search(r"const\s+PREFIXES\s*=", text)]
    if prefix_holders != [RULE_JS]:
        problems.append(f"PREFIXES stands in {prefix_holders}, not once in {RULE_JS}: the vendor prefixes have a second home")
    reading = (ROOT / READING_JS).read_text(encoding="utf-8")
    if "HfQuant.prefixes()" not in reading or "HfQuant.base(" not in reading:
        problems.append(f"{READING_JS} no longer asks HfQuant.prefixes()/HfQuant.base(: the reading keeps its own prefix rule, and the two drift")

    contract_rs = (ROOT / "rust/crates/admin/tests/contract.rs").read_text(encoding="utf-8")
    if 'table("hf_quant")' not in contract_rs:
        problems.append("rust/crates/admin/tests/contract.rs no longer runs the hf_quant table: the program's copy is held to nothing")
    js_pin = (ROOT / "scripts/test_js_hf_repo_view.py").read_text(encoding="utf-8")
    if 'Contract.table("hf_quant")' not in js_pin:
        problems.append("scripts/test_js_hf_repo_view.py no longer reads contract/hf_quant.json: the browser's copy is held to nothing")
    for pin in ("rust/crates/admin/src/models/hf/tests.rs", "scripts/test_js_hf_repo_view.py",
                "scripts/test_js_machine_models.py", "scripts/test_js_machine_build.py", "scripts/test_js_model_meta.py"):
        text = (ROOT / pin).read_text(encoding="utf-8")
        if "issue #217" not in text or "UD-Q4_K_XL" not in text:
            problems.append(f"{pin} no longer pins the UD- pair of issue #217: the measured case is held to nothing")

    if problems:
        print("quant rule: FAILED — the extraction rule has a second home, or a copy drifts from the dictionary")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("quant rule OK: the dictionary is the rule (contract/hf_quant.json), the server embeds it, the browser's mirrors equal it, "
          "parseModelName asks HfQuant, both copies run the one table, the UD- pair is pinned")
    return 0


if __name__ == "__main__":
    sys.exit(main())