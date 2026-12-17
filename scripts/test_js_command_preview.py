#!/usr/bin/env python3
"""Snapshot of static/js/command-preview.js — the launch command the operator copies.

Three pure functions: splitting a command into tokens, laying it out as
"--flag value" lines, and LCS-highlighting what the preview did NOT change.
And what the preview asks the controller: the form's config, its machine, and the
engine ID and the values of the build the form holds (#651 step 5) — a build on
values starts from its values, and its line is asked so.
VALUES are pinned, including the ugly parts as-is: the splitter doesn't know
about quotes, and `--alias "my model"` flies apart into three tokens — which
is exactly what gets copied today.

The module is loaded into node FOR REAL (scripts/_js_harness.mjs).

Run: python3 scripts/test_js_command_preview.py
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/command-preview.js").href);
const out = {
  split: {
    empty: m.splitCommand(""), nul: m.splitCommand(null),
    ws: m.splitCommand("  llama-server   --port\n22001\t--ctx-size 4096 "),
    quoted: m.splitCommand('llama-server --alias "my model"'),
  },
  fmt: {
    pairs: m.formatCmdline("llama-server --model a.gguf --port 22001 --flash-attn --ctx-size 4096"),
    negative: m.formatCmdline("x --temp -1 --port 5"),
    positional: m.formatCmdline("python3 run.py --n 3"),
    empty: m.formatCmdline(""),
  },
  lcs: {
    same: [...m.lcsPreviewIndexes(["a","b","c"], ["a","b","c"])],
    replaced: [...m.lcsPreviewIndexes(["a","b","c"], ["a","x","c"])],
    inserted: [...m.lcsPreviewIndexes(["a","b","c"], ["a","b","c","d"])],
    removed: [...m.lcsPreviewIndexes(["a","b","c"], ["a","c"])],
    emptyCur: [...m.lcsPreviewIndexes([], ["a","b"])],
    emptyPrev: [...m.lcsPreviewIndexes(["a"], [])],
    moved: [...m.lcsPreviewIndexes(["--port","22001","--ctx","4096"], ["--ctx","4096","--port","22001"])],
  },
  // The asking (#651 step 5): controllerCommandOf with a build and without one, and the preview of the tr- form, whose build the stub of
  // remote-cells.js formBuild says. The preview waits 160 ms before it asks; the probe waits for it with a timer of its own, kept alive.
  ask: await (async () => {
    globalThis.__fetchCalls.length = 0;
    await m.controllerCommandOf({ MODEL_FILE: "a.gguf" }, "h1", { engineId: "E1", values: { context: "8192" } });
    await m.controllerCommandOf({ MODEL_FILE: "a.gguf" }, "h1");
    const direct = globalThis.__fetchCalls.map((c) => [c.path, JSON.parse(c.body)]);
    globalThis.__fetchCalls.length = 0;
    const target = { classList: { add() {}, remove() {} }, dataset: {}, textContent: "" };
    globalThis.__fields = { ...(globalThis.__fields || {}), "tr-previewCmdline": target };
    Object.assign(globalThis.__stubReturns ||= {}, {
      "llama-edit.effectiveRunnerId": () => "llama-server", "llama-edit.usesLlamaConfig": () => true, "llama-edit.runnerRegistry": () => [],
      "remote-cells.formMachine": () => "h1", "form.readConfigForm": () => ({ MODEL_FILE: "a.gguf" }),
      "remote-cells.formBuild": (pfx) => (pfx === "tr-" ? { engineId: "E1", values: { context: "8192" } } : {}),
    });
    // The preview draws nothing before the page has read its state (state.js `state`, null until then).
    (await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href)).setState({ config: {}, runners: [], artifacts: [], models: [], paths: {} });
    m.renderCommandPreview("tr-");
    await new Promise((done) => { setTimeout(done, 400).ref?.(); });
    return { direct, preview: globalThis.__fetchCalls.map((c) => [c.path, JSON.parse(c.body)]) };
  })(),
  // The review's finding on !1149: a refusal of the preview is said by the page's words for its key, in the reader's language, in both blocks
  // — the line of llama.cpp's form and the command of another engine's —, and the command shown before is gone.
  refusal: await (async () => {
    const { setLang } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
    const keyed = { ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder", params: { role: "context" }, tokens: [] };
    const drawn = (llama, reply) => {
      const target = { classList: { add() {}, remove() {} }, dataset: { ready: "1" }, textContent: "llama-server --ctx-size 8192" };
      m.drawCommandReply("tr-", target, llama, reply, "commandPreviewVersion");
      return [target.textContent, target.dataset.ready];
    };
    const english = [drawn(true, keyed), drawn(false, keyed), drawn(true, { ok: false, error: "engine id E9 does not exist", tokens: [] }),
                     drawn(true, { ok: false, tokens: [] }), drawn(false, { ok: true, tokens: [] })];
    await setLang("ru");
    const russian = [drawn(true, keyed), drawn(false, keyed)];
    await setLang("en");
    return { english, russian };
  })(),
};
""" + emit("out")

node = find_node()
if node is None:
    print("js command-preview: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)
probe = ROOT / "scripts" / ".probe_cmd_preview.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin",
           "JS_STUBS": "form,llama-edit,cloud,topology-render,polling,favorites,remote-cells"}
    proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js command-preview: FAILED — харнесс не отработал"); print(proc.stderr.strip()[:800]); sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])

print("splitCommand:")
sp = got["split"]
check(sp["empty"] == [] and sp["nul"] == [], "пусто и null → пустой список, не ['']")
check(sp["ws"] == ["llama-server", "--port", "22001", "--ctx-size", "4096"], f"любые пробелы и переводы строк — разделители (получено {sp['ws']})")
# PINNED AS-IS: quotes are not recognized.
check(sp["quoted"] == ["llama-server", "--alias", '"my', 'model"'], f"кавычки НЕ распознаются — значение с пробелом рвётся (получено {sp['quoted']})")

print("formatCmdline:")
fm = got["fmt"]
check(fm["pairs"] == "llama-server\n--model a.gguf\n--port 22001\n--flash-attn\n--ctx-size 4096",
      f"«--флаг значение» на одной строке, флаг без значения — один (получено {fm['pairs']!r})")
# PINNED AS-IS: a negative value is treated as the next flag.
check(fm["negative"] == "x\n--temp\n-1\n--port 5", f"отрицательное значение отрывается от флага (получено {fm['negative']!r})")
check(fm["positional"] == "python3\nrun.py\n--n 3", f"позиционные — по одному на строку (получено {fm['positional']!r})")
check(fm["empty"] == "", "пустая команда → пустая строка")

print("lcsPreviewIndexes (индексы НЕИЗМЕНИВШИХСЯ токенов предпросмотра):")
lc = got["lcs"]
check(lc["same"] == [0, 1, 2], f"одинаковые — все на месте ({lc['same']})")
check(lc["replaced"] == [0, 2], f"замена середины — подсвечен только средний ({lc['replaced']})")
check(lc["inserted"] == [0, 1, 2], f"вставка в конец — новый токен подсвечен ({lc['inserted']})")
check(lc["removed"] == [0, 1], f"удаление — оставшиеся не подсвечены ({lc['removed']})")
check(lc["emptyCur"] == [] and lc["emptyPrev"] == [], "пустые стороны — пустое множество, не исключение")
check(sorted(lc["moved"]) in ([0, 1], [2, 3]), f"перестановка пар — одна пара считается неизменной, другая новой ({lc['moved']})")

print("controllerCommandOf и превью (#651 шаг 5):")
ask = got["ask"]
PREVIEW = "/api/llama-command-preview"
ON_VALUES = {"config": {"MODEL_FILE": "a.gguf"}, "runnerCommand": True, "hostId": "h1", "engineId": "E1", "values": {"context": "8192"}}
check(ask["direct"] == [[PREVIEW, ON_VALUES], [PREVIEW, {"config": {"MODEL_FILE": "a.gguf"}, "runnerCommand": True, "hostId": "h1"}]],
      "строку спрашивают с айдишником и значениями сборки, которую держит форма; negative: без сборки — без этих полей "
      f"(получено {ask['direct']})")
check(ask["preview"] == [[PREVIEW, ON_VALUES]],
      "превью формы tr- спрашивает строку со сборкой формы (formBuild): сборка на значениях стартует с них, и превью — то, что "
      f"запустит старт (получено {ask['preview']})")

print("отказ превью (ревью, !1149):")
rf = got["refusal"]
KEYED_EN = "No alias holds the role “Context window”. Give the role to an alias on /params."
KEYED_RU = "Нет алиаса с ролью «Окно контекста». Назначьте роль алиасу на странице /params."
check(rf["english"][:2] == [[KEYED_EN, ""], [KEYED_EN, ""]] and rf["russian"] == [[KEYED_RU, ""], [KEYED_RU, ""]],
      "отказ с ключом оба блока говорят словами страницы на языке читателя, после смены языка — на новом; прежняя команда "
      f"снята (получено {rf})")
check(rf["english"][2:] == [["engine id E9 does not exist", ""], ["The controller did not return a command.", ""],
                            ["Select an engine version.", ""]],
      "negative: отказ без ключа — слова контроллера, как раньше; отказ без слов — «контроллер не вернул команду»; пустая строка "
      f"без отказа — подсказка, что нужно (получено {rf['english'][2:]})")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail: print("  - " + m)
    sys.exit(1)
print("js command-preview OK: настоящий модуль в node, команда запуска значениями")
