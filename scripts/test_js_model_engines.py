#!/usr/bin/env python3
"""Actual model-engines.js: the owner's engine marks on a model, as every page draws them, by value (issue #23).

Several engines at once, one set for all a model's quants, kept by its folder (rust/crates/admin/src/models/notes.rs, ModelEngines). What is
pinned, on the real module: which ids of a map are marks (only the registry rows' own), how a path of the library finds its model's marks,
what a press leaves (the engine joins the set, or leaves it), the badges a list shows and the toggles that set them. A model with no marks
draws nothing: no mark is no opinion, and it must not read as a neutral one. The storage itself — the set kept server-side, shared by /models,
the machine's Models list and /hf — is pinned by the Rust unit tests and the admin conformance; here it is the one reading and toggling rule
every page shares.

Run: python3 scripts/test_js_model_engines.py
"""
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args
ROOT = Path(__file__).resolve().parent.parent
PROBE = r'''
globalThis.__stubReturns = { "utils.escapeHtml": (x) => String(x ?? "").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;") };
const { ModelEngines } = await import("../static/js/model-engines.js");
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const words = (key) => `<${key}>`;
const ROWS = [
  { id: "llama-server", icon: "🦙", labelKey: "runnerLlama" },
  { id: "vllm", icon: "⚡", labelKey: "runnerVllm" },
  { id: "strata", icon: "🧠", labelKey: "runnerStrata" },
];
const E = { m: ["llama-server", "vllm"], dup: ["vllm", "vllm"], odd: ["nope", "vllm"], num: [1], str: "llama-server", empty: [] };
pin("из карты читаются только ids реестра, в порядке хранения, повтор — одна пометка",
  ["m", "dup", "odd", "num", "str", "empty", "none"].map((m) => ModelEngines.of(E, m, ROWS)),
  [["llama-server", "vllm"], ["vllm"], ["vllm"], [], [], [], []]);
pin("negative: карты нет — пометок нет; унаследованное от Object пометкой не считается; словарь не прочитан — пометок нет",
  [ModelEngines.of(null, "m", ROWS), ModelEngines.of(undefined, "m", ROWS), ModelEngines.of({}, "constructor", ROWS), ModelEngines.of(E, "m", null), ModelEngines.of(E, "", ROWS)],
  [[], [], [], [], []]);
pin("rows: только строки с непустым id, мусор не строка реестра",
  ModelEngines.rows([{ id: "x", icon: "i", labelKey: "k" }, null, { id: "" }, { nope: 1 }, "x"]), [{ id: "x", icon: "i", labelKey: "k" }]);
pin("путь библиотеки находит пометки своей модели", ModelEngines.ofPath(E, "m/author/Q4/x.gguf", ROWS), ["llama-server", "vllm"]);
pin("negative: файл прямо в библиотеке, чужой диск и путь наверх модели не называют",
  [ModelEngines.ofPath({ "x.gguf": ["vllm"] }, "x.gguf", ROWS), ModelEngines.ofPath(E, "/home/u/m/a/Q4/x.gguf", ROWS), ModelEngines.ofPath({ "..": ["vllm"] }, "../up/x.gguf", ROWS)],
  [[], [], []]);
pin("нажатие: движок входит в набор, повторный выходит, на пустом ставится",
  [ModelEngines.pressed(["llama-server"], "llama-server"), ModelEngines.pressed(["llama-server"], "vllm"), ModelEngines.pressed([], "vllm")],
  [[], ["llama-server", "vllm"], ["vllm"]]);
pin("negative: набора нет — нажатие ставит первую пометку, а не ломается", ModelEngines.pressed(null, "vllm"), ["vllm"]);
const mark = ModelEngines.markHtml('a"b', { 'a"b': ["llama-server"] }, ROWS, words);
pin("значки: по одному на движок, хуки и слова, с экранированием", mark,
  '<span class="model-engines" data-t="model-engines" data-t-id="a&quot;b" title="&lt;modelEnginesTitle>: &lt;runnerLlama>" aria-label="&lt;modelEnginesTitle>: &lt;runnerLlama>">'
  + '<span class="model-engine" data-t="model-engine" data-t-id="a&quot;b:llama-server" title="&lt;runnerLlama>" aria-label="&lt;runnerLlama>">🦙</span></span>');
pin("несколько движков — несколько значков, в порядке хранения",
  [...ModelEngines.markHtml("m", E, ROWS, words).matchAll(/data-t="model-engine" data-t-id="m:([a-z-]+)"/g)].map((x) => x[1]), ["llama-server", "vllm"]);
pin("negative: без пометок значков нет; чужой id значком не рисуется; без словаря рисовать нечем",
  [ModelEngines.markHtml("none", E, ROWS, words), ModelEngines.markHtml("odd", { odd: ["nope"] }, ROWS, words), ModelEngines.markHtml("m", E, [], words)],
  ["", "", ""]);
const named = [{ id: "sample", icon: "🎙️", labelKey: "oldName", words: { name: { en: "Engine", ru: "Движок" } } }];
const sample = { m: ["sample"] };
pin("подпись пакета главнее ключа словаря, без перевода используется английский",
  [ModelEngines.markHtml("m", sample, named, words, "ru").includes('title="Движок"'),
   ModelEngines.buttonsHtml("m", sample, named, words, { language: "de" }).includes('title="Engine"'),
   ModelEngines.markHtml("m", sample, named, words, "ru").includes("oldName")],
  [true, true, false]);

// Сгиб ряда (issue #48) и ряд, переписанный на месте после нажатия (issue #187): одно правило, чтобы нажатие не могло оставить ряд согнутым
// по другому. Движков в словаре четыре, сгиб показывает три: четвёртый — тот случай, из-за которого открыли задачу.
const ROWS4 = [...ROWS, { id: "other", icon: "🔖", labelKey: "runnerOther" }];
const IDS4 = ROWS4.map((row) => row.id);
pin("сгиб: пометок нет — первые три серых; пометки есть — только они",
  [ModelEngines.fold([], IDS4), ModelEngines.fold(["other"], IDS4), ModelEngines.fold(["strata", "llama-server"], IDS4)],
  [["llama-server", "vllm", "strata"], ["other"], ["strata", "llama-server"]]);
const sizerHtml = (ids) => ids.map((id) => `<span class="model-engine-btn" aria-hidden="true"><i>${id}</i></span>`).join("");
const btn = (id, { pressed = false, shown = false } = {}) => {
  const b = { dataset: { modelEngine: id }, attrs: { "aria-pressed": String(pressed) }, cls: new Set(shown ? ["is-shown"] : []), innerHTML: `<i>${id}</i>` };
  b.setAttribute = (k, v) => { b.attrs[k] = v; };
  b.classList = { toggle: (cls, on) => (on ? b.cls.add(cls) : b.cls.delete(cls)) };
  return b;
};
// Коробка сгиба, как её нарисовал buttonsHtml для модели без пометок: первые три переключателя показаны, четвёртый скрыт, сдержатель держит их место.
const foldBox = (buttons) => {
  const box = { sizer: { innerHTML: sizerHtml(["llama-server", "vllm", "strata"]) },
                querySelectorAll: () => buttons, querySelector: (sel) => (sel === ".model-engines-sizer" ? box.sizer : null) };
  box.said = () => buttons.map((b) => [b.dataset.modelEngine, b.attrs["aria-pressed"], b.cls.has("is-on"), b.cls.has("is-shown")]);
  return box;
};
const drawn = (html) => [...html.matchAll(/class="model-engine-btn( is-on)?( is-shown)?"[^>]*data-model-engine="([a-z-]+)"/g)]
  .map((m) => [m[3], !!m[1], !!m[2]]);
{
  const buttons = [btn("llama-server", { shown: true }), btn("vllm", { shown: true }), btn("strata", { shown: true }), btn("other")];
  const box = foldBox(buttons);
  pin("пометка за сгибом видна сразу: ряд переписан на месте — нажата, показана, и скрытая ширина за ней (issue #187)",
    [ModelEngines.markRow(box, ["other"]), box.said(), box.sizer.innerHTML],
    [true, [["llama-server", "false", false, false], ["vllm", "false", false, false], ["strata", "false", false, false], ["other", "true", true, true]],
     sizerHtml(["other"])]);
  pin("переписанный на месте ряд — тот же, что нарисовал бы рисунок: одно правило на двух писателей",
    box.said().map(([id, pressed, on, shown]) => [id, on, shown]),
    drawn(ModelEngines.buttonsHtml("m", { m: ["other"] }, ROWS4, words, {})));
  pin("последняя пометка ушла — ряд снова согнут по правилу сгиба, а не остался с нажатой кнопкой",
    [ModelEngines.markRow(box, []), box.said(), box.sizer.innerHTML],
    [true, [["llama-server", "false", false, true], ["vllm", "false", false, true], ["strata", "false", false, true], ["other", "false", false, false]],
     sizerHtml(["llama-server", "vllm", "strata"])]);
  const empty = foldBox([btn("vllm", { pressed: true, shown: true })]);
  pin("negative: коробки нет или кнопок в ней нет — писать нечего, false; набора пометок нет — это «нет пометок», а не «без изменений»",
    [ModelEngines.markRow(null, ["vllm"]), ModelEngines.markRow({ querySelectorAll: () => [], querySelector: () => null }, ["vllm"]),
     ModelEngines.markRow(empty, null), empty.said()],
    [false, false, true, [["vllm", "false", false, true]]]);
}
const buttons = ModelEngines.buttonsHtml('a"b', { 'a"b': ["vllm"] }, ROWS, words, { cls: "box", hook: 'data-t="here"' });
const each = [...buttons.matchAll(/<button type="button" class="model-engine-btn( is-on)?( is-shown)?" aria-pressed="(true|false)" data-model-engine="([a-z-]+)" data-model-engine-for="([^"]*)" data-t="here" data-t-id="([^"]*)" title="([^"]*)" aria-label="[^"]*">([^<]*)<\/button>/g)].map((m) => m.slice(1));
pin("по кнопке на движок реестра, в его порядке: нажата та, что стоит; имя модели экранировано",
  [buttons.startsWith('<span class="box model-engines-fold" data-model-engines-for="a&quot;b">')
    && buttons.includes('<span class="model-engines-row" role="group" aria-label="&lt;modelEnginesTitle>">'), each],
  [true, [[null, null, "false", "llama-server", "a&quot;b", "a&quot;b:llama-server", "&lt;runnerLlama>", "🦙"],
          [" is-on", " is-shown", "true", "vllm", "a&quot;b", "a&quot;b:vllm", "&lt;runnerVllm>", "⚡"],
          [null, null, "false", "strata", "a&quot;b", "a&quot;b:strata", "&lt;runnerStrata>", "🧠"]]]);
pin("negative: без пометок ни одна не нажата; словарь не прочитан — кнопок нет",
  [(ModelEngines.buttonsHtml("m", {}, ROWS, words, { cls: "b", hook: 'data-t="h"' }).match(/aria-pressed="true"/g) || []).length,
   ModelEngines.buttonsHtml("m", E, [], words, { cls: "b", hook: 'data-t="h"' })],
  [0, ""]);
const many = [1, 2, 3, 4, 5].map((n) => ({ id: "e" + n, icon: String(n), labelKey: "k" + n }));
const shownIds = (html) => [...html.matchAll(/<button type="button" class="model-engine-btn[^"]*" aria-pressed="[a-z]+" data-model-engine="([^"]+)"/g)].filter((m) => m[0].includes("is-shown")).map((m) => m[1]);
const noMarks = ModelEngines.buttonsHtml("m", {}, many, words, { cls: "b", hook: 'data-t="h"' });
const marked = ModelEngines.buttonsHtml("m", { m: ["e4"] }, many, words, { cls: "b", hook: 'data-t="h"' });
pin("issue #48: без пометок свёрнутый ряд показывает первые три, с пометками — только выбранные; весь ряд остаётся в разметке для раскрытия",
  [shownIds(noMarks), shownIds(marked), (noMarks.match(/data-model-engine="e\d"/g) || []).length], [["e1", "e2", "e3"], ["e4"], 5]);
pin("issue #48: скрытый сайзер держит место свёрнутого ряда — столько же значков, сколько показано; ряд — оверлей, не в потоке",
  [(noMarks.match(/model-engines-sizer/g) || []).length, (noMarks.split("model-engines-sizer")[1].match(/<span class="model-engine-btn"/g) || []).length,
   (marked.split("model-engines-sizer")[1].match(/<span class="model-engine-btn"/g) || []).length, noMarks.includes('model-engines-row" role="group"')],
  [1, 3, 1, true]);
const button = (id) => { const e = { dataset: { modelEngine: id }, attrs: {}, on: null }; e.classList = { toggle: (_, v) => { e.on = v; } }; e.setAttribute = (k, v) => { e.attrs[k] = v; }; return e; };
const llama = button("llama-server"), vllm = button("vllm");
ModelEngines.mark(llama, ["vllm"]); ModelEngines.mark(vllm, ["vllm"]);
pin("кнопка в странице следует пометкам модели", [llama.on, llama.attrs["aria-pressed"], vllm.on, vllm.attrs["aria-pressed"]], [false, "false", true, "true"]);
ModelEngines.mark(vllm, []);
pin("negative: пометки сняли — кнопка отжата; набора нет — тоже", [vllm.on, vllm.attrs["aria-pressed"], (ModelEngines.mark(llama, null), llama.on)], [false, "false", false]);
// issue #52: the owner's engine note travels with the rows; a hover says the name and the note, by the one rule of engine-note.js.
const NOTED = [
  { id: "llama-server", icon: "🦙", labelKey: "runnerLlama", note: "Runs on the GPU\nand likes long context" },
  { id: "vllm", icon: "⚡", labelKey: "runnerVllm", note: "" },
  { id: "strata", icon: "🧠", labelKey: "runnerStrata" },
];
const notedButtons = ModelEngines.buttonsHtml("m", { m: ["llama-server"] }, NOTED, words, { cls: "b", hook: 'data-t="h"' });
pin("issue #52: кнопка с пометкой движка — имя и пометка в подсказке; пустая пометка и её отсутствие — только имя",
  [...notedButtons.matchAll(/data-model-engine="([a-z-]+)"[^>]*title="([^"]*)"/g)].map((m) => [m[1], m[2]]),
  [["llama-server", "&lt;runnerLlama>\nRuns on the GPU\nand likes long context"], ["vllm", "&lt;runnerVllm>"], ["strata", "&lt;runnerStrata>"]]);
const notedMark = ModelEngines.markHtml("m", { m: ["llama-server", "vllm"] }, NOTED, words);
pin("issue #52: значок с пометкой — имя и пометка; без пометки — только имя",
  [...notedMark.matchAll(/data-t="model-engine" data-t-id="m:([a-z-]+)" title="([^"]*)"/g)].map((m) => [m[1], m[2]]),
  [["llama-server", "&lt;runnerLlama>\nRuns on the GPU\nand likes long context"], ["vllm", "&lt;runnerVllm>"]]);
// issue #143: a runner that describes itself — its row names the word — says that description in the hover until the owner writes his note.
const DESCRIBED = [{ id: "inferssd", icon: "💽", labelKey: "runnerInferssd", noteKey: "runnerInferssdNote" },
  { id: "basalt", icon: "🌋", labelKey: "runnerBasalt", noteKey: "runnerInferssdNote", note: "Mine" }];
const knows = (key) => (key === "runnerInferssdNote" ? "Takes a whole card" : words(key));
const own = (html) => [...html.matchAll(/data-t="model-engine" data-t-id="m:([a-z-]+)" title="([^"]*)"/g)].map((m) => [m[1], m[2]]);
pin("issue #143: значок раннера без пометки владельца — имя и собственное описание движка; пометка владельца — вместо описания",
  own(ModelEngines.markHtml("m", { m: ["inferssd", "basalt"] }, DESCRIBED, knows)),
  [["inferssd", "&lt;runnerInferssd>\nTakes a whole card"], ["basalt", "&lt;runnerBasalt>\nMine"]]);
pin("issue #143: кнопка — то же правило, что значок",
  [...ModelEngines.buttonsHtml("m", { m: ["inferssd"] }, DESCRIBED, knows, { cls: "b", hook: 'data-t="h"' })
    .matchAll(/data-model-engine="([a-z-]+)"[^>]*title="([^"]*)"/g)].map((m) => [m[1], m[2]]),
  [["inferssd", "&lt;runnerInferssd>\nTakes a whole card"], ["basalt", "&lt;runnerBasalt>\nMine"]]);
pin("issue #143 negative: страница, чьи слова описания не знают (/hf со своим словарём), — только имя, а не слово-ключ",
  own(ModelEngines.markHtml("m", { m: ["inferssd"] }, DESCRIBED, (key) => (key === "runnerInferssdNote" ? key : words(key)))),
  [["inferssd", "&lt;runnerInferssd>"]]);
pin("issue #52: строка без словаря по-прежнему не рисует кнопок; пометка не делает мусор строкой реестра",
  [ModelEngines.buttonsHtml("m", E, [], words, { cls: "b", hook: 'data-t="h"' }), ModelEngines.rows([{ id: "x", note: "n" }, null]).length],
  ["", 1]);
if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js model engines OK: настоящий модуль в node, ${pins} пинов значениями`);
'''
node = find_node()
if not node:
    raise SystemExit('node required')
probe = ROOT / 'scripts' / '.probe_model_engines.tmp.mjs'
probe.write_text(PROBE)
try:
    harness = ROOT / 'scripts' / '_js_harness.mjs'
    result = subprocess.run(probe_args(node, harness, probe), cwd=ROOT,
                            env={**os.environ, 'JS_ROOT': str(ROOT / 'static/js'), 'JS_STUBS': 'utils'}, capture_output=True, text=True, timeout=120)
    print(result.stdout, end='')
    print(result.stderr, end='', file=sys.stderr)
finally:
    probe.unlink(missing_ok=True)
raise SystemExit(result.returncode)
