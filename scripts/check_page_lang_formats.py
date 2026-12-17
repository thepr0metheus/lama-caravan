#!/usr/bin/env python3
"""CI guard: a page writes its numbers and dates by the PAGE's language, through the one rule in
static/js/i18n-data.js (Counting for figures, Dating for moments) — never by the browser's locale and
never by a hard-coded "en-US" (issue #159, after #135).

Until this rule a Russian page in an English browser wrote «131,072 токенов» and its dates English, and
an English page in a Russian browser the other way round: every page asked `new Date(…).toLocaleString()`
(the browser's locale) or `.toLocaleString("en-US")` (always English). The fix moved the rule into
i18n-data.js; this guard keeps it there. Any `toLocaleString(` / `toLocaleDateString(` / `toLocaleTimeString(`
or `Intl.*Format` outside i18n-data.js is the defect back, and reds this check.

A few Intl reads are TECHNICAL, not display: they probe whether the browser knows a time zone, or read a
moment's numeric parts in a fixed locale so the code can compute with them. They write nothing to the
page, so the page's language is not theirs to speak. Each is a line of ALLOWED with its reason; a line
that stops being technical is a lie, so the list holds only what the code really does.

The negative self-test lives in test_guards_fail.py (check_page_lang_formats): a figure or a moment put
back on the browser's locale must turn this red.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JS = ROOT / "static" / "js"

#: The one rule's home: it is allowed to ask Intl, that is what it is for.
HOME = "i18n-data.js"

BANNED = re.compile(r"\.toLocaleString\(|\.toLocaleDateString\(|\.toLocaleTimeString\(|Intl\.\w*Format")

#: Technical Intl reads, by file and the marker of the line, each with its reason. Display formatting is
#: never allowed here — only a read that computes or probes and writes nothing to the page.
ALLOWED = {
    "model-schedule.js": [
        ('new Intl.DateTimeFormat("en-US"',
         "ScheduleClock.frame/parts: probes whether the browser knows the controller's zone, and reads a moment's numeric parts in a fixed "
         "locale to compute the caravan's wall clock; en-US is deliberate (the weekday names feed an indexOf), nothing is written to the page"),
    ],
}


def problems(text_by_file):
    """[(file, line_no, line)] for every banned read outside the rule's home and the technical allowlist.

    Comments are stripped first: a comment may NAME the defect it warns against (a module may tell
    why `toLocaleString()` was wrong) without being the defect. Only code is read."""
    found = []
    for name, text in sorted(text_by_file.items()):
        allowed = ALLOWED.get(name, [])
        text = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
        for no, line in enumerate(text.splitlines(), 1):
            line = re.sub(r"(?<!:)//.*$", "", line)
            if not BANNED.search(line):
                continue
            if any(marker in line for marker, _ in allowed):
                continue
            found.append((name, no, line.strip()))
    return found


def main() -> int:
    texts = {}
    for path in sorted(JS.glob("*.js")):
        if path.name == HOME:
            continue
        texts[path.name] = path.read_text(encoding="utf-8")
    found = problems(texts)
    if found:
        print(f"page-language formats: {len(found)} reads ask the browser's locale or a fixed one instead of the page's language "
              f"(issue #159) — use Counting.of(lang).figure / Dating.of(lang) from i18n-data.js:", file=sys.stderr)
        for name, no, line in found[:40]:
            print(f"  static/js/{name}:{no}: {line}", file=sys.stderr)
        print("a technical Intl read that writes nothing to the page may be listed in ALLOWED with its reason", file=sys.stderr)
        return 1
    print(f"page-language formats OK: {len(texts)} modules write numbers and dates through i18n-data.js (Counting/Dating), "
          f"{sum(len(v) for v in ALLOWED.values())} technical reads allowed")
    return 0


if __name__ == "__main__":
    sys.exit(main())