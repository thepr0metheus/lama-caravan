#!/usr/bin/env python3
"""The dots of the rows of /system (#768): one table in the code, the same one in the document, and a case for every line of it.

What broke before it: the page of before drew its colours where it drew its words, each by an `if` of its own, and a proxy that was dead stood beside
a green «Controller». Here the table (system-dots.js SystemDots.RULES) is the only place a dot is decided, `docs/frontend.md` says the same table in
words, and this test holds the two to one another, line by line, and gives every line facts it is chosen by.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

from _js_pins import emit
from _node import find_node, node_args, node_search_paths

ROOT = Path(__file__).resolve().parent.parent
#: The facts that choose each case, and the dot a person sees. A case of the table that is not here fails the test, and so does one here the table has not.
CASES = [
    ("caravan", "unread", "none", {"unread": True, "proxyDown": True}),
    ("caravan", "proxy-down", "bad", {"proxyDown": True, "dataShut": True}),
    ("caravan", "data-shut", "bad", {"dataShut": True, "settingsUnread": True}),
    ("caravan", "settings-unread", "bad", {"settingsUnread": True}),
    ("caravan", "works", "good", {}),
    ("scouts", "unread", "none", {"unread": True}),
    ("scouts", "settings-unread", "none", {"machines": 0, "settingsUnread": True}),
    ("scouts", "no-machines", "none", {"machines": 0}),
    ("scouts", "silent", "bad", {"machines": 3, "silent": 1, "old": 1, "waiting": 1}),
    ("scouts", "old", "todo", {"machines": 3, "silent": 0, "old": 1, "waiting": 1}),
    ("scouts", "waiting", "none", {"machines": 3, "silent": 0, "old": 0, "waiting": 1}),
    ("scouts", "connected", "good", {"machines": 2, "silent": 0, "old": 0, "waiting": 0}),
    ("disk", "unread", "none", {"unread": True}),
    ("disk", "unmeasured", "none", {"measured": False, "freeGb": 0}),
    ("disk", "low", "bad", {"measured": True, "freeGb": 49.9}),
    ("disk", "room", "good", {"measured": True, "freeGb": 50}),
    ("driver", "unread", "none", {"unread": True}),
    ("driver", "settings-unread", "none", {"cards": False, "settingsUnread": True}),
    ("driver", "no-cards", "none", {"cards": False}),
    ("driver", "silent", "none", {"cards": True, "silent": True, "newer": True}),
    ("driver", "installing", "good", {"cards": True, "installing": True, "newer": True, "failed": True}),
    ("driver", "refused", "none", {"cards": True, "refused": True}),
    ("driver", "asking", "none", {"cards": True, "asking": True}),
    ("driver", "failed", "bad", {"cards": True, "failed": True, "newer": True, "reboot": True}),
    ("driver", "broken", "bad", {"cards": True, "broken": True, "newer": True}),
    ("driver", "loses-cards", "todo", {"cards": True, "losesCards": True, "reboot": True, "newer": True}),
    ("driver", "reboot", "todo", {"cards": True, "reboot": True, "newer": True}),
    ("driver", "newer", "todo", {"cards": True, "newer": True}),
    ("driver", "current", "good", {"cards": True}),
    ("people", "unread", "none", {"unread": True, "accounts": True}),
    ("people", "no-accounts", "none", {"accounts": False}),
    ("people", "known", "good", {"accounts": True}),
    ("agents", "viewer", "none", {"viewer": True}),
    ("agents", "unread", "none", {"unread": True, "agents": 2, "expired": True}),
    ("agents", "nobody", "none", {"agents": 0}),
    ("agents", "expired", "todo", {"agents": 2, "expired": True}),
    ("agents", "known", "good", {"agents": 2}),
    ("settings", "settings-unread", "bad", {"settingsUnread": True}),
    ("settings", "ready", "good", {}),
]
#: The words of the document for each dot.
WORDS = {"good": "green", "todo": "yellow", "bad": "red", "none": "grey"}


class DotsTable:
    """The table as the document says it: the lines `| row | case | dot | when |` under the heading of the dots."""

    HEAD = "### The dots"

    @classmethod
    def rows(cls, text):
        part = text.split(cls.HEAD, 1)[1].split("\n#", 1)[0] if cls.HEAD in text else ""
        return [(row, case, dot) for row, case, dot in re.findall(r"^\| `([\w-]+)` \| `([\w-]+)` \| (\w+) \|", part, re.M)]


def verdicts():
    """What the code says of every case, and its own table."""
    node = find_node()
    if not node:
        print("system dots: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return None
    probe = ("import { SystemDots } from " + json.dumps((ROOT / "static/js/system-dots.js").as_uri()) + ";"
             "const cases = " + json.dumps([[row, facts] for row, _case, _dot, facts in CASES]) + ";"
             "let lost = ''; try { SystemDots.of('nobody', {}); } catch (error) { lost = error.message; }"
             + emit("{ said: cases.map(([row, facts]) => SystemDots.of(row, facts)),"
                    " table: SystemDots.RULES.map(([row, state, dot]) => [row, state, dot]), kinds: SystemDots.KINDS, lost }"))
    done = subprocess.run(node_args(node, "--input-type=module", "-e", probe), capture_output=True, text=True, cwd=ROOT, timeout=60)
    if done.returncode:
        print(done.stderr)
        raise SystemExit(1)
    return json.loads(done.stdout)


def main():
    got = verdicts()
    if got is None:
        return 0
    failed = []
    for (row, case, dot, facts), said in zip(CASES, got["said"], strict=True):
        ok = said == {"state": case, "dot": dot}
        print(f"  {'ok  ' if ok else 'FAIL'} {row} · {case} → {dot}")
        if not ok:
            failed.append(f"{row} · {case}: по фактам {facts} таблица говорит {said}")
    table = [tuple(line) for line in got["table"]]
    written = [(row, case, dot) for row, case, dot, _facts in CASES]
    if table != written:
        failed.append(f"таблица кода и случаи теста разошлись: {sorted(set(table) ^ set(written))}")
    documented = DotsTable.rows((ROOT / "docs/frontend.md").read_text(encoding="utf-8"))
    wanted = [(row, case, WORDS[dot]) for row, case, dot in table]
    if documented != wanted:
        failed.append(f"таблица кода и таблица docs/frontend.md («{DotsTable.HEAD}») разошлись: {sorted(set(documented) ^ set(wanted))}")
    if sorted(got["kinds"]) != sorted(WORDS):
        failed.append(f"точек стало не четыре: {got['kinds']}")
    if "nobody" not in got["lost"]:
        failed.append("строка без правила не сказала об ошибке")
    if failed:
        print(f"\nsystem dots FAILED ({len(failed)}):")
        for words in failed:
            print("  - " + words)
        return 1
    print(f"\nsystem dots OK: {len(CASES)} случаев, таблица кода и таблица документа — одна")
    return 0


if __name__ == "__main__":
    sys.exit(main())
