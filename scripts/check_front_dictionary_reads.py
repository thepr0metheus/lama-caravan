#!/usr/bin/env python3
"""CI guard: the page reads no dictionary of meanings and no transitional fields of the aliases (#651 step 5).

Step 5.5 takes off the controller's answers what the aliases made old: the dictionary of meanings (`meanings`, with `entries` beside
it), its `carriers`, the `paramCarriers` of a registry row and the `aliasFields` of an engine ID's row. 5.5 does not touch the page:
the page stops reading them before, in !1149 (`PROGRESS-651.md`, in git history since #658: «Фронт 5.5: в !1149, у меня»), so that a page of the release after
5.5 reads nothing the controller no longer says — a key gone from an answer reads as an empty list, and an empty dictionary draws
as a launch with no settings.

The guard counts, in the code of `static/js`, each of those four names — an identifier, a property, a string that names a key —
with comments left out (`_code_words.ScriptWords`), and holds the count of each file to the list below. A new place is red, in any
file (the coordinator's letter of 2026-12-13: the desks that branch from step 5 add no reader). A place the list counts and the code
no longer has is red too: a list that says more than the code is a list nobody can trust. The remainder of step 5.4c emptied the list
(#651, 2026-12-14: the last place, `build-values.js`, reads the fields of an alias by the role it holds): the guard keeps no exception.

Output is Russian on purpose: it is read by the operator running the guards.

Run: python3 scripts/check_front_dictionary_reads.py
"""
import collections
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _code_words import ScriptWords  # noqa: E402


class DictionaryReads:
    """The places the page's code names what 5.5 takes away, against the remainder that may still name them."""

    #: The names the page may not read: the keys 5.5 takes off the controller's answers.
    NAMES = ("meanings", "carriers", "paramCarriers", "aliasFields")

    #: The places a file may still read them in, by file. Empty since the remainder of step 5.4c (#651): no file of the page reads them.
    LEFT = {}

    def __init__(self, root=ROOT):
        self.root = Path(root)

    def places(self):
        """{file: [line, …]} of every place a file of `static/js` names one of `NAMES` in its code."""
        found = collections.defaultdict(list)
        for path in sorted((self.root / "static" / "js").rglob("*.js")):
            name = path.relative_to(self.root).as_posix()
            for word in ScriptWords.of(path.read_text(encoding="utf-8")):
                if word.text in self.NAMES:
                    found[name].append(word.line)
        return found

    def problems(self):
        found = self.places()
        out = []
        for name in sorted(set(found) | set(self.LEFT)):
            got, left = len(found.get(name, [])), self.LEFT.get(name, 0)
            if got > left:
                out.append(f"{name}: {got} мест(а) читают {', '.join(self.NAMES)} (строки {', '.join(map(str, found[name]))}), список "
                           f"DictionaryReads.LEFT держит {left}. Новое чтение запрещено: страница читает алиасы (#651, шаг 5.5 убирает "
                           f"эти ключи)")
            elif got < left:
                out.append(f"{name}: мест {got}, а список DictionaryReads.LEFT держит {left}. Уменьшите число в нём: список, который "
                           f"держит больше, чем код, гвард не держит")
        return out


def main():
    problems = DictionaryReads().problems()
    for problem in problems:
        print(f"FAIL {problem}")
    if problems:
        return 1
    left = sum(DictionaryReads.LEFT.values())
    if left:
        print(f"front dictionary reads: ok — остаток 5.4c, #651: {left} мест в {len(DictionaryReads.LEFT)} файлах, новых нет")
    else:
        print(f"front dictionary reads: ok — страница не читает {', '.join(DictionaryReads.NAMES)} (#651)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
