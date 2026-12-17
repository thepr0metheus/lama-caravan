#!/usr/bin/env python3
"""Корень библиотеки моделей назван одним словом (issue #214).

Строка запуска ячейки находит модели под словом `${LLAMA_MODELS_DIR:-…}`: скаут ставит `LLAMA_MODELS_DIR` в папку, куда на его машине
пришёл файл модели, а сборке без файла (whisper, translate) — в библиотеку своей машины (#228, `ModelsRoot` скаута). Без него остаётся то,
что стоит после `:-`, — папка в домашней папке машины. До #214 это «без него» было сказано в трёх местах двумя значениями: строки с файлом
модели говорили `~/llama.cpp/models`, whisper и translate — `~/llama-model-cache`, страница — снова `~/llama-model-cache`. До #228
`LLAMA_MODELS_DIR` до whisper не доходил вовсе, и её запасная папка была единственной, которую она знала (замер #178: своя копия 1,6 ГБ
рядом с библиотечной 6,3 ГБ); теперь запасная папка — только у машины, чей скаут библиотеки не знает.

Теперь слово одно: `MODELS_ROOT` программы (rust/crates/admin/src/domain/runner/mod.rs), его читает строка каждого раннера; у страницы —
папка для заполнения формы (`static/js/cell-defaults.js`: `REMOTE_MODELS_DIR` из `MODELS_HOME_FOLDER`). Строку запуска строит только контроллер.

Гвард краснеет, если:
 - в коде контроллера `LLAMA_MODELS_DIR:-` стоит где-то, кроме `MODELS_ROOT`: строка, которая сама говорит, где библиотека, — второе мнение,
   и оно уже расходилось;
 - на странице появляется `LLAMA_MODELS_DIR:-`;
 - папка страницы не та, что в `MODELS_ROOT` программы, или `REMOTE_MODELS_DIR` формы собран не из неё;
 - `MODELS_ROOT` программы или папка страницы не найдены: тогда гвард ни на что не смотрит.

Что гвард нарочно не читает, с причиной:
 - cells/*.sh: свой путь по умолчанию у скрипта ячейки — для ручного запуска без пути; строка каравана всегда передаёт путь сама;
 - скаут: кэш загрузок (`modelsBasePath` в его config.json, иначе `~/.llama-model-cache`) — отдельный факт, где скаут держит скачанное;
   его установщик пишет туда ту же папку, и тогда загрузка и строка без `LLAMA_MODELS_DIR` встречаются;
 - примеры папки кэша в окне выбора (`/mnt/ssd/llama-model-cache` в model-cache.js) — подсказка оператору, где может лежать кэш машины;
 - тесты: в тестах слово стоит готовым ответом, который они сверяют.

Run: python3 scripts/check_models_root.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402


class ModelsRootGuard:
    """The one word of the models root in the program, the page's one copy of it, and nobody else naming that folder."""

    OWNER = "rust/crates/admin/src/domain/runner/mod.rs"
    PAGE = "static/js/cell-defaults.js"
    WORD = "LLAMA_MODELS_DIR:-"
    ROOT_CONST = re.compile(r'pub const MODELS_ROOT: &str = "(.*)";')
    PROGRAM_ROOT = re.compile(r'^\\"\$\{LLAMA_MODELS_DIR:-\$HOME/([^}]+)\}\\"/$')
    PAGE_FOLDER = re.compile(r'static MODELS_HOME_FOLDER = "([^"]+)";')
    PAGE_REMOTE = "static REMOTE_MODELS_DIR = `~/${this.MODELS_HOME_FOLDER}`;"

    def __init__(self, root=ROOT):
        self.root = root

    def program_folder(self, errors):
        """The folder `MODELS_ROOT` names, or None after saying why."""
        lines = dict(RustSource.files("admin/src")).get(self.OWNER, [])
        said = [found.group(1) for found in map(self.ROOT_CONST.search, lines) if found]
        if len(said) != 1:
            errors.append(f"{self.OWNER}: `pub const MODELS_ROOT` не найден ровно один раз ({len(said)}) — гвард ни на что не смотрит")
            return None
        shape = self.PROGRAM_ROOT.match(said[0])
        if not shape:
            errors.append(f"{self.OWNER}: MODELS_ROOT = {said[0]!r} — не слово `\"${{LLAMA_MODELS_DIR:-$HOME/<папка>}}\"/`")
            return None
        return shape.group(1)

    def program_others(self, errors):
        """Every other line of the controller's code that names the root by itself."""
        for rel, lines in RustSource.files("admin/src"):
            for number, line in enumerate(lines, 1):
                if self.WORD in line and not (rel == self.OWNER and self.ROOT_CONST.search(line)):
                    errors.append(f"{rel}:{number}: строка сама говорит, где библиотека (`{self.WORD}`), — читайте MODELS_ROOT ({self.OWNER})")

    def page(self, folder, errors):
        """The form names the remote folder. The controller alone builds the shell word."""
        text = (self.root / self.PAGE).read_text(encoding="utf-8")
        said = self.PAGE_FOLDER.findall(text)
        if len(said) != 1:
            errors.append(f"{self.PAGE}: `static MODELS_HOME_FOLDER` не найден ровно один раз ({len(said)}) — гвард ни на что не смотрит")
            return
        if folder is not None and said[0] != folder:
            errors.append(f"{self.PAGE}: папка библиотеки {said[0]!r}, а у программы {folder!r} ({self.OWNER} MODELS_ROOT)")
        if self.PAGE_REMOTE not in text:
            errors.append(f"{self.PAGE}: нет `{self.PAGE_REMOTE}` — поле формы собрано не из её папки")
        for path in sorted((self.root / "static" / "js").rglob("*.js")):
            rel = path.relative_to(self.root).as_posix()
            for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
                if self.WORD in line:
                    errors.append(f"{rel}:{number}: браузер собирает shell-путь библиотеки — берите команду у контроллера")

    def check(self):
        errors = []
        folder = self.program_folder(errors)
        self.program_others(errors)
        self.page(folder, errors)
        return errors


if __name__ == "__main__":
    problems = ModelsRootGuard().check()
    if problems:
        print("models root: FAILED")
        for problem in problems:
            print("  " + problem)
        sys.exit(1)
    print("models root: OK — one word in the program, one copy on the page")
