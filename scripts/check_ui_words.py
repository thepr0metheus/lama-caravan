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

И слово «сборка» занято: сборку программы движка (по-английски «build») русская строка зовёт «версией движка» (issue #787). «Эта
сборка не поддерживает вторую карту» в «Паровозе» читалось как отказ собранной человеком сборке, а отказывала версия Basalt.

И у самого Каравана, и у программы машины одно слово на язык (issues #787, #794): en «the caravan», ru «Караван», de «die Karawane», es «la caravana»,
zh «Caravan», ar «القافلة»; ru «скаут», ar «السكاوت», на остальных «scout». Имена остаются: «Lama Caravan», `caravan-scout`. Слово взято то, которое уже
говорило большинство строк языка.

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
    #: The caravan and the program of a machine by their Latin words, where these are no names: «Lama Caravan», `caravan-scout`, what is typed in OpenCode.
    _LATIN, _SCOUT = r"(?<!lama[ -])(?<!→ )\bcaravan\b(?!-scout)", r"(?<!caravan-)\bscout\b"
    #: A word one language says no more, what it says instead and why: `(language, pattern, instead)`. Looked for in the same strings.
    RETIRED = (
        # The button that brings back stands at a hidden category, at a removed task and at a change taken back (#787): «Einblenden» is only
        # the first, and every other button of the kind says «Wiederherstellen».
        ("de", r"einblend", "«Wiederherstellen» — вернуть, «anzeigen» — показать"),
        # The caravan is «die Karawane» (#787): most strings said so, and «Caravan» is a camper in German. A name keeps its letters: the program's,
        # «Lama Caravan», the scout's, a path's, and the one a person picks in OpenCode.
        ("de", r"(?<!lama[ -])(?<!→ )[ck]aravan(?!-scout)", "«Karawane», женского рода"),
        # «Fügt Caravan hinzu» named who adds. With the article, «fügt die Karawane hinzu», the caravan is what is added (#787).
        ("de", r"^(?:fügt|setzt) die karawane", "«von der Karawane hinzugefügt»: добавляет она, а не её"),
        # An assembly and a machine in Arabic (#787): most strings had one word for each, the others a second one of the other gender, so a verb
        # beside it said «she» of what the next string calls «he». The plural «تجميعات» stands: it is the plural of the word that is kept.
        ("ar", r"تجميع[ةت]", "«تجميع», мужского рода"),
        ("ar", r"آل(?:[ةت]|ات)", "«جهاز», мужского рода"),
        # The caravan and the program of a machine have one word in a language (#794): the one most strings said, as in German above. The same
        # names keep their letters, «Caravan» alone is a title, «another caravan» is somebody else's, and a «fleet», of agents or of the controller, is not the caravan.
        ("en", r"(?-i:(?!^Caravan$)(?<!Lama )(?<!→ )\bCaravan\b)", "«the caravan», с артиклем и со строчной"),
        ("ru", rf"{_LATIN}|(?-i:(?<!другим )караван)", "«Караван», с прописной"),
        ("es", _LATIN, "«la caravana», женского рода"),
        ("zh", r"(?-i:(?<!lama-)(?<!另一个 )\bcaravan\b(?!-scout))|(?<!代理)车队(?!控制器)|商队", "«Caravan», с прописной"),
        ("ar", rf"{_LATIN}|كارافان", "«القافلة», женского рода"),
        ("ru", _SCOUT, "«скаут»"),
        ("es", r"(?-i:explorador)", "«scout»"),
        ("zh", r"侦察", "«scout»"),
        ("ar", rf"{_SCOUT}|كشّ?اف", "«السكاوت»"),
    )
    #: A `key: "value"` line of a table; a key may stand in quotes, as the engine IDs' and the aliases' do.
    LINE = re.compile(r'^\s*"?([\w.-]+)"?:\s*("(?:[^"\\]|\\.)*")\s*,?\s*$', re.M)
    #: A language's block in a file that holds them all: `en: {` at the start of a line.
    BLOCK = re.compile(r"^(?:  )?(ru|en|de|es|zh|ar): \{", re.M)
    #: A language's table on the sign-in page, which loads no dictionary: one line, `    en:{sub:"…",user:"…"},`.
    SIGN_IN = re.compile(r"^    (ru|en|de|es|zh|ar):\{(.*)\},?$", re.M)
    HOLE = re.compile(r"\{[A-Za-z]+\}")
    #: A build of a program as the English says it, and the Russian word that is the assembly's («пересборка» is another word).
    BUILD, ASSEMBLY, SBORKA = re.compile(r"\bbuilds?\b", re.I), re.compile("assembl", re.I), re.compile(r"\bсбор(?:к|ок)", re.I)
    #: The strings whose English build is not the engine's, and whose it is: there the Russian word stands.
    OTHER_BUILDS = {
        "runnerBuildMissing": "a model's file, as the list of models has it",
        "strataBuildNoDraft": "an assembly on Qwen4", "strataBuildNoReserve": "an assembly on Qwen4", "strataBuildPanelNote": "an assembly on Qwen4",
        "sysCaravanBuild": "the caravan's own program, and the string says so",
    }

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
        for spoken, pattern, instead in self.RETIRED:
            if spoken == lang and re.search(pattern, bare, re.I):
                self.problems.append(f"{where} [{lang}] {key}: «{re.search(pattern, bare, re.I).group(0)}» — пишем {instead}: «{value[:90]}»")

    def table(self, lang):
        """Each string of a language's own file looked at. Given back by key; a key said twice (`does`, one for a role) is there once."""
        path = self.root / "static" / "js" / "i18n" / f"{lang}.js"
        if not path.exists():
            self.problems.append(f"{path.relative_to(self.root)}: нет таблицы языка")
            return {}
        strings = [(key, json.loads(raw)) for key, raw in self.LINE.findall(path.read_text(encoding="utf-8"))]
        for key, value in strings:
            self.said(lang, path.relative_to(self.root), key, value)
        return dict(strings)

    def engine_builds(self, english, russian):
        """A build of an engine called «сборка»: the word of the assembly, which the English string does not name."""
        for key, value in english.items():
            if self.BUILD.search(value) and not self.ASSEMBLY.search(value) and self.SBORKA.search(russian.get(key, "")) \
                    and key not in self.OTHER_BUILDS:
                self.problems.append(f"static/js/i18n/ru.js [ru] {key}: «сборка» о движке, это «версия движка»: «{russian[key][:90]}»")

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

    def sign_in(self, relative="rust/crates/admin/src/web/page_shell.html"):
        """The sign-in page's own tables, one line a language."""
        tables = self.SIGN_IN.findall((self.root / relative).read_text(encoding="utf-8"))
        if len(tables) != len(self.OLD):
            self.problems.append(f"{relative}: прочитано таблиц: {len(tables)}, языков: {len(self.OLD)}")
        for lang, table in tables:
            for key, raw in re.findall(r'(\w+):("(?:[^"\\]|\\.)*")', table):
                self.said(lang, relative, key, json.loads(raw))

    def run(self):
        tables = {lang: self.table(lang) for lang in self.OLD}
        self.engine_builds(tables["en"], tables["ru"])
        self.blocks("static/js/onboarding-strings.js")
        self.blocks("static/js/hf-text.js")
        self.blocks("static/js/hf-tour.js")
        self.sign_in()
        for lang in sorted(set(self.OLD) - self.seen):
            self.problems.append(f"язык {lang}: ни одной строки не прочитано — охранять нечего")
        return self.problems


def main():
    problems = UiWords().run()
    if problems:
        print("ui words: FAILED — на экране слово прежнего понятия или занятое другим; «сборка» — одна вещь (issue #110, #787):")
        for problem in problems[:60]:
            print("  - " + problem)
        if len(problems) > 60:
            print(f"  … и ещё {len(problems) - 60}")
        return 1
    print("ui words OK: ни одна строка интерфейса на шести языках не говорит «ячейка» — только «сборка» (issue #110)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
