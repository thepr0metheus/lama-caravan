#!/usr/bin/env python3
"""Guard: a field of a cell's config is read by the name of a string only where it was read on 2026-12-15 (issue #678, step 1).

The config of a cell was a map `name -> value` (`Config = Map<String, Value>`) on the server and is a plain object on the page. A name there is a string: a typing error
in it is no error of the compiler, and no search by type finds where a field is read. Step 2 of the issue gave the server a type: `BuildFields` and `Field::NAME`
(rust/crates/admin/src/domain/build_fields.rs), so that the server has no reading by a string left (its record is empty and stays so). The page keeps its readings
until its own step; this guard holds them where they are.

What it counts, so that the number has one meaning (a field is a name of `config_fields!`, rust/crates/admin/src/config/fields.rs, which makes `ConfigFields::ALL`, read from there:
the words of an environment, of a JSON answer and of a table are not fields, and are not counted):
  * the server, every file of rust/crates/admin/src outside its tests (what follows `#[cfg(test)] mod`, a file named tests.rs, a folder tests/): a name as an
    index `x["NAME"]` (a slice `&["NAME"]` is a list of names, not a read); as the key of `.get`, `.get_mut`, `.remove`, `.contains_key`, `.entry`, `.insert` and the named readers of `BuildFields` (`get_named`, `word_named`, …); as the argument that follows the map in a call
    of `ConfigField::…(map, "NAME")`;
  * the page, every file of static/js outside i18n/, vendor/ and *.min.js, its comments taken off: a name as a property `x.NAME` (not a call) whose
    holder does not begin with a capital letter (`AliasRoles.CACHE_RAM` is a constant of a class), and as a key `["NAME"]`.
A read counts as one, a write by the same names too: a write names a field by a string as a read does. This is the lower bound: a name taken apart
(`const { CTX_SIZE } = cfg`), built (`cfg[prefix + "_FILE"]`) or read through a constant is not seen. The count is of the whole tree of the file: moving a
read into a new file moves its number there by hand, in the diff, where a reader sees the sum stand.

The records below are the counts of the day the rule came in, and they are a ratchet, as LONG_MODULES of scripts/check_oop_contract.py is:
  * a file that reads more than its record, or reads and has none: red; the list is closed, a new file reads by type;
  * a file that reads fewer than its record: red, with the number to write, so that a reading gone cannot come back;
  * a file whose count fell to nought leaves the list, and an entry for a file that is not there is an error.

Negative self-test: scripts/test_guards_fail.py (--only check_field_names). The count as the dict literals below: python3 scripts/check_field_names.py --count
Run: python3 scripts/check_field_names.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402
from check_alias_roles import strip_js_comments  # noqa: E402

#: The server: file -> its readings. None since step 2 (on `origin/main` 210194d72 there were 130 in 45 files).
SERVER_READS = {
}

#: The page: file -> its readings, the same day.
PAGE_READS = {
    "static/js/cell-config.js": 26,
    "static/js/cell-fit.js": 4,
    "static/js/cell-settings.js": 2,
    "static/js/constants.js": 2,
    "static/js/form.js": 17,
    "static/js/launch-config.js": 3,
    "static/js/launch-model.js": 1,
    "static/js/llama-edit.js": 15,
    "static/js/machine-build.js": 1,
    "static/js/machine-plan.js": 6,
    "static/js/memory.js": 3,
    "static/js/model-copy.js": 2,
    "static/js/model-jobs.js": 2,
    "static/js/placement.js": 1,
    "static/js/split-mode.js": 1,
    # The card of a cell, cut out of topology-nodes.js (#687): its 34 readings went with the code, none added. The lane cut out after it
    # (step 2) took the last two: one in the engines, one in the launchers of a machine.
    "static/js/node-engines.js": 1,
    "static/js/node-launchers.js": 1,
    "static/js/cell-body.js": 4,
    # The rules a config is saved by, cut out of remote-cells.js (#750): its 4 readings went with the code, none added.
    "static/js/cell-config-check.js": 4,
    "static/js/cell-make.js": 1,
    "static/js/cell-name.js": 9,
    "static/js/cell-place.js": 6,
    "static/js/server-detail.js": 9,
    "static/js/server-line.js": 3,
}


class FieldNames:
    """The readings of a config's fields by a name's string, counted by file, and the two tables that hold them where they were."""

    #: The calls that name a field by their first string: the map's, and the `_named` ones of `BuildFields` (rust/crates/admin/src/domain/build_fields.rs).
    KEYED = r"(?:get|get_mut|remove|contains_key|entry|insert|get_named|word_named|has_named|put_named|take_named|take_in_order)"

    def __init__(self):
        # The one list of the names: the `config_fields! { NAME, … }` of config/fields.rs, which makes `Field::NAME` and `ConfigFields::ALL`.
        words = RustSource.config_fields()
        name = "|".join(re.escape(word) for word in sorted(words, key=len, reverse=True))
        self.server = re.compile(
            rf'(?<=[\w)\]])\[\s*"(?:{name})"\s*\]|\.{self.KEYED}\(\s*"(?:{name})"|\bConfigField::\w+\([^()"]*,\s*"(?:{name})"')
        self.page_property = re.compile(rf"([\w$]*)\??\.(?:{name})\b(?!\s*\()")
        self.page_key = re.compile(rf"""\[\s*["'`](?:{name})["'`]\s*\]""")

    def server_counts(self):
        counts = {}
        for rel, lines in RustSource.files("admin/src"):
            if "/tests/" in rel:
                continue
            found = len(self.server.findall("\n".join(lines)))
            if found:
                counts[rel] = found
        return counts

    def page_counts(self):
        counts = {}
        root = ROOT / "static" / "js"
        for path in sorted(root.rglob("*.js")):
            parts = path.relative_to(root).parts
            if {"i18n", "vendor"} & set(parts[:-1]) or path.name.endswith(".min.js"):
                continue
            text = strip_js_comments(path.read_text(encoding="utf-8"))
            found = len(self.page_key.findall(text)) + sum(1 for holder in self.page_property.findall(text) if not holder[:1].isupper())
            if found:
                counts[f"static/js/{path.relative_to(root).as_posix()}"] = found
        return counts

    @staticmethod
    def judge(table, counts, where):
        """The problems of one table against what the files read now."""
        problems = []
        for rel in sorted(set(table) - set(counts)):
            problems.append(f"{rel}: the record says {table[rel]} reading(s) by a name and the file has none — take it off the list ({where}), "
                            f"or the file is free to read again" if (ROOT / rel).exists() else
                            f"{rel}: the record names a file that is not there ({where}) — the list lies")
        for rel, found in sorted(counts.items()):
            held = table.get(rel)
            if held is None:
                problems.append(f"{rel}: {found} reading(s) of a config field by the name of a string, and the file is not on the list ({where}) — read "
                                f"it by the type of the field; the list was closed on 2026-12-15")
            elif found > held:
                problems.append(f"{rel}: {found} readings of a config field by a name, the record is {held} — a new reading by a name is refused; read it by the type")
            elif found < held:
                problems.append(f"{rel}: {found} readings by a name, the record is {held} — write {found} in {where}, or the freed place is taken again")
        return problems


def main():
    fields = FieldNames()
    server, page = fields.server_counts(), fields.page_counts()
    if "--count" in sys.argv:
        for title, counts in (("SERVER_READS", server), ("PAGE_READS", page)):
            print(f"{title} = {{")
            for rel, found in counts.items():
                print(f'    "{rel}": {found},')
            print("}")
        return 0
    problems = fields.judge(SERVER_READS, server, "SERVER_READS") + fields.judge(PAGE_READS, page, "PAGE_READS")
    if problems:
        print(f"field names: FAILED ({len(problems)} problem(s)):", file=sys.stderr)
        for problem in problems[:40]:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    print(f"field names OK: {sum(server.values())} readings in {len(server)} files of the server, {sum(page.values())} in {len(page)} files of the page, "
          f"each held at its record")
    return 0


if __name__ == "__main__":
    sys.exit(main())
