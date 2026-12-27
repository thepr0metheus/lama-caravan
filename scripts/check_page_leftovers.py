#!/usr/bin/env python3
"""CI guard: the pages keep no window that nobody can open, and no word that nobody says (issue #787).

Four windows of the board stood in the code with no way in: the button that opened one had gone with a redrawing of the board, the lane
that opened another had moved to Routing. Their code went on being read by whoever changed the board, and their words went on being
translated into six languages. Nothing was red: a function nobody calls is a function, and a word nobody says is a word.

What the guard holds, over `static/js` and `static/*.html` with comments and import lines left out:

  1. A function or a class that draws a window (`role="dialog"`) is named by the pages somewhere past its own definition.
  2. A window drawn by a class with an `open` is opened: `NAME.open` of the class's one object stands somewhere.
  3. An element the pages look for by `[data-…]` is drawn by somebody: a hand bound to a button that is no longer drawn is how the first
     of the four was lost. `KNOWN` holds the older ones, and only shrinks.
  4. A word of the shared dictionary is said: its key stands in quotes in the pages, in the program or in an engine's package, or begins
     with what the pages build a key from (`tokensPeriod_${period}`). Only `en.js` is read: check_messages_i18n.py holds the other five to it.

The styles of a window are not held here: a class is built from parts as often as it is written whole.

Run: python3 scripts/check_page_leftovers.py
The negative self-test is in test_guards_fail.py (check_page_leftovers).
"""
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class PageLeftovers:
    """What the pages' code holds and nobody can reach."""

    #: Elements the pages look for and nobody draws, older than this guard. The list only shrinks: a name somebody draws, or nobody looks
    #: for any more, leaves it.
    KNOWN = {"data-help", "data-theme-choice", "data-topology-client-edit", "data-view-tab"}

    #: The long tables of words that are read whole, not key by key.
    TABLES = {"fieldHelp"}

    #: Comments that begin a line. One behind code stays: `accept="image/*"` opens no comment, and a name in a comment only spares a leftover.
    COMMENT = re.compile(r"(?m:^[ \t]*)(?:/\*.*?\*/|//[^\n]*)", re.S)
    IMPORT = re.compile(r"(?m)^import\b[^;]*;$")
    WINDOW = 'role="dialog"'
    #: What a window's code stands in: a function or a class of the module's top level.
    HOLDER = re.compile(r"(?m)^(?:export )?(?:async )?(function|class) ([A-Za-z_$][\w$]*)")
    OPENS = re.compile(r"(?m)^  (?:async )?open\(")
    ASKED = re.compile(r"\[(data-[a-z0-9-]+)(?=[\]=~^$*|])")
    DRAWN = re.compile(r"(?<![\[\w-])(data-[a-z0-9-]+)(\$\{)?(?=[=>\s\"'`}/$\w{])")
    WRITTEN = re.compile(r"\bdataset\.([A-Za-z0-9]+)\s*(?:\|\||\?\?)?=(?!=)")
    QUOTED = re.compile(r"[\"'`]([A-Za-z][\w.-]*)[\"'`]")
    I18N = re.compile(r'\bdata-(?:i18n(?:-[a-z]+)?|title-i18n)="([^"]+)"')
    #: The head of a key put together from parts: t(`period_${name}`), t("period_" + name).
    BUILT = re.compile(r"\bt\(\s*(?:`([A-Za-z][\w.]*)\$\{|\"([A-Za-z][\w.]*)\"\s*\+)")
    KEY = re.compile(r'(?m)^\s*(?:"([^"]+)"|([A-Za-z_]\w*))\s*:')

    def __init__(self, root=ROOT):
        self.root = Path(root)
        pages = [path for path in sorted((self.root / "static").rglob("*")) if path.suffix in (".js", ".html") and "i18n" not in path.parts]
        self.code = {path.relative_to(self.root).as_posix(): self.IMPORT.sub("", self.COMMENT.sub("", path.read_text(encoding="utf-8")))
                     for path in pages}
        self.every = "\n".join(self.code.values())
        self.named = Counter(re.findall(r"[A-Za-z_$][\w$]*", self.every))

    def windows(self):
        """(the file, "function" or "class", its name, its text) of everything at a module's top level that draws a window."""
        found = []
        for name, text in self.code.items():
            holders = list(self.HOLDER.finditer(text))
            for holder in holders:
                body = text[holder.start():text.find("\n}", holder.start())]
                if self.WINDOW in body:
                    found.append((name, holder[1], holder[2], body))
        return found

    def shut_windows(self):
        out = []
        for name, kind, holder, body in self.windows():
            if self.named[holder] == 1:
                out.append(f"{name}: окно рисует {holder}, а его никто не зовёт — уберите окно вместе с его словами и стилями")
            if kind == "class" and self.OPENS.search(body):
                for one in re.findall(rf"\b([A-Z][A-Z0-9_]*) = new {re.escape(holder)}\(", self.every):
                    if not re.search(rf"\b{one}\??\.open\b", self.every):
                        out.append(f"{name}: окно {holder} открывает {one}.open(), а его никто не зовёт — уберите окно вместе с его словами и стилями")
        return out

    def lost_elements(self):
        drawn, heads = set(), set()
        for found in self.DRAWN.finditer(self.every):
            (heads if found[2] else drawn).add(found[1])
        drawn |= {"data-" + re.sub(r"[A-Z]", lambda letter: "-" + letter[0].lower(), field) for field in self.WRITTEN.findall(self.every)}
        lost = {}
        for name, text in self.code.items():
            for asked in self.ASKED.findall(text):
                if asked not in drawn and not any(asked.startswith(head) for head in heads):
                    lost.setdefault(asked, name)
        out = [f"{lost[one]}: ищет [{one}], а такого элемента никто не рисует — кнопки нет, и то, что она открывала, не открыть"
               for one in sorted(set(lost) - self.KNOWN)]
        return out + [f"PageLeftovers.KNOWN держит {one}, а страницы его уже не ищут или уже рисуют: уберите из списка" for one in sorted(self.KNOWN - set(lost))]

    def silent_words(self):
        said = set(self.QUOTED.findall(self.every))
        for keys in self.I18N.findall(self.every):
            said.update(keys.split())
        for folder, mask in (("rust/crates", "src/**/*.rs"), ("rust/crates", "src/**/*.html"), ("engines", "engine.toml"), ("contract", "*.json")):
            for path in sorted((self.root / folder).glob(mask if folder == "contract" else f"*/{mask}")):
                said.update(self.QUOTED.findall(path.read_text(encoding="utf-8")))
        heads = tuple({one or other for one, other in self.BUILT.findall(self.every)})
        keys = [quoted or plain for quoted, plain in self.KEY.findall((self.root / "static/js/i18n/en.js").read_text(encoding="utf-8"))]
        self.words = len(keys)
        return [f"static/js/i18n: слово {key} никто не говорит — уберите его из шести словарей"
                for key in keys if key not in said and key not in self.TABLES and not key.startswith(heads)]

    def problems(self):
        out = self.shut_windows() + self.lost_elements() + self.silent_words()
        # A reader that finds nothing holds nothing.
        if len(self.windows()) < 5 or self.words < 4000 or len(set(self.ASKED.findall(self.every))) < 300:
            out.append("гвард не нашёл окон, слов или элементов страниц: он смотрит в пустоту")
        return out


def main():
    leftovers = PageLeftovers()
    problems = leftovers.problems()
    if problems:
        print(f"page leftovers: FAILED ({len(problems)}):")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"page leftovers OK: окон {len(leftovers.windows())}, каждое открывают; слов {leftovers.words}, каждое говорят; "
          f"элементов без рисунка из прежних — {len(leftovers.KNOWN)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
