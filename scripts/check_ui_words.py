#!/usr/bin/env python3
"""Гвард: оператор видит одно слово — «сборка» (issue #110).

Владелец, 2026-11-15, вариант А: то, что оператор собирает, кладёт на карту, запускает, останавливает и удаляет, на экране
называется сборкой, на всех шести языках. Код, API и журналы говорят `cell` (`cellId`, `/api/topology/server-cell/…`),
экраны — нет. До решения одна вещь звалась двумя словами: «остановленная сборка» была остановленной ячейкой, «×» у сборки
удалял ячейку, и в окне стояли рядом «ячейка c…» и «сборка #…».

Гвард читает строки, которые видит оператор, — таблицы языков static/js/i18n/<язык>.js, тексты тура
static/js/onboarding-strings.js и тексты страницы /hf static/js/hf-text.js — и краснеет на слове прежнего понятия в языке
строки: ru «ячейка», en «cell», de «Zelle», es «celda», zh «单元», ar «خلية», — и на английском «cell», оставленном в строке
любого языка. Подстановка {cell} — имя переменной, а не слово, и не считается. Язык, который гвард не нашёл ни в одной таблице, — тоже красное: охранять было бы нечего.

Негативная самопроверка: scripts/test_guards_fail.py.

Run: python3 scripts/check_ui_words.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class UiWords:
    """The words a language may not say on screen any more, and the tables where the screen's words live."""

    #: The old word of each language, as a pattern over a string with its placeholders taken out.
    OLD = {
        "ru": r"ячейк|ячеек",
        "en": r"\bcells?\b|\bcell's|\bcells'",
        "de": r"zelle",
        "es": r"celda",
        "zh": r"单元",
        # The Arabic word with its proclitics only (و ف, ب ل ك, ال): «داخلية» (inner) and «تخلي» (gives up) hold the same letters and are
        # other words.
        "ar": r"(?:^|[^\u0600-\u06FF])[وف]?[بلك]?(?:ال|ل)?(?:خلية|خليت|خلايا)",
    }
    #: A `key: "value"` line of a table.
    LINE = re.compile(r'^\s*([A-Za-z0-9_]+):\s*("(?:[^"\\]|\\.)*")\s*,?\s*$', re.M)
    #: A language's block in a file that holds them all: `en: {` at the start of a line.
    BLOCK = re.compile(r"^(?:  )?(ru|en|de|es|zh|ar): \{", re.M)
    HOLE = re.compile(r"\{[A-Za-z]+\}")

    def __init__(self, root=ROOT):
        self.root = root
        self.problems = []
        self.seen = set()

    def said(self, lang, where, key, value):
        """One string of `lang`: red when it says the old word outside its placeholders."""
        self.seen.add(lang)
        bare = self.HOLE.sub("", value)
        # The English word left in another language's string is the old word too (it stood in the Chinese table).
        if re.search(self.OLD[lang], bare, re.I) or re.search(self.OLD["en"], bare, re.I):
            self.problems.append(f"{where} [{lang}] {key}: «{value[:90]}»")

    def table(self, lang):
        path = self.root / "static" / "js" / "i18n" / f"{lang}.js"
        if not path.exists():
            self.problems.append(f"{path.relative_to(self.root)}: нет таблицы языка")
            return
        for key, raw in self.LINE.findall(path.read_text(encoding="utf-8")):
            self.said(lang, path.relative_to(self.root), key, json.loads(raw))

    def blocks(self, relative):
        """A file that holds every language one block after another (the tour's strings, the /hf page's)."""
        path = self.root / relative
        text = path.read_text(encoding="utf-8")
        starts = [(m.group(1), m.start()) for m in self.BLOCK.finditer(text)]
        if not starts:
            self.problems.append(f"{relative}: не найдено ни одного блока языка — гварду нечего читать")
        for i, (lang, at) in enumerate(starts):
            end = starts[i + 1][1] if i + 1 < len(starts) else len(text)
            for line in text[at:end].splitlines():
                for raw in re.findall(r'"(?:[^"\\]|\\.)*"', line):
                    value = json.loads(raw)
                    if len(value) > 2:
                        self.said(lang, relative, line.strip()[:40], value)

    def run(self):
        for lang in self.OLD:
            self.table(lang)
        self.blocks("static/js/onboarding-strings.js")
        self.blocks("static/js/hf-text.js")
        self.blocks("static/js/hf-tour.js")
        for lang in sorted(set(self.OLD) - self.seen):
            self.problems.append(f"язык {lang}: ни одной строки не прочитано — охранять нечего")
        return self.problems


def main():
    problems = UiWords().run()
    if problems:
        print("ui words: FAILED — на экране снова слово прежнего понятия; оператор видит одно слово, «сборка» (issue #110):")
        for problem in problems[:60]:
            print("  - " + problem)
        if len(problems) > 60:
            print(f"  … и ещё {len(problems) - 60}")
        return 1
    print("ui words OK: ни одна строка интерфейса на шести языках не говорит «ячейка» — только «сборка» (issue #110)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
