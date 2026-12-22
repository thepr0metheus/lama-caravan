#!/usr/bin/env python3
"""Value snapshot: the repositories a model of the library answers by (static/js/model-sources.js, issue #165).

The owner, over a screenshot of a machine's page on 2026-11-18: «почему справа одно имя, а слева другое». The library holds one folder
`Qwen3-Coder-Next-GGUF` with two authors' builds in it — unsloth's `Q4_K_XL` and Qwen's `Q4_K_M` — and the machine's page wrote one
repository under the model's name: the first cell's. The build running was Qwen's, the header and its 🤗 named unsloth, while
«Запущенные», naming the cell by its file, said Qwen. One model, two sources, and the one word was a guess.

The question therefore belongs to the model's own files, and has three answers, the third said out loud (the patterns skill:
absence named, not drawn as a normal value): **one** repository — the model's own; **several** — the model is none of them, so the
page says how many and who; **none** — a model the library does not list, a file straight in the library, a whisper size — nothing
invented. The 🤗 opens what the answer allows: the repository where there is one, the model's name where there are several (the
same rule the /models tree's model branch uses, `LibraryPath.hfQuery(name)` — one rule for both pages), and nothing where the model
names no repository.

Pinned by value, each claim with its negative:
  * `of`: the files' own repositories, in the order their first build lies in the library; a repeat named once; a file of no
    repository (loose in the library, of the machine's own disk, of the author "default", a cache folder, none at all) names none;
  * `named`: the same set named outright, for a model the library does not list — trimmed, repeats and empty names dropped;
  * `words`: one repository whole; several — how many and who, by the counting rule of the language (Counting), Russian checked in
    its own forms; none — "";
  * `hf`: one → that repository; several → the model's name, as the models page's branch asks /hf; none, or a name /hf cannot be
    asked by → "";
  * `author`: the part two builds of one model differ by; an id of no author said whole; nothing named — nothing said;
  * `said` (issue #747): who made the files, as the launch block says it — each author once, the whole names in the hover; of no author — null.

Run: python3 scripts/test_js_model_sources.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# The probe runs twice: once in English, the page's own words, once in Russian, so the counting string is checked in the plural
# forms of a language that has them (the English table alone cannot show «5 источников»). The language is chosen before i18n.js is
# imported, as the page chooses it before drawing.
PROBE = r'''
import "./_js_globals.mjs";
globalThis.localStorage.setItem("llamacppAdminLang", process.env.CARAVAN_LANG || "en");
// Как страница на ходу: выбранный язык — это ещё и его таблица, которая приходит отдельным модулем.
await (await import("../static/js/i18n.js")).initLanguage();
const { ModelSources } = await import("../static/js/model-sources.js");
const of = (paths) => ModelSources.of(paths);
const said = {
  of: [
    of(["Qwen3-Coder-Next-GGUF/unsloth/Q4_K_XL/Qwen3-Coder-Next-UD-Q4_K_XL.gguf",
        "Qwen3-Coder-Next-GGUF/Qwen/Q4_K_M/Qwen3-Coder-Next-Q4_K_M-00001-of-00004.gguf"]),
    of(["Qwen3-Coder-Next-GGUF/unsloth/Q4_K_XL/a.gguf", "Qwen3-Coder-Next-GGUF/unsloth/Q5_K_M/b.gguf"]),
    of(["Qwen3-Coder-Next-GGUF/Qwen/Q4_K_M/b.gguf", "Qwen3-Coder-Next-GGUF/unsloth/Q4_K_XL/a.gguf"]),
    of(["Qwen3-Coder-Next-GGUF/Qwen/Q4_K_M/b.gguf", "Qwen3-Coder-Next-GGUF/Qwen/Q8_0/c.gguf",
        "Qwen3-Coder-Next-GGUF/unsloth/Q4_K_XL/a.gguf"]),
    // Issue #217: the UD- variant and the plain scheme are two builds of ONE author — the quant folders tell the builds apart
    // (the label's rule, contract/hf_quant.json), not the sources: the repository is the author's, named once.
    of(["Qwen3.8-Flash-Next-GGUF/unsloth/Q4_K_XL/Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf",
        "Qwen3.8-Flash-Next-GGUF/unsloth/UD-Q4_K_XL/Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf"]),
  ],
  ofNoRepo: [
    of(["loose.gguf"]), of(["whisper/ggml-large-v3-turbo.bin"]), of(["gemma/default/Q4/g.gguf"]),
    of(["models--facebook--nllb/snap/abc/x.gguf"]), of(["/home/someone/lib/Zeta-GGUF/unsloth/Q4/z.gguf"]),
    of(["../outside/a/b/c.gguf"]), of([]), of(null), of(undefined), of(["", null, undefined]),
    of(["Zeta-GGUF/unsloth/Q4/z.gguf", "loose.gguf", "", null, "/home/x/a/b/c.gguf", "Zeta-GGUF/unsloth/Q5/z5.gguf"]),
  ],
  named: [ModelSources.named(["unsloth/Zeta-GGUF", "  unsloth/Zeta-GGUF  ", "", null, undefined, "Qwen/Zeta-GGUF"]),
          ModelSources.named([]), ModelSources.named(null), ModelSources.named(undefined), ModelSources.named(["  ", ""])],
  words: [ModelSources.words(["unsloth/Zeta-GGUF"]),
          ModelSources.words(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"]),
          ModelSources.words(["a/M", "b/M", "c/M"]),
          ModelSources.words(["a/M", "b/M", "c/M", "d/M", "e/M"]),
          ModelSources.words([]), ModelSources.words(["unsloth/<Trio>-GGUF", "Qwen/&Trio;-GGUF"])],
  full: [ModelSources.full(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"]), ModelSources.full(["a/M"]), ModelSources.full([])],
  hf: [ModelSources.hf(["author/Zeta-GGUF"], "Zeta-GGUF"),
       ModelSources.hf(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], "Trio-GGUF"),
       ModelSources.hf(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], "my model"),
       ModelSources.hf(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], "(root)"),
       ModelSources.hf(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], "models--x"),
       ModelSources.hf(["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], ""),
       ModelSources.hf([], "Zeta-GGUF"), ModelSources.hf([], ""), ModelSources.hf(null, "Zeta-GGUF")],
  author: [ModelSources.author("unsloth/Qwen3-Coder-Next-GGUF"), ModelSources.author("Qwen3-Coder-Next-GGUF"),
           ModelSources.author("org.sub-group/model"), ModelSources.author(""), ModelSources.author(null), ModelSources.author(undefined)],
  said: [["unsloth/Zeta-GGUF"], ["unsloth/Trio-GGUF", "Qwen/Trio-GGUF"], ["a/M-GGUF", "a/M-AWQ", "b/M"], ["gpt2"], ["gpt2", "a/M"], [], null].map((sources) => ModelSources.said(sources)),
};
''' + emit("said")


def probe(lang):
    node = find_node()
    if node is None:
        return None
    path = ROOT / "scripts" / ".probe_model_sources.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "CARAVAN_LANG": lang,
               "LANG": "ru_RU.UTF-8" if lang == "ru" else "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True,
                              cwd=ROOT, env=env, timeout=90)
    finally:
        path.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js model-sources: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return None
    return json.loads(proc.stdout.strip().splitlines()[-1])


def main():
    got = probe("en")
    if got is None:
        if find_node() is None:
            print("js model-sources: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
            return 0
        return 1
    ru = probe("ru")
    if ru is None:
        return 1

    print("репозитории модели — по её файлам (issue #165):")
    check(got["of"][0] == ["unsloth/Qwen3-Coder-Next-GGUF", "Qwen/Qwen3-Coder-Next-GGUF"],
          "папка с файлами двух авторов отвечает обоими — ни один из них не «репозиторий модели»")
    check(got["of"][1] == ["unsloth/Qwen3-Coder-Next-GGUF"],
          "файлы одного автора называют его один раз: повтор не добавляет источника")
    check(got["of"][2] == ["Qwen/Qwen3-Coder-Next-GGUF", "unsloth/Qwen3-Coder-Next-GGUF"]
          and got["of"][3] == ["Qwen/Qwen3-Coder-Next-GGUF", "unsloth/Qwen3-Coder-Next-GGUF"],
          "порядок — по первому сборке библиотеки, а не по алфавиту авторов и не по порядку запуска сборок")
    check(got["of"][4] == ["unsloth/Qwen3.8-Flash-Next-GGUF"],
          "issue #217: сборки Q4_K_XL и UD-Q4_K_XL одного автора — один источник, названный один раз; квант-папки различает правило "
          "метки (contract/hf_quant.json), а не список источников — UD-вариант не подменяется обычным квантом и не плодит репозиторий")
    check(got["ofNoRepo"] == [[]] * 10 + [["unsloth/Zeta-GGUF"]],
          "negative: файл прямо в библиотеке, размер whisper, автор default, кэш models--, путь диска машины, путь «..», "
          "пустота — источника не называют; рядом с настоящим файлом они не мешают ему быть названным")
    check(got["named"][0] == ["unsloth/Zeta-GGUF", "Qwen/Zeta-GGUF"] and got["named"][1:] == [[], [], [], []],
          "тот же набор названный (модель, которой библиотека не список): пробелы сняты, повторы и пустые слова выброшены; "
          "negative: ничего названного — никаких источников")

    print("что страница пишет под именем модели:")
    check(got["words"][0] == "unsloth/Zeta-GGUF",
          "один источник — он и есть строка под именем: число источников не пишется там, где источник один")
    check(got["words"][1] == "2 sources: unsloth, Qwen" and got["words"][2] == "3 sources: a, b, c"
          and got["words"][3] == "5 sources: a, b, c, d, e",
          "несколько — сколько их и кто, по правилу счёта языка; имена авторов, а не целые id: под именем места на них нет")
    check(got["words"][4] == "", "negative: источников нет — строки нет, а не «0 источников»")
    check(got["words"][5] == "2 sources: unsloth, Qwen",
          "считанное здесь не экранируется: на страницу его кладёт тот, кто рисует строку, и экранирует его сам (`MachineModels.repoHtml`)")
    check(ru["words"][0] == "unsloth/Zeta-GGUF" and ru["words"][1] == "2 источника: unsloth, Qwen"
          and ru["words"][2] == "3 источника: a, b, c" and ru["words"][3] == "5 источников: a, b, c, d, e"
          and ru["words"][4] == "",
          "та же строка по-русски — в форме числа языка (один / несколько / много), а не английская «sources»")
    check(ru["full"] == got["full"], "полные id для наведения — одни и те же в любом языке: это id, а не слова")
    check(got["full"][0] == "unsloth/Trio-GGUF, Qwen/Trio-GGUF" and got["full"][2] == "",
          "наведение называет источники целиком, через запятую; negative: пустой набор назван пустой строкой")

    print("что открывает 🤗:")
    check(got["hf"][0] == "author/Zeta-GGUF", "один источник — его страница")
    check(got["hf"][1] == "Trio-GGUF",
          "несколько — имя модели: тот же вопрос, что задаёт /hf ветка модели на странице /models, — он перечисляет сборки всех авторов")
    check(got["hf"][2:] == ["", "", "", "", "", "", ""],
          "negative: имя, которое /hf спросить нельзя (с пробелом, «(root)», кэш models--), пустое имя, источников нет, набора нет вовсе — "
          "ссылки нет, а не ссылка на пустой или бессмысленный поиск")
    check(got["author"] == ["unsloth", "Qwen3-Coder-Next-GGUF", "org.sub-group", "", "", ""],
          "автор — то, чем отличаются сборки одной модели; id без автора сказан целиком; названного нет — слова нет")

    print("кто сделал модель — в блоке запуска (issue #747):")
    known = lambda text, tip: {"text": text, "tip": tip, "state": "known"}  # noqa: E731
    check(got["said"][:3] == [known("unsloth", "unsloth/Zeta-GGUF"), known("unsloth, Qwen", "unsloth/Trio-GGUF, Qwen/Trio-GGUF"), known("a, b", "a/M-GGUF, a/M-AWQ, b/M")],
          "автор, а у модели нескольких авторов — все, каждый один раз; полные имена — в наведении")
    check(got["said"][3:] == [None, known("a", "gpt2, a/M"), None, None],
          "negative: репозиторий без автора никого не называет, и у модели без автора его нет — а не имя модели на его месте")

    print()
    if _fail:
        print(f"js model-sources FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js model-sources OK: модель отвечает репозиториями своих файлов — одним, несколькими (сказано сколько и кем) или ничьими, "
          "и 🤗 открывает то, что ответ позволяет")
    return 0


if __name__ == "__main__":
    sys.exit(main())
