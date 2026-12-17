#!/usr/bin/env python3
"""Value snapshot: where a model of the library is shown in the caravan's own pages (static/js/library-path.js, 1.3.660).

The owner, 2026-10-26, in a cell's window: "I want to see, where possible, a link to the model in our storage, and to our page on
HF". The library lays a download out as <model>/<author>/<quant>/<file>, as /hf names the folders; the models page (/models) is
asked for the quant's folder, and /hf for the repository the first two folders name. The models page's 🤗 on its branches asks
the same rule (LibraryPath.hfQuery), so the two pages cannot name one repository two ways.

Pinned by value, each claim with its negative:
  * a GGUF laid out as /hf lays it: the models page on its quant's folder (every file of it — a GGUF of several parts too), /hf on
    `<author>/<model>`; a model that is a folder (vLLM's safetensors) the same;
  * a path not laid out so: the models page on the path itself, no /hf; a path of the machine's own disk or one that climbs out
    (".."): nothing; no path: nothing;
  * the repository's parts as Hugging Face spells them: an author "default", a cache folder `models--…`, a name with a space —
    no /hf; the words go through encodeURIComponent;
  * hfQuery: a model's branch (no author given) is asked by its name, an author's branch by `<author>/<model>`; an empty author is
    no repository;
  * a cell's model the library holds (issue #3): a GGUF file of the models list, by the exact path or its tail after a "/" (a
    machine's mount of the library). What the library does not hold is not guessed: it stays outside;
  * a package's table of models (issue #440, ModelTable): what a word of the runner's field names, by the lines the program writes
    of the same words (contract/runner_lines.json) — a row's folder, a repository no row lists in its folder by the library's rule, a
    directory of the operator's own, or a refusal; the row a folder is, and whose table names it; which words the controller's
    library holds whole (`onDisk`).

Run: python3 scripts/test_js_library_path.py
"""
import json
import os
import shlex
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
const { LibraryPath, ModelTable } = await import("../static/js/library-path.js");
const of = (ref) => new LibraryPath(ref).links();
const said = {
  gguf: of("Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf"),
  parts: of("Qwen3.8-Flash-Next-GGUF/unsloth/IQ4_XS/Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf"),
  folder: of("Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit/cyankiwi/AWQ"),
  spaced: of("  gemma-4-12B-it-GGUF/bartowski/Q5_K_M/gemma-4-12B-it-Q5_K_M.gguf  "),
  two: of("whisper/ggml-large-v3-turbo.bin"), one: of("root.gguf"),
  home: of("/home/someone/llama-model-cache/Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/x.gguf"), climbs: of("../outside/a/b/c.gguf"),
  none: [of(""), of(null), of(undefined)],
  byDefault: of("gemma/default/Q4/g.gguf"), cache: of("models--facebook--nllb/snap/abc/x.gguf"), oddName: of("my model/Org/Q4/m.gguf"),
  model: JSON.parse(process.env.MODEL_CASES).map((ref) => new LibraryPath(ref).model()),
  listed: ["Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/x.gguf", "root.gguf", "/home/someone/a/b/x.gguf", "../up.gguf", ""].map((ref) => new LibraryPath(ref).listed()),
  quant: ["Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf", "Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit/cyankiwi/AWQ", "whisper/ggml-large-v3-turbo.bin", "root.gguf", "/home/someone/a/b/c/x.gguf", ""]
    .map((ref) => new LibraryPath(ref).quant()),
  query: [LibraryPath.hfQuery("qwen"), LibraryPath.hfQuery("qwen", "Qwen"), LibraryPath.hfQuery("qwen", ""), LibraryPath.hfQuery("(root)"),
          LibraryPath.hfQuery("·", null), LibraryPath.hfQuery("models--x"), LibraryPath.hfQuery("gemma", "default"), LibraryPath.hfQuery("gemma", undefined)],
  ggufFile: (() => {
    const rows = [{ path: "Nemotron-GGUF/nvidia/default/N.gguf", kind: "model" }, { path: "Nemotron-GGUF/nvidia/default/mmproj-N.gguf", kind: "mmproj" }];
    const find = (name, rs = rows) => LibraryPath.ggufFile(name, rs)?.path ?? null;
    return [find("Nemotron-GGUF/nvidia/default/N.gguf"), find("/mnt/lib/Nemotron-GGUF/nvidia/default/N.gguf"),
            find("Nemotron-GGUF/nvidia/default/N.gguf/"), find("Qwen/Qwen3-8B"), find("xNemotron-GGUF/nvidia/default/N.gguf"),
            find("Nemotron-GGUF/nvidia/default/mmproj-N.gguf"), find("N.gguf"), find(""), find("Nemotron-GGUF/nvidia/default/N.gguf", []),
            find("Nemotron-GGUF/nvidia/default/N.gguf", null)];
  })(),
  table: (() => {
    const runners = JSON.parse(process.env.RUNNERS);
    const tableOf = (id) => ModelTable.of(runners.find((row) => row.id === id));
    const chose = (id, word) => {
      const got = tableOf(id)?.choose(word);
      return got ? ("directory" in got ? { directory: got.directory } : { path: got.entry.path, word: got.entry.word }) : null;
    };
    const owner = (path, rows = runners) => { const got = ModelTable.owning(rows, path); return got ? [got.runner.id, got.entry.word] : null; };
    return {
      lines: JSON.parse(process.env.TABLE_CASES).map(([id, word]) => chose(id, word)),
      empty: ["whisper", "moonshine", "translate"].map((id) => chose(id, "  ")),
      refused: [chose("moonshine", "/srv/my moonshine"), chose("translate", "someone/a/b"), chose("translate", "some one/nllb"),
                chose("translate", "nllb"), chose("whisper", "someone/whisper")],
      none: [tableOf("llama-server"), ModelTable.of(null), ModelTable.of({ id: "x", modelField: "X_MODEL", table: { rows: "none" } }),
             ModelTable.of({ id: "x", table: { name: "X", default: "a", rows: [{ word: "a", label: "a", path: "a/b/c" }] } })],
      at: [tableOf("whisper").at("faster-whisper-small/Systran/default")?.word ?? null, tableOf("whisper").at(" faster-whisper-small/Systran/default ")?.word ?? null,
           tableOf("translate").at("nllb-finetune/someone/default"), tableOf("whisper").at(""), tableOf("whisper").at("small")],
      owning: ["medium-streaming-en/moonshine-ai/quantized_26_11_02", "nllb-200-3.3B/facebook/default",
               "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default", "XTTS-v2/coqui/default", "moonshine/en",
               "whisper/models--Systran--faster-whisper-small", "Qwen3-8B/Qwen/BF16", ""].map((path) => owner(path))
        .concat([owner("faster-whisper-small/Systran/default", null)]),
      held: [tableOf("moonshine").held("en", { moonshine: ["en"] }), tableOf("moonshine").held("EN", { moonshine: ["en"] }),
             tableOf("whisper").held("small", { whisper: ["small"] }),
             tableOf("moonshine").held("es", { moonshine: ["en"] }), tableOf("moonshine").held("en", { whisper: ["en"] }),
             tableOf("whisper").held("SMALL", { whisper: ["small"] }), tableOf("moonshine").held("en", null),
             tableOf("moonshine").held("en", { moonshine: "en" })],
      named: ["whisper", "moonshine", "translate"].map((id) => [tableOf(id).name, tableOf(id).runner, tableOf(id).field, tableOf(id).rows.length]),
    };
  })(),
  cacheRepo: ["models--facebook--nllb-200-distilled-600M", "models--Systran--faster-whisper-large-v3", "models--google--gemma--3",
              "models--facebook", "models--facebook--", "models--", "--facebook--name", "snapshots", ".no_exist", "", null]
    .map((name) => LibraryPath.cacheRepo(name)),
};
''' + emit("said")


#: (a path, the model it lies in): one table, for the browser's rule and the program's.
MODEL_CASES = [(row["path"], row["model"]) for row in Contract.table("library_model")["cases"]]

#: The registry's rows as the program sends them, and the runners among them whose field carries a word of their package's table into
#: the shared picker (`sharedPicker: "carrier"`).
RUNNERS = Contract.table("controller")["runners"]
CARRIERS = {row["id"]: row for row in RUNNERS if row.get("table") and row.get("sharedPicker") == "carrier"}
#: How the program's line names a folder of the library.
LIBRARY = "${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}/"


def _named(case):
    """What the program's line says the word of the field names, read off the line alone: the folder of the library it reads; a
    directory of the operator's own, where the table takes one (a table that takes a repository no row lists, `unlistedVariant`); else
    the word its server is handed. None for a word the program refuses."""
    if "refusal" in case:
        return None
    tokens = shlex.split(case["line"])
    folder = next((token[len(LIBRARY):] for token in tokens if token.startswith(LIBRARY)), None)
    if folder is not None:
        return {"path": folder}
    if CARRIERS[case["runner"]]["table"].get("unlistedVariant"):
        return {"directory": tokens[3]}
    return {"word": tokens[3]}


#: (runner, the word of its field, what the program's line names): every line and refusal of contract/runner_lines.json of a carrier.
_LINES = Contract.table("runner_lines")
TABLE_CASES = [(case["runner"], case["config"].get(CARRIERS[case["runner"]]["modelField"], ""), _named(case))
               for case in [*_LINES["lines"], *_LINES["refusals"]] if case["runner"] in CARRIERS]


def main():
    node = find_node()
    if node is None:
        print("js library-path: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_library_path.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC",
               "MODEL_CASES": json.dumps([case[0] for case in MODEL_CASES]), "RUNNERS": json.dumps(RUNNERS),
               "TABLE_CASES": json.dumps([case[:2] for case in TABLE_CASES])}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js library-path: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    print("папка модели — одна таблица на браузер и контроллер:")
    want = [case[1] for case in MODEL_CASES]
    check(got["model"] == want, f"LibraryPath.model читает путь по таблице (got {got['model']})")
    check(got["listed"] == ["Hermes-4-70B-GGUF", "root.gguf", "", "", ""], f"LibraryPath.listed: папка модели, файл в корне библиотеки, а чужой путь не называет ничего (got {got['listed']})")
    check(got["quant"] == ["Q4_K_M", "", "", "", "", ""], f"LibraryPath.quant: папка сборки только у пути вида модель/автор/сборка/файл (got {got['quant']})")

    print("модель библиотеки — на страницах каравана:")
    check(got["gguf"] == {"models": "/models?q=Hermes-4-70B-GGUF%2Flmstudio-community%2FQ4_K_M%2F",
                          "hf": "/hf?q=lmstudio-community%2FHermes-4-70B-GGUF"},
          "GGUF, разложенный, как раскладывает /hf: /models — на папку кванта, /hf — на репозиторий «автор/модель»")
    check(got["parts"]["models"] == "/models?q=Qwen3.8-Flash-Next-GGUF%2Funsloth%2FIQ4_XS%2F",
          "GGUF из нескольких частей: /models — на папку кванта, все части; negative: не на первую часть по имени файла")
    check(got["folder"] == {"models": "/models?q=Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit%2Fcyankiwi%2FAWQ%2F",
                            "hf": "/hf?q=cyankiwi%2FQwen3-Omni-30B-A3B-Instruct-AWQ-4bit"},
          "модель-папка (safetensors vLLM) — так же: папка кванта и репозиторий")
    check(got["spaced"]["hf"] == "/hf?q=bartowski%2Fgemma-4-12B-it-GGUF", "пробелы вокруг пути — не часть имени")
    check(got["two"] == {"models": "/models?q=whisper%2Fggml-large-v3-turbo.bin", "hf": ""}
          and got["one"] == {"models": "/models?q=root.gguf", "hf": ""},
          "путь не по раскладке /hf — /models по самому пути; negative: репозиторий не угадывается")
    check(got["home"] == {"models": "", "hf": ""} and got["climbs"] == {"models": "", "hf": ""},
          "negative: путь диска машины и путь, выходящий из библиотеки («..»), — ссылок нет: папок страниц он не называет")
    check(got["none"] == [{"models": "", "hf": ""}] * 3, "negative: пути нет — ссылок нет, а не ссылка на пустой поиск")
    check(got["byDefault"]["hf"] == "" and got["cache"]["hf"] == "" and got["oddName"]["hf"] == ""
          and got["byDefault"]["models"] == "/models?q=gemma%2Fdefault%2FQ4%2F" and got["oddName"]["models"] == "/models?q=my%20model%2FOrg%2FQ4%2F",
          "автор default, кэш models--, имя с пробелом — не репозиторий Hugging Face: /hf нет; /models — есть, слова закодированы")
    check(got["query"] == ["qwen", "Qwen/qwen", "", "", "", "", "", "gemma"],
          "правило 🤗 страницы /models: ветка модели — по имени (и когда автор не передан), ветка автора — «автор/модель»; "
          "negative: пустой автор, (root), «·», кэш models--, автор default — ничего")
    print("модель ячейки, что библиотека держит (issue #3):")
    check(got["ggufFile"] == ["Nemotron-GGUF/nvidia/default/N.gguf"] * 3 + [None] * 7,
          "GGUF-файл библиотеки из списка моделей: точный путь и хвост после «/» (библиотека, смонтированная на машине) находят строку; "
          "negative: HF repo id, имя без границы «/», mmproj-строка, голое имя файла, пустое имя, пустой список — ничего не угадывается")
    print("таблица моделей пакета (issue #440) — одна на браузер и программу:")
    table = got["table"]
    lines = list(zip(TABLE_CASES, table["lines"]))
    check(len(lines) >= 10 and {case[0] for case, _ in lines} == set(CARRIERS),
          f"случаи строк запуска есть у каждого раннера с таблицей в общем выборе (got {sorted({case[0] for case, _ in lines})})")
    for (runner, word, want), said in lines:
        if want is None:
            ok = said is None
        elif "path" in want:
            ok = bool(said) and said.get("path") == want["path"]
        elif "directory" in want:
            ok = said == want
        else:
            ok = bool(said) and said.get("word") == want["word"]
        check(ok, f"{runner} {word!r}: страница читает слово, как строка программы: {want} (got {said})")
    check(table["empty"] == [{"path": "faster-whisper-large-v3/Systran/default", "word": "large-v3"},
                             {"path": "medium-streaming-en/moonshine-ai/quantized_26_11_02", "word": "en"},
                             {"path": "nllb-200-distilled-600M/facebook/default", "word": "facebook/nllb-200-distilled-600M"}],
          f"пустое поле — слово таблицы по умолчанию и его папка (got {table['empty']})")
    check(table["refused"] == [None] * 5,
          "negative: таблица без репозиториев не из строк (Moonshine) каталога не берёт; репозиторий из трёх частей, с пробелом, "
          f"из одной части, а у whisper любой репозиторий — отказ, а не папка по догадке (got {table['refused']})")
    check(table["none"] == [None] * 4,
          f"negative: у раннера без таблицы, у пустой строки, у таблицы без строк и у таблицы без поля модели таблицы нет (got {table['none']})")
    check(table["at"] == ["small", "small", None, None, None],
          "папка строки — её слово, пробелы вокруг пути не в счёт; negative: папка репозитория не из строк, пустой путь и слово "
          f"вместо папки — не строка таблицы (got {table['at']})")
    check(table["owning"] == [["moonshine", "en"], ["translate", "facebook/nllb-200-3.3B"], ["whisper", "large-v3-turbo"],
                              ["voice-clone", "xtts"], None, None, None, None, None],
          "чья папка: раннер и слово по таблицам реестра — язык Moonshine, чекпоинт NLLB, размер whisper, движок клона голоса; "
          "negative: значение прежнего выбора «moonshine/en», кэш прежней раскладки, чекпоинт без таблицы, пустой путь и "
          f"непрочитанный реестр — ничьи (got {table['owning']})")
    check(table["held"] == [True, True, True, False, False, False, False, False],
          "слово целое в библиотеке контроллера по `onDisk` раннера, в любом регистре, где таблица так читает; negative: другое слово, "
          f"слово другого раннера, регистр у таблицы без anyCase, `onDisk` не прочитан или не список (got {table['held']})")
    check(table["named"] == [["Whisper", "whisper", "WHISPER_MODEL", 7], ["Moonshine", "moonshine", "MOONSHINE_MODEL", 8],
                             ["NLLB", "translate", "TRANSLATE_MODEL", 4]],
          f"таблица знает своё имя, свой раннер и поле модели (got {table['named']})")
    check(got["cacheRepo"] == ["facebook/nllb-200-distilled-600M", "Systran/faster-whisper-large-v3", "google/gemma--3",
                               "", "", "", "", "", "", "", ""],
          "кэш хаба назван моделью, которую держит: models--автор--имя → «автор/имя» (имя восстанавливается целиком, тире внутри него "
          "не ломают его); negative: «snapshots», «.no_exist», имя без автора или без модели — не кэш, слова нет (issue #168)")
    print()
    if _fail:
        print(f"js library-path FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js library-path OK: the models page and /hf are asked for a cell's model by its folders, and the 🤗 of the models page by the same rule")
    return 0


if __name__ == "__main__":
    sys.exit(main())
