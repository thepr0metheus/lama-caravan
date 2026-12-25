#!/usr/bin/env python3
"""Гвард: каждый пакет движка в каталоге проходит формат (docs/engine-packages.md, issue #221).

Пакет — файл `engines/<id>/engine.toml`; контроллер встраивает каталог при сборке (rust/crates/admin/build.rs) и строит из пакета строку
реестра. Формат описан одной таблицей, contract/engine_package.json: поля, их вид, слова, которые поле принимает, и шаг эпика #220,
который поле читает. По этой таблице пакет проверяют двое: программа (rust/crates/admin/src/domain/runner/package/) и этот гвард.
Случаи в конце таблицы держат обоих одинаковыми: случай слоя `schema` оба отказывают с тем же местом и тем же словом, случай слоя
`program` (правило /params, строка запуска, установка без root) отказывает только программа, а гвард обязан его пропустить.

Краснеет, если:
  1. таблица формата не читается, у поля нет шага, который его читает, или поле исключает (`excludes`) не другое поле своей таблицы;
  2. гвард и таблица разошлись хотя бы в одном случае;
  3. в папке каталога нет engine.toml, пакет не проходит формат или его id не имя папки;
  4. ключ словаря не назван на всех языках; таблица собственных слов называет другие языки; справка пакета каталога пропустила язык,
     содержит ошибку перевода или объясняет поле, для которого уже есть подсказка в словаре, общем файле или другом пакете;
  5. протокол живого разговора, который формат принимает, не тот, что говорит доска (static/js/voice-live.js, LIVE_PROTOCOLS);
  6. docs/engine-packages.md не называет какое-то поле формата;
  7. каталог не попадает в сборку: release_ship.py не везёт engines/ в исходниках выпуска, Dockerfile не кладёт её рядом с rust/ или
     .dockerignore её не пропускает;
  8. файл, который пакет называет в [assets], отсутствует в его папке и в cells/, лежит в
     двух из этих мест или в двух пакетах (у скаута все они в одном $HOME: одно имя — один файл); файл папки пакета не назван в её
     [assets] или engine.icon; в папке пакета есть папка;
  9. пакет каталога ставится из архива или pip и не называет репозиторий, где движок делают (`engine.repository`, #224): ссылка на
     этот репозиторий в «＋ Добавить по ссылке» нашла бы не его пакет, а черновик. Пакет из git находится по `source.git`;
 10. пакет на vLLM — его пины pip называют vLLM — закрепляет меньше пакетов, чем venv одного vLLM, то есть пакет `vllm` (#385): чего
     пакет не закрепил, то резолвер pip возьмёт в день установки, и переустановка соберёт не тот venv, что проверили. Пакет `vllm`,
     который не закрепляет vLLM, — тоже отказ: пины пакетов на vLLM мерить не с чем.
 11. у запускателя каталога или GR00T пропал раздел [memory] (#409);
 12. шаг установки пакета каталога качает сам — в его строке адрес, `curl` или `wget` — и не говорит этого пометкой
     `fetches = "signed-feed"` (#544). Адрес индекса pip (`--index-url`, `--extra-index-url`) — не отказ: так pip ставит закреплённые
     пины. `curl` и `wget` — слова команды, а не часть имени: пин `wget==3.2` в строке pip — пакет, а не программа.

Незнакомое поле или умение — отказ с названием, а не молчаливый пропуск: пакет, который сказал больше, чем караван понимает, не должен
выглядеть понятым. Отрицательный самотест — scripts/test_guards_fail.py.

Run: python3 scripts/check_engine_packages.py
"""
import datetime
import json
import math
import re
import subprocess
import sys
import tomllib
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _rust_source import RustSource  # noqa: E402
from _node import find_node, node_args  # noqa: E402
from check_messages_i18n import DATA, NODE_SNIPPET, DroppedLetters, untranslated  # noqa: E402

ENGINES = ROOT / "engines"
CELLS = ROOT / "cells"
FILE = "engine.toml"
DOC = ROOT / "docs" / "engine-packages.md"
FIELD_HELP = ROOT / "rust" / "crates" / "admin" / "src" / "config" / "field_help.json"
SHIP = ROOT / "deploy" / "nas" / "release_ship.py"
IMAGE = ROOT / "Dockerfile"
DOCKER_IGNORE = ROOT / ".dockerignore"
VOICE_LIVE = ROOT / "static" / "js" / "voice-live.js"
I18N = ROOT / "static" / "js" / "i18n"
LANGS_SRC = ROOT / "static" / "js" / "i18n-data.js"
ASCII_ALNUM = set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789")


class Refusal(Exception):
    """Пакет не проходит формат: место в нём и слово причины — те, что называют случаи таблицы."""

    def __init__(self, at, why, detail=""):
        super().__init__(f"{at or '(весь файл)'}: {why}{' — ' + detail if detail else ''}")
        self.at, self.why = at, why


class Forms:
    """Вид текста по виду поля: те же правила, что у программы (runner/package/kind.rs)."""

    @staticmethod
    def control(text):
        return any(unicodedata.category(letter) == "Cc" for letter in text)

    @classmethod
    def word(cls, text):
        return not cls.control(text) and not any(letter.isspace() for letter in text)

    @staticmethod
    def numbers(text, least, most):
        parts = text.split(".")
        return least <= len(parts) <= most and all(part and part.isascii() and part.isdigit() and int(part) <= 0xFFFFFFFF for part in parts)

    @staticmethod
    def hex(text, length):
        return len(text) == length and all(letter in "0123456789abcdef" for letter in text)

    @classmethod
    def address(cls, text, schemes):
        return cls.word(text) and any(text.startswith(scheme) and len(text) > len(scheme) for scheme in schemes)

    @staticmethod
    def pin(text):
        if "==" not in text:
            return False
        name, version = text.split("==", 1)
        bare = name
        if "[" in name:
            bare, extras = name.split("[", 1)
            if not extras.endswith("]"):
                return False
            extras = extras[:-1]
            if not extras or not all(letter in ASCII_ALNUM or letter in ",._-" for letter in extras):
                return False
        return (bool(bare) and bare[0] in ASCII_ALNUM and all(letter in ASCII_ALNUM or letter in "._-" for letter in bare)
                and bool(version) and all(letter in ASCII_ALNUM or letter in ".+!-" for letter in version))

    @staticmethod
    def spdx(text):
        words = text.split(" ")
        if text.count("(") != text.count(")") or len(words) % 2 != 1:
            return False
        for at, word in enumerate(words):
            if at % 2 == 1:
                if word not in ("AND", "OR", "WITH"):
                    return False
                continue
            name = word.lstrip("(").rstrip(")")
            if not name or not all(letter in ASCII_ALNUM or letter in ".+-" for letter in name):
                return False
        return True

    @classmethod
    def holds(cls, kind, text):
        if kind == "text":
            return not cls.control(text)
        if kind == "path":
            return text.startswith("/") and cls.word(text)
        if kind == "version":
            return cls.numbers(text, 3, 3)
        if kind == "release":
            return cls.numbers(text, 1, 3)
        if kind == "id":
            return re.fullmatch(r"[a-z0-9-]{1,80}", text) is not None
        if kind == "file":
            return re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]{0,79}", text) is not None
        if kind == "sha256":
            return cls.hex(text, 64)
        if kind == "commit":
            return cls.hex(text, 40)
        if kind == "https-url":
            return cls.address(text, ("https://",))
        if kind == "git-url":
            return cls.address(text, ("https://", "ssh://"))
        if kind == "pin":
            return cls.pin(text)
        if kind == "spdx":
            return cls.spdx(text)
        if kind == "env":
            return bool(text) and (text[0].isascii() and text[0].isupper() or text[0] == "_") and all(
                letter.isascii() and (letter.isupper() or letter.isdigit() or letter == "_") for letter in text)
        return cls.word(text)


class PackageFormat:
    """Формат из таблицы contract/engine_package.json, со словами программы: полями конфига ячейки и смыслами /params."""

    LISTS = {"words": "word", "pins": "pin", "config-fields": "config-field", "files": "file", "jobs": "job"}
    NOT_TEXT = {"boolean", "integer", "number", "date", "table", "map", "tables"}

    def __init__(self, table, config_fields, jobs):
        self.root, self.version = table, table["format"]
        #: Разделы, которые формат когда-то знал: сохранённый пакет ещё может их говорить.
        self.skipped = set(table["skipped"])
        self.vocabulary = {"config-field": set(config_fields), "job": set(jobs)}

    def check(self, doc, expected_id):
        said = doc.get("format")
        if isinstance(said, int) and not isinstance(said, bool) and said != self.version:
            raise Refusal("format", "format", f"караван читает формат {self.version}, а не {said}")
        # Такой раздел пропускается, что бы в нём ни стояло: из-за него нет отказа, и ничего из него не берётся. Повторяет PackageSchema::check.
        doc = {name: part for name, part in doc.items() if name not in self.skipped}
        self.table(self.root, doc, "")
        self.bindings(doc)
        self.declarations(doc)
        engine_id = doc["engine"]["id"]
        if engine_id != expected_id:
            raise Refusal("engine.id", "id", f"{engine_id} в папке {expected_id}")

    @staticmethod
    def bindings(doc):
        """Поля собственной строки. Те же случаи, что у PackageSchema::bindings."""
        start = doc.get("start", {})
        head = start.get("command", "")
        own = bool(head) and "{commands}" not in head
        bindings = {}
        for section, key, rule, wants, required in [
            ("memory", "share_field", "rule", "share", False),
            ("memory", "offload_field", "ram", "offload", True),
            ("memory", "vram_reserve_field", "rule", "free", False),
            ("devices", "tensor_parallel_field", "cards_by", "tensor-parallel", True),
        ]:
            table = doc.get(section, {})
            applies = own and table.get(rule) == wants
            at = f"{section}.{key}"
            if key in table:
                if not applies:
                    raise Refusal(at, "excludes", "нужны собственная строка и соответствующее правило")
                bindings[at] = table[key]
            elif applies and required:
                raise Refusal(at, "required", "обновите пакет")
        seen = set()
        for at, field in bindings.items():
            if field in seen:
                raise Refusal(at, "excludes", "разным настройкам нужны разные поля")
            seen.add(field)
            hole = "{" + field + "}"
            uses = head.split().count(hole)
            for group in start.get("args", []):
                words = group["words"]
                if "when" not in group and "unless" not in group and all("{" not in word or word == hole for word in words):
                    uses += words.count(hole)
            if uses != 1:
                raise Refusal(at, "start", f"нужна одна безусловная подстановка {hole}")

    def declarations(self, doc):
        """Пользовательские поля строки и переключатели условий. Повторяет PackageSchema::declarations."""
        start = doc.get("start", {})
        models = doc.get("models", {})
        reserved = set(models.get("model_files", []))
        reserved.update([models.get("model_field"), doc.get("devices", {}).get("cards_field"), doc.get("page", {}).get("field")])
        protected = set(self.root["protected_fields"]) | reserved
        args = start.get("args", [])
        texts = [start.get("command", ""), *start.get("env", {}).values(), *(word for group in args for word in group["words"])]
        holes = {field for text in texts for field in re.findall(r"(?<![$\\])\{([A-Z][A-Z_0-9]*)(?:=[^{}]*)?\}", text)}
        switches = {group["when"] for group in args if "when" in group}
        seen = set()
        for key in ("fields", "switches"):
            for field in start.get(key, []):
                if "{commands}" in texts[0] or field in protected or field in seen:
                    raise Refusal(f"start.{key}", "excludes", field)
                seen.add(field)
        for key, used, other in [("fields", holes, switches), ("switches", switches, holes)]:
            for field in start.get(key, []):
                if field in other or field not in used:
                    raise Refusal(f"start.{key}", "excludes" if field in other else "start", field)

        def check_text(at, text):
            for field in re.findall(r"(?<![$\\])\{([A-Z][A-Z_0-9]*)(?:=[^{}]+)?\}", text):
                if field not in reserved and field not in start.get("fields", []):
                    raise Refusal(at, "start", field)

        check_text("start.command", texts[0])
        for number, group in enumerate(args, 1):
            if "when" in group and group["when"] not in start.get("switches", []):
                raise Refusal(f"start.args[{number}].when", "start", group["when"])
            for index, word in enumerate(group["words"], 1):
                check_text(f"start.args[{number}].words[{index}]", word)
        for key, text in start.get("env", {}).items():
            check_text(f"start.env.{key}", text)

    @staticmethod
    def join(at, key):
        return f"{at}.{key}" if at else key

    def table(self, node, table, at):
        if not table and at:
            raise Refusal(at, "empty")
        fields = {field["name"]: field for field in node["fields"]}
        for key, value in table.items():
            place = self.join(at, key)
            if key not in fields:
                raise Refusal(place, "unknown", "формат знает: " + ", ".join(fields))
            self.value(fields[key], value, place)
        for field in node["fields"]:
            if field.get("required") and field["name"] not in table:
                raise Refusal(self.join(at, field["name"]), "required")
        one_of = node.get("one_of", [])
        if one_of and sum(name in table for name in one_of) != 1:
            raise Refusal(at, "one-of", "ровно одно из " + ", ".join(one_of))
        # Поле, которое исключает соседей: пакет, сказавший [frozen], не называет версий, на которые уходить ([[newer]]).
        for field in node["fields"]:
            if field["name"] not in table:
                continue
            for name in field.get("excludes", []):
                if name in table:
                    raise Refusal(self.join(at, name), "excludes", f"пакет, который говорит {field['name']}, не говорит {name}")

    def value(self, field, value, at):
        kind = field["type"]
        if kind == "table":
            if not isinstance(value, dict):
                raise Refusal(at, "type")
            return self.table(field, value, at)
        if kind == "tables":
            if not isinstance(value, list):
                raise Refusal(at, "type")
            if not value:
                raise Refusal(at, "empty")
            for number, item in enumerate(value):
                place = f"{at}[{number + 1}]"
                if not isinstance(item, dict):
                    raise Refusal(place, "type")
                self.table(field, item, place)
            return None
        if kind == "map":
            return self.map(field, value, at)
        return self.of_kind(kind, field.get("choices", []), field.get("min"), value, at)

    def map(self, field, value, at):
        if not isinstance(value, dict):
            raise Refusal(at, "type")
        if not value:
            raise Refusal(at, "empty")
        for key, item in value.items():
            place = self.join(at, key)
            self.text(field.get("keys", "word"), [], key, place)
            if field["value"] == "table":
                if not isinstance(item, dict):
                    raise Refusal(place, "type")
                self.table(field, item, place)
            else:
                self.of_kind(field["value"], [], None, item, place)

    def of_kind(self, kind, choices, least, value, at):
        if kind in self.LISTS:
            return self.list(self.LISTS[kind], choices, value, at)
        if kind == "boolean" and isinstance(value, bool):
            return None
        if kind in ("integer", "number") and isinstance(value, int) and not isinstance(value, bool):
            if kind == "integer" and least is not None and value < least:
                raise Refusal(at, "range", f"{value} меньше {least}")
            return None
        if kind == "number" and isinstance(value, float):
            if not math.isfinite(value):
                raise Refusal(at, "form")
            return None
        if kind == "date" and isinstance(value, (datetime.datetime, datetime.time)):
            raise Refusal(at, "form", "день, без времени")
        if kind == "date" and isinstance(value, datetime.date):
            return None
        if kind not in self.NOT_TEXT and isinstance(value, str):
            return self.text(kind, choices, value, at)
        raise Refusal(at, "type", f"{kind} пишется иначе")

    def list(self, item, choices, value, at):
        if not isinstance(value, list):
            raise Refusal(at, "type")
        if not value:
            raise Refusal(at, "empty")
        for number, word in enumerate(value):
            place = f"{at}[{number + 1}]"
            if not isinstance(word, str):
                raise Refusal(place, "type")
            self.text(item, choices, word, place)
            if word in value[:number]:
                raise Refusal(at, "repeat", f"{word} дважды")

    def text(self, kind, choices, text, at):
        if not text:
            raise Refusal(at, "empty", "ничего не говорят, просто не написав поле")
        if not Forms.holds(kind, text):
            raise Refusal(at, "form", f"{text!r} — не {kind}")
        if kind in self.vocabulary and text not in self.vocabulary[kind]:
            raise Refusal(at, "vocabulary", f"у программы нет {kind} {text}")
        if choices and text not in choices:
            raise Refusal(at, "choice", f"{text} — ни одно из {', '.join(choices)}")


class PipPins:
    """Пины `[source.pip]` одного пакета так, как их сравнивает pip: имя без версии и extras, где регистр и ряды `-_.` — одно (PEP 503).
    `Foo_Bar==1` и `foo-bar==1` — один пакет venv, и считать их двумя значило бы насчитать venv больше, чем он есть."""

    def __init__(self, pins):
        self.names = {self.name(pin) for pin in pins}

    @staticmethod
    def name(pin):
        return re.sub(r"[-_.]+", "-", pin.split("==", 1)[0].split("[", 1)[0]).lower()

    @classmethod
    def of(cls, doc):
        """Пины пакета или None, если пакет ставится не из pip. Пакет, который не проходит формат, уже назван в catalog()."""
        source = doc.get("source")
        pip = source.get("pip") if isinstance(source, dict) else None
        pins = pip.get("packages") if isinstance(pip, dict) else None
        return cls(pins) if isinstance(pins, list) and all(isinstance(pin, str) for pin in pins) else None


class FetchingStep:
    """Шаг `[[install]]`, который качает сам (#544). Файл, который версии нужен извне, качает `[[fetch]]` по закреплённой SHA-256, а шаг
    называет его по имени (docs/engine-packages.md, «Откуда, лицензия, установка»). Исключение одно — шаг с пометкой
    `fetches = "signed-feed"`: он качает через подписанный канал своего движка, подпись проверяет код движка, и человек видит пометку
    до установки. Без пометки адрес, `curl` или `wget` в строке шага — отказ.

    Адрес индекса pip не в счёт: `--extra-index-url` говорит pip, откуда брать закреплённые пины (так ставит voice-clone), и ничего
    сверх пинов не качает. `curl` и `wget` ищутся как слова команды: `wget==3.2` в строке pip — пин пакета, а не программа.

    Слово пометки здесь не повторяется: какие слова она принимает, говорит таблица формата, и шаг каталога с другим словом уже отказан
    форматом. Пометка есть — шаг сказал."""

    FIELD = "fetches"
    TOOL = re.compile(r"(?<![\w.=+-])(?:curl|wget)(?![\w.=+-])")
    ADDRESS = re.compile(r"[A-Za-z][A-Za-z0-9+.-]*://\S*")
    PIP_INDEX = re.compile(r"--(?:extra-)?index-url[= ]\S+")

    def __init__(self, step):
        self.run = step.get("run", "") if isinstance(step, dict) else ""
        self.marked = isinstance(step, dict) and self.FIELD in step

    def unsaid(self):
        """Чем шаг качает, не сказав этого пометкой: `curl`, `wget` или адрес; None — шаг не качает или сказал это."""
        if self.marked:
            return None
        line = self.PIP_INDEX.sub("", self.run)
        found = self.TOOL.search(line) or self.ADDRESS.search(line)
        return found.group(0) if found else None


class EnginePackagesGuard:
    """Каталог, таблица формата, её случаи, слова пакетов, документ и сборка — каждый пункт докстроки модуля."""

    #: Пакет каталога, чьи пины — весь venv одного vLLM, каждый его пакет, как читает pip freeze, и имя vLLM в pip. Venv, где стоит
    #: vLLM, держит не меньше пакетов: число пинов этого пакета и есть мера целого venv у пакета на vLLM (#385). Меру читают из пакета, а
    #: не пишут здесь числом: новый выпуск vLLM приходит в пакет `vllm` со всеми пинами нового venv, и мера идёт за ним сама.
    VLLM_PACKAGE, VLLM_PIP = "vllm", "vllm"

    def __init__(self):
        self.problems = []
        #: Пакет на vLLM → сколько пакетов он закрепляет; мера — под именем VLLM_PACKAGE. Строка «ok» гварда говорит их числами.
        self.on_vllm = {}
        self.table = Contract.table("engine_package")
        install = next(field for field in self.table["fields"] if field["name"] == "install")
        #: Слова пометки шага, который качает сам (#544): их говорит таблица формата, а не гвард.
        self.fetch_marks = next(field for field in install["fields"] if field["name"] == FetchingStep.FIELD)["choices"]
        jobs = Contract.table("model_jobs")["jobs"]
        self.format = PackageFormat(self.table, RustSource.config_fields(), jobs)

    def run(self):
        for check in (self.steps, self.cases, self.catalog, self.live, self.doc, self.build):
            check()
        return self.problems

    def leaves(self, node, at=""):
        """(путь поля для документа, поле) каждого поля, которое пакет говорит значением."""
        for field in node["fields"]:
            path = PackageFormat.join(at, field["name"])
            if field["type"] in ("table", "tables"):
                yield from self.leaves(field, path)
            elif field["type"] == "map" and field["value"] == "table":
                yield from self.leaves(field, f"{path}.<{field.get('keys', 'word')}>")
            else:
                yield path, field

    def steps(self):
        for path, field in self.leaves(self.table):
            if not re.fullmatch(r"#\d+(, #\d+)*", field.get("step", "")):
                self.problems.append(f"contract/engine_package.json: у поля {path} не сказано, какой шаг эпика его читает")
        self.excluded(self.table)

    def excluded(self, node, at=""):
        """`excludes` поля называет только другие поля той же таблицы: иначе правило стоит, а исключать ему нечего."""
        names = [field["name"] for field in node.get("fields", [])]
        for field in node.get("fields", []):
            path = PackageFormat.join(at, field["name"])
            for name in field.get("excludes", []):
                if name == field["name"] or name not in names:
                    self.problems.append(f"contract/engine_package.json: {path} исключает {name}, а такого другого поля рядом нет")
            if "fields" in field:
                self.excluded(field, path)

    def read(self, text, expected_id):
        """Отказ (место, слово) или None: пакет прошёл формат."""
        try:
            self.format.check(tomllib.loads(text), expected_id)
        except tomllib.TOMLDecodeError:
            return ("", "toml")
        except Refusal as refusal:
            return (refusal.at, refusal.why)
        return None

    def cases(self):
        for case in self.table["cases"]:
            said = self.read(case["toml"], case["id"])
            refused = case.get("refused")
            if refused and case.get("layer") == "schema":
                expected = (refused["at"], refused["why"])
                if said != expected:
                    self.problems.append(f"случай «{case['say']}»: таблица отказывает {expected}, гвард — {said}")
            elif said is not None:
                self.problems.append(f"случай «{case['say']}»: гвард отказывает {said}, а форма его пропускает")

    def catalog(self):
        folders = sorted(path for path in ENGINES.iterdir() if path.is_dir()) if ENGINES.is_dir() else []
        if not folders:
            self.problems.append("engines/: в каталоге нет ни одного пакета — гвард смотрит ни на что")
        languages = re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8"))
        words = {code: set(re.findall(r"^\s{2}([A-Za-z]\w*):", (I18N / f"{code}.js").read_text(encoding="utf-8"), re.M)) for code in languages}
        prose = {}
        field_owners = {}
        for folder in folders:
            file = folder / FILE
            rel = file.relative_to(ROOT).as_posix()
            if not file.is_file():
                self.problems.append(f"{rel}: нет описания — папка каталога это один движок, описанный файлом {FILE}")
                continue
            text = file.read_text(encoding="utf-8")
            said = self.read(text, folder.name)
            if said is not None:
                self.problems.append(f"{rel}: {said[0] or '(весь файл)'}: {said[1]} — пакет не проходит формат")
                continue
            manifest = tomllib.loads(text)
            for at, step in enumerate(manifest.get("install", []), 1):
                fetched = FetchingStep(step).unsaid()
                if fetched:
                    self.problems.append(
                        f"{rel}: install[{at}]: шаг качает сам ({fetched}) и не говорит этого пометкой {FetchingStep.FIELD} = "
                        f"{' или '.join(json.dumps(word) for word in self.fetch_marks)} (#544). Файл качает [[fetch]] по закреплённой "
                        "SHA-256, а шаг сам качает только через подписанный канал своего движка (docs/engine-packages.md, «Откуда, "
                        "лицензия, установка»)")
            launcher = "launcher" in manifest or "display_name" in manifest.get("start", {})
            if (launcher or folder.name == "gr00t") and "memory" not in manifest:
                self.problems.append(f"{rel}: отсутствует [memory] — каталог берёт из него резервацию памяти (#409)")
            for key, value in manifest.get("words", {}).items():
                place = f"{rel}: words.{key}"
                if key.endswith("_key"):
                    for code in languages:
                        if value not in words[code]:
                            self.problems.append(f"{place} = {value}, а в i18n/{code}.js такого слова нет")
                elif key == "fields":
                    for field, translations in value.items():
                        field_place = f"{place}.{field}"
                        prose[field_place] = translations
                        field_owners.setdefault(field, []).append(field_place)
                elif key != "name":
                    # Имя может быть общим для всех языков. Справка движка требует перевода.
                    prose[place] = value
        self.assets(folders)
        self.repositories(folders)
        self.vllm_pins(folders)
        self.own_words(languages)
        self.translations(languages, prose, field_owners)

    def vllm_pins(self, folders):
        """Пакет на vLLM — его пины называют vLLM — закрепляет весь свой venv (#385): пакетов не меньше, чем venv одного vLLM, пакет
        VLLM_PACKAGE. Чего пакет не закрепил, то резолвер pip берёт в день установки, и переустановка в другой день собирает не тот venv,
        что проверили. Число — нижняя граница, а не точный счёт: гвард не видит машины и ловит «пару пинов вместо сотен»; пины снимают
        с venv, который стоит на машине и проверен (docs/engine-packages.md, «Пакеты на vLLM»). Мера без пакета vLLM — отказ словами."""
        pins = {}
        for folder in folders:
            file = folder / FILE
            try:
                doc = tomllib.loads(file.read_text(encoding="utf-8")) if file.is_file() else {}
            except tomllib.TOMLDecodeError:
                continue
            said = PipPins.of(doc)
            if said is not None and self.VLLM_PIP in said.names:
                pins[folder.name] = said
        measure = pins.get(self.VLLM_PACKAGE)
        if measure is None:
            self.problems.append(f"engines/{self.VLLM_PACKAGE}/{FILE}: пакета {self.VLLM_PACKAGE}, который закрепляет {self.VLLM_PIP} в "
                                 "pip, нет — пины пакетов на vLLM мерить не с чем (#385)")
            return
        self.on_vllm = {name: len(said.names) for name, said in pins.items()}
        for name, said in sorted(pins.items()):
            if len(said.names) < len(measure.names):
                self.problems.append(
                    f"engines/{name}/{FILE}: пакет на vLLM закрепляет пакетов: {len(said.names)}, меньше, чем venv одного vLLM в пакете "
                    f"{self.VLLM_PACKAGE} ({len(measure.names)}). Чего пакет не закрепил, то резолвер pip возьмёт в день установки, и "
                    "переустановка соберёт не тот venv, что проверили (#385). Пины снимают с venv версии, что стоит на машине и проверен, а "
                    "новый vLLM приходит во все пакеты на vLLM сразу (docs/engine-packages.md, «Пакеты на vLLM»)")

    def repositories(self, folders):
        """Пакет, который ставится из архива или pip, называет репозиторий движка (`engine.repository`): по нему ссылка находит пакет, как
        пакет из git находят по `source.git`. Пакет, что не читается, уже назван в catalog()."""
        for folder in folders:
            file = folder / FILE
            try:
                doc = tomllib.loads(file.read_text(encoding="utf-8")) if file.is_file() else {}
            except tomllib.TOMLDecodeError:
                continue
            source = doc.get("source", {})
            way = next((name for name in ("archive", "pip") if name in source), None)
            if way and not doc.get("engine", {}).get("repository"):
                self.problems.append(f"{file.relative_to(ROOT).as_posix()}: ставится из {'архива' if way == 'archive' else 'pip'}, а "
                                     "engine.repository не сказан — ссылка на репозиторий движка нашла бы черновик, а не этот пакет")

    def assets(self, folders):
        """Файлы ячеек пакетов: каждое имя [assets] — один файл в папке пакета или в cells/; каждый файл папки назван
        в её [assets]."""
        shared = {path.name for path in CELLS.iterdir() if path.is_file()} if CELLS.is_dir() else set()
        owners = {}
        for folder in folders:
            rel = (folder / FILE).relative_to(ROOT).as_posix()
            if not (folder / FILE).is_file():
                continue
            manifest = tomllib.loads((folder / FILE).read_text(encoding="utf-8"))
            listed = manifest.get("assets", {}).get("files", [])
            icon = manifest["engine"].get("icon", "")
            if re.fullmatch(r"[A-Za-z0-9_-][A-Za-z0-9_.-]*\.(png|webp|svg)", icon, re.IGNORECASE):
                image = folder / icon
                if not image.is_file() or image.is_symlink() or not 0 < image.stat().st_size <= 64 * 1024:
                    self.problems.append(f"{rel}: engine.icon должен назвать обычный файл в папке пакета размером до 64 КиБ")
            else:
                icon = None
            own = {path.name for path in folder.iterdir() if path.is_file() and path.name != FILE and not path.name.startswith(".")}
            for path in folder.iterdir():
                if path.is_dir() and not path.name.startswith(".") and path.name != "__pycache__":
                    self.problems.append(f"{rel}: в папке пакета папка {path.name} — у скаута файлы ячейки лежат рядом, по имени")
            for name in sorted(own - set(listed) - {icon}):
                self.problems.append(f"{rel}: файл {name} папки пакета не назван в [assets] — ни один скаут его не возьмёт")
            for name in sorted((own - ({icon} - set(listed))) & shared):
                self.problems.append(f"{rel}: {name} есть и в папке пакета, и в cells/ — у скаута одно имя это один файл")
            for name in listed:
                if name == FILE:
                    continue
                if name not in own and name not in shared:
                    self.problems.append(f"{rel}: assets.files называет {name}, а его нет в папке пакета и в cells/")
                if name in own:
                    if name in owners:
                        self.problems.append(f"{rel}: {name} — файл и пакета {owners[name]}: у скаута одно имя это один файл")
                    owners[name] = folder.name

    def own_words(self, languages):
        """Таблицы собственных слов и значения карты полей принимают ровно языки каравана."""
        words = next(field for field in self.table["fields"] if field["name"] == "words")
        for field in words["fields"]:
            if field["type"] != "table" and not (field["type"] == "map" and field["value"] == "table"):
                continue
            codes = [inner["name"] for inner in field["fields"]]
            if sorted(codes) != sorted(languages):
                self.problems.append(f"contract/engine_package.json: words.{field['name']} пишется на {codes}, а языки каравана — {languages}")
            if "en" not in codes or not next(inner for inner in field["fields"] if inner["name"] == "en").get("required"):
                self.problems.append(f"contract/engine_package.json: words.{field['name']}.en не обязателен — запасного английского нет")

    def translations(self, languages, prose, field_owners):
        """Проверяет справку пакетов правилами словарей. Словари дают образцы написания для поиска потерянных букв."""
        for place, texts in prose.items():
            missing = [code for code in languages if code not in texts]
            if missing:
                self.problems.append(f"{place}: нет переводов {', '.join(missing)}")
            for code, text in texts.items():
                if code != "en" and (why := untranslated(code, place, text, texts["en"])):
                    self.problems.append(f"{place}.{code}: {why}")
        if not prose:
            return
        node = find_node()
        if node is None:
            self.problems.append("для проверки переводов пакетов и дубликатов подсказок нужен node")
            return
        process = subprocess.run(node_args(node, "--input-type=module", "-e", NODE_SNIPPET, DATA), capture_output=True, text=True)
        if process.returncode:
            self.problems.append(f"i18n-data.js: {process.stderr.strip()}")
            return
        messages = json.loads(process.stdout)
        shared = json.loads(FIELD_HELP.read_text(encoding="utf-8"))
        for field, owners in field_owners.items():
            sources = list(owners)
            if field in shared:
                sources.append("field_help.json")
            sources.extend(f"i18n/{code}.js" for code in languages if field in messages[code]["fieldHelp"])
            if len(sources) > 1:
                self.problems.append(f"{field}: подсказка записана в нескольких местах: {', '.join(sources)}")
        for code in languages:
            if code == "en":
                continue
            entry = messages[code]
            texts = {**entry["strings"], **{f"fieldHelp.{field}": text for field, text in entry["fieldHelp"].items()}}
            texts.update({place: word[code] for place, word in prose.items() if code in word})
            for place, why in DroppedLetters(code, texts).findings():
                if place in prose:
                    self.problems.append(f"{place}.{code}: {why}")

    def live(self):
        found = re.search(r"export const LIVE_PROTOCOLS = \{([^}]*)\}", VOICE_LIVE.read_text(encoding="utf-8"))
        board = re.findall(r'"([^"]+)"\s*:', found.group(1)) if found else []
        live = next(field for field in self.table["fields"] if field["name"] == "live")
        protocol = next(field for field in live["fields"] if field["name"] == "protocol")
        if not board:
            self.problems.append("static/js/voice-live.js: LIVE_PROTOCOLS не найден — гвард смотрит мимо")
        elif sorted(protocol.get("choices", [])) != sorted(board):
            self.problems.append(f"формат принимает протоколы {protocol.get('choices')}, а доска говорит {board}")

    def doc(self):
        text = DOC.read_text(encoding="utf-8") if DOC.is_file() else ""
        if not text:
            self.problems.append("docs/engine-packages.md: документа формата нет")
        for path, _ in self.leaves(self.table):
            if f"`{path}`" not in text:
                self.problems.append(f"docs/engine-packages.md не называет поле `{path}`")

    def build(self):
        image = IMAGE.read_text(encoding="utf-8")
        if not re.search(r"^COPY engines/ \S+", image, re.M):
            self.problems.append("Dockerfile: сборка не видит engines/ — контроллер встраивает каталог при сборке")
        if "!engines/" not in DOCKER_IGNORE.read_text(encoding="utf-8").split("\n"):
            self.problems.append(".dockerignore: engines/ не попадает в сборку образа — COPY engines/ не найдёт папку")
        # Публичная копия без deploy/nas/: там выпуск собирает только Dockerfile.
        if SHIP.is_file():
            found = re.search(r'^\s+SOURCE = \(((?:"[^"]+"(?:, )?)+)\)', SHIP.read_text(encoding="utf-8"), re.M)
            parts = re.findall(r'"([^"]+)"', found.group(1)) if found else []
            if "engines" not in parts:
                self.problems.append(f"deploy/nas/release_ship.py: SOURCE {parts} не везёт engines/ — выпуск не соберётся без каталога")


def main():
    guard = EnginePackagesGuard()
    problems = guard.run()
    if problems:
        print("engine packages: FAILED")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    packages = sorted(path.name for path in ENGINES.iterdir() if path.is_dir())
    cases = len(Contract.table("engine_package")["cases"])
    measure = guard.on_vllm[guard.VLLM_PACKAGE]
    on_vllm = ", ".join(f"{name} {count}" for name, count in sorted(guard.on_vllm.items()) if name != guard.VLLM_PACKAGE) or "нет"
    print(f"engine packages: ok — каталог {', '.join(packages)} проходит формат; случаи таблицы ({cases}) гвард читает так же, как программа; "
          f"пакеты на vLLM закрепляют не меньше пакетов, чем venv одного vLLM ({measure}): {on_vllm}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
