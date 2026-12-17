#!/usr/bin/env python3
"""Guard: the endings of one weight file are gathered in one place (issue #722).

`rules::WeightFormats` is the rule; `RunnerRegistry::weight_formats` is the one place where its three sources come together — the packages of
the catalog (#435), those added by link (#322), and the endings the operator added (`domain::WeightEndings`, `weightEndings` in `admin.json`).
Every page, every walk of a library, the child that looks inside a store and every scout count by what that one function answers.

The price of a second copy is on record as #169, and it was paid twice: /hf kept its own reading of what a file is, and the tokenizer of
LFM2.5-Audio stood on that page as a model with a Q8_0 badge while the library had hidden it since #146. A second place that gathers the
endings is the same defect one floor up: the page of downloads, the library and a machine answering three ways about one file.

What it counts, so that the number has one meaning (tests are outside them, as `scripts/check_rust_contract.py` reads them):
  * `WeightFormats::of(` — the reading of the sources into the rule — only where a reason is written below: the registry gathers the
    packages and the operator's words, and the two who are TOLD the words rebuild the rule from what they were told (a child of the
    controller, a scout, neither of which has a registry). A fourth place is a second gathering;
  * `"weightEndings"`, the key of the document's section, only in `domain/weight_endings.rs`: who reads the field is one question;
  * `.spoken(` — the telling of the registry — only in `domain/weight_endings.rs`: the words reach the rule through one door, so a saved
    list cannot be half-told;
  * the browser is never given the document's key: `weightEndings` as a FIELD — `.weightEndings`, `"weightEndings"`, `weightEndings:` — has
    no business in `static/js`, where the API's own words (`endings`, `warnings`, `formats`) are read. Named for the same list and allowed
    are the refusal key `weightEndingsWord` the controller answers with and the agent's right `weightEndings.write` the rights table names;
  * and the collector still collects: `weight_formats` reads the spoken words, or this guard is looking at nothing.

Fails on any of them. Negative self-test: scripts/test_guards_fail.py (--only check_weight_endings_rule).
Run: python3 scripts/check_weight_endings_rule.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


class WeightEndingsRule:
    OWNER = "rust/crates/admin/src/domain/weight_endings.rs"
    COLLECTOR = re.compile(r"pub fn weight_formats\(&self\)[\s\S]{0,400}?self\.spoken\.last\(\)")
    #: Where `WeightFormats::of` stands, each with why it is no second gathering of the sources.
    GATHERERS = {
        "rust/crates/admin/src/domain/runner/mod.rs": "the one collector: the packages and the operator's words come together here",
        "rust/crates/admin/src/domain/runner/spoken.rs": "the rule of the packages alone, kept apart from the operator's words so a warning can tell them (#722)",
        "rust/crates/admin/src/models/store_probe.rs": "the child that looks inside a store: it rebuilds the rule from the words its parent told it",
        "rust/crates/scout/src/models/library_look.rs": "a scout's look at a folder: it rebuilds the rule from the words the controller sent it",
    }
    TREES = ("admin/src", "scout/src", "rules/src")

    def __init__(self):
        self.errors = []

    def one_home(self, files, pattern, owners, said):
        """Where `pattern` stands, when it stands outside the files that own it."""
        for rel, lines in files:
            for number, line in enumerate(lines, 1):
                if re.search(pattern, line) and rel not in owners:
                    self.errors.append(f"{rel}:{number}: {said}")

    def static_pages(self):
        for path in sorted((ROOT / "static/js").rglob("*.js")):
            if "vendor" in path.parts or path.name.endswith(".min.js"):
                continue
            yield path.relative_to(ROOT).as_posix(), path.read_text(encoding="utf-8").split("\n")

    #: The document's key is not a word of the API: the page reads `endings`, never `weightEndings`. The key AS A FIELD — read off an answer,
    #: quoted as a key, written into a body — is the second home of the rule. The controller's refusal key `weightEndingsWord` and the
    #: agent's right `weightEndings.write` are named for the same thing by the controller and by the rights table; neither is a field.
    PAGE_KEY = re.compile(r"""\.weightEndings\b|['"]weightEndings['"]|\bweightEndings\b\s*[:=](?!=)""")

    def check(self):
        files = list(RustSource.files(*self.TREES))
        self.one_home(files, r"WeightFormats::of\(", self.GATHERERS, "the formats are gathered by `RunnerRegistry::weight_formats` alone")
        self.one_home(files, r'"weightEndings"', [self.OWNER], "`weightEndings` is read and written by domain::WeightEndings alone")
        self.one_home(files, r"\.spoken\(", [self.OWNER], "the operator's words are told to the registry by domain::WeightEndings alone")
        for rel, lines in self.static_pages():
            for number, line in enumerate(lines, 1):
                if self.PAGE_KEY.search(line):
                    self.errors.append(f"{rel}:{number}: the page reads the API's words, not the controller's document key")
        registry = dict(files)["rust/crates/admin/src/domain/runner/mod.rs"]
        if not self.COLLECTOR.search("\n".join(registry)):
            self.errors.append("domain/runner/mod.rs: `weight_formats` no longer reads the operator's words: this guard is looking at nothing")
        return self.errors


if __name__ == "__main__":
    errors = WeightEndingsRule().check()
    print("weight endings rule: " + ("FAILED: " + "; ".join(errors) if errors else "OK"))
    sys.exit(bool(errors))
