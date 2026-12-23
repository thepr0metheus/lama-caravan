#!/usr/bin/env python3
"""Snapshot of static/js/form.js — the cell form the way the controller reads it.

readConfigForm is the single place where 135 form fields turn into the
config that goes out to /api/config and, from there, into the server's
command line. A bug here is silent: a stray space in the port, "0" instead
of "" on an optional toggle, a previous runner's model stranded in the vLLM
slot. VALUES are pinned:

- port and numbers are trimmed, a checkbox becomes "1"/"0", a missing field
  becomes "";
- an optional toggle is THREE-VALUED: unmarked → "" (even with the checkbox
  on, and whatever the controller's own config says: issue #122), marked as
  stated → the checkbox's own state;
- RUNNER defaults to llama-server, to custom for a command cell, an explicit
  RUNNER wins; a form prefix ("tr-") reads its own fields, not the main ones;
- vllm/whisper/moonshine/translate/command clear MODEL_FILE/MMPROJ/DRAFT (a runner
  whose registry row keeps its model in a field of its own, #440), while
  seamless/transcribe KEEP them — as-is;
- LLAMA_MODELS_DIR: field → state.paths.modelsDir, trailing slashes trimmed;
- badge does NOT escape its text, mbadge escapes title and data-t but not the
  text — as-is (every caller passes its own strings, never user input);
- mcFormatMtime depends on Node's locale — the snapshot runs under en_US/UTC;
- a file only a library holds is a picker row like any other, with a 📚 chip
  naming the library (escaped: the name is the operator's);
- the estimate line names a speculative draft the start loads, as its own part
  of the files and the whole, and says under it what is not counted of it —
  nothing for a draft that is off, "—" for one the library has not (2026-11-07).

The DOM is replaced by a field dict (globalThis.__fields in _js_globals.mjs):
getElementById(id) returns the dict's entry or null, the same as a browser
would for a missing element. The module is loaded FOR REAL (_js_harness.mjs),
together with the real constants/i18n/utils/state/memory/command-preview.

Run: python3 scripts/test_js_form.py
"""
import html as html_lib
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(ROOT))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _contract import Contract  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def english(key):
    """A string of en.js, as the page shows it — read from the file, not copied; a missing word is a failed check, not a crash."""
    import re
    raw = re.search(r'^  ' + key + r': (".*"),$', (ROOT / "static/js/i18n/en.js").read_text(encoding="utf-8"), re.M)
    return json.loads(raw.group(1)) if raw else f"<en.js has no {key}>"


PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
(globalThis.__stubReturns ||= {})["llama-edit.usesLlamaConfig"] = (id) => id === "llama-server" || id === "prism";
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const cst = await import(pathToFileURL(process.env.JS_ROOT + "/constants.js").href);
st.setState({ config: { KV_OFFLOAD: "0" }, paths: { modelsDir: "/srv/models/", llamaHome: "/opt/llama" }, chatTemplates: [], models: [] });
// remote-cells is a stub here; the form's state object is given before the import: the
// cached-models set, and the machine the cell form targets — no cards, no RAM reported until a pin adds them.
const TR_GPUS = [];
const TR_CPU = {};
globalThis.__stubValues = { ...(globalThis.__stubValues || {}),
  "remote-cells.CELL_FORM": { held: { cellId: "", hostId: "", gpuName: "", gpus: TR_GPUS, cpu: TR_CPU },
    openedOn: null, wired: false, cachedModels: new Set(), purging: false,
    // A form that holds no values: its build is read as its fields stand (CellForm.rolesOf, #651 step 5; test_js_remote_cells.py pins it).
    rolesOf: (config) => config,
    // No aliases read, and no engine ID said: the build goes on its engine's first ID (CellForm.catalog, CellForm.engineId).
    catalog: () => null, engineId: () => "" } };
// The editor is stubbed here. The picker carries its compatibility answer into the row.
{
  const reg = JSON.parse(process.env.RUNNERS_JSON);
  const owner = (arch) => reg.find((r) => (r.stArchs || []).includes(String(arch || ""))) || null;
  (globalThis.__stubReturns ||= {})["llama-edit.stOwner"] = owner;
  globalThis.__stubReturns["llama-edit.effectiveRunnerId"] = (pfx) => globalThis.__fields?.[pfx + "RUNNER"]?.value || "llama-server";
  globalThis.__stubReturns["llama-edit.runnerAvailability"] = () => ({ ok: true });
  // The registry the real accessor gives: the form reads which runners ignore the model picker off it.
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => reg;
}
const m = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);
// The alias rule lives with the config rules now (cell-config.js, issue #198): the form's pick and the launch builder write it as one rule.
const cfg = await import(pathToFileURL(process.env.JS_ROOT + "/cell-config.js").href);
const F = (o) => { globalThis.__fields = o; return m.readConfigForm(""); };
// A PORT input stays on the page here on purpose: no form has one any more (a cell's port is its scout's to lease at each
// start), and a config read off a page that still had one must carry none.
const base = { PORT: { value: " 22001 " }, CTX_SIZE: { value: " 8192 " }, MODEL_FILE: { value: "a.gguf" }, MMPROJ_FILE: { value: "mm.gguf" }, SPEC_DRAFT_MODEL_FILE: { value: "d.gguf" },
  ENABLE_MLOCK: { checked: true }, KV_OFFLOAD: { checked: true }, MMAP: { checked: true }, FIT: { checked: false } };
const pick = (c) => ({ HAS_PORT: "PORT" in c, CTX: c.CTX_SIZE, MODEL_FILE: c.MODEL_FILE, MMPROJ_FILE: c.MMPROJ_FILE, DRAFT: c.SPEC_DRAFT_MODEL_FILE, RUNNER: c.RUNNER,
  KIND: c.CELL_KIND, DIR: c.LLAMA_MODELS_DIR, FA: c.ENABLE_MLOCK, KV: c.KV_OFFLOAD ?? null, MMAP: c.MMAP ?? null, FIT: c.FIT ?? null, THREADS: c.THREADS,
  COMMAND: c.COMMAND, VLLM: c.VLLM_MODEL, NAME: c.MODEL_NAME, TRUST: c.TRUST_REMOTE_CODE, SEQS: c.MAX_NUM_SEQS, KVDT: c.KV_CACHE_DTYPE,
  PARSER: c.REASONING_PARSER, TTS: c.TTS_ENGINE, PAGE: c.PAGE_URL, n: Object.keys(c).length + cst.optionalToggleFields.filter((f) => !(f in c)).length });
const out = {
  exports: Object.keys(m).length,
  rc: {
    llama: pick(F(base)),
    dirField: pick(F({ ...base, LLAMA_MODELS_DIR: { value: "/x/y//" } })),
    seamless: pick(F({ ...base, RUNNER: { value: " seamless " } })),
    transcribe: pick(F({ ...base, RUNNER: { value: "transcribe" } })),
    vllm: pick(F({ ...base, RUNNER: { value: "vllm" }, VLLM_MODEL: { value: " org/m " } })),
    vllmTrusted: pick(F({ ...base, RUNNER: { value: "vllm" }, VLLM_MODEL: { value: "org/m" }, TRUST_REMOTE_CODE: { checked: true, value: "on" } })),
    vllmRecipe: pick(F({ ...base, RUNNER: { value: "vllm" }, VLLM_MODEL: { value: "org/m" }, MAX_NUM_SEQS: { value: " 8 " },
      KV_CACHE_DTYPE: { value: " fp8 " }, REASONING_PARSER: { value: " nano_v3 " } })),
    whisper: pick(F({ ...base, RUNNER: { value: "whisper" } })),
    moonshine: pick(F({ ...base, RUNNER: { value: "moonshine" } })),
    translate: pick(F({ ...base, RUNNER: { value: "translate" }, TRANSLATE_MODEL: { value: "facebook/nllb-200-3.3B" } })),
    voiceClone: pick(F({ ...base, RUNNER: { value: "voice-clone" }, TTS_ENGINE: { value: " f5 " } })),
    personaplex: pick(F({ ...base, RUNNER: { value: "personaplex" }, PAGE_URL: { value: " https://personaplex.example.org " } })),
    pageOnLlama: pick(F({ ...base, PAGE_URL: { value: "https://personaplex.example.org" } })),
    pageOnMinicpm: pick(F({ ...base, RUNNER: { value: "minicpm-omni" }, PAGE_URL: { value: "https://personaplex.example.org" } })),
    command: pick(F({ ...base, CELL_KIND: { value: "command" }, COMMAND: { value: " run.sh --x " } })),
    commandRunner: pick(F({ ...base, CELL_KIND: { value: "command" }, RUNNER: { value: "custom-x" } })),
    named: pick(F({ ...base, MODEL_NAME: { value: " gemma " } })),
    namedWhisper: pick(F({ ...base, RUNNER: { value: "whisper" }, MODEL_NAME: { value: "ear" } })),
    empty: pick(F({})),
  },
  tc: { undef: m.toggleChecked("KV_OFFLOAD", {}), blank: m.toggleChecked("KV_OFFLOAD", { KV_OFFLOAD: " " }),
        off: m.toggleChecked("KV_OFFLOAD", { KV_OFFLOAD: "0" }), yes: m.toggleChecked("MMAP", { MMAP: "YES" }),
        nonDefault: m.toggleChecked("ENABLE_MLOCK", {}), stateDefault: m.toggleChecked("KV_OFFLOAD") },
  paths: { qwen: [m.isQwenModelPath("Qwen3-8B.gguf"), m.isQwenModelPath("gemma"), m.isQwenModelPath(null)] },
  classicGone: ["isGemma4ModelPath", "selectedGemma4Mmproj", "setGemma4Mode", "ensureGemma4MtpFields", "setInputValue",
                "maybeAutofillModelHelpers", "maybeAutofillChatTemplate", "renderStaticConfigFields", "renderRaw"]
    .filter((n) => n in m),
  // The family's recommendations left the form with the family's fields (#651): its advice is in flags, placed by alias.
  familyGone: ["getFamilyRecommendations", "familyRecChipHtml"].filter((n) => n in m),
  oc: { noTpl: m.openClawQwenTemplatePath(), exists0: m.openClawQwenTemplateExists() },
  fmt: { badge: m.badge("<b>", "warn"), badgeNoKind: m.badge("x"),
         mbadge: m.mbadge("fault", "T", 'a"<b', "id<1"), mbadgePlain: m.mbadge("ok", "T"),
         label: m.modelOptionLabel({ path: "p.gguf", sizeGb: "4.1", capability: "vision_likely", suggestedMmproj: "mm" }),
         labelText: m.modelOptionLabel({ path: "p", sizeGb: 1 }),
         mtime: [m.mcFormatMtime(0), m.mcFormatMtime(-5), m.mcFormatMtime("x"), m.mcFormatMtime(1700000000), m.mcFormatMtime("1700000000")],
         jobs: { llm: m.jobChips(["llm"]), two: m.jobChips(["asr", "tts"]),
                 none: m.jobChips([]), unknown: m.jobChips(["sorcery"]),
                 compound: m.jobChips(["speech-translate"]) } },
};
globalThis.__fields = { "tr-THREADS": { value: "9" }, THREADS: { value: "1" } };
out.prefixed = m.readConfigForm("tr-").THREADS;
// Issue #127: the threads the compute tiles and the placement map write into the form's hidden field are saved with the cell, as the
// operator's THREADS beside them — an Apply of the cell form keeps both, and the start reads each by its own rule.
globalThis.__fields = { "tr-PLACE_THREADS": { value: " 16 " }, "tr-THREADS": { value: "4" } };
out.placeThreads = (({ PLACE_THREADS, THREADS }) => ({ PLACE_THREADS, THREADS }))(m.readConfigForm("tr-"));
globalThis.__fields = {};
out.placeThreadsNone = m.readConfigForm("tr-").PLACE_THREADS;
// Issue #730: the memory ceiling is read off the form for a build of ANY engine — a built-in form (Basalt), llama.cpp, and a package whose
// start line stands alone (no builtInForm, no launcher). "" is kept as "" (the caravan sizes the ceiling), never "0".
out.ceilingNames = [cst.numericFields.includes(cst.MEMORY_CEILING_FIELD), cst.advancedGroups.find((g) => g.titleKey === "grpScope").fields.includes(cst.MEMORY_CEILING_FIELD)];
out.ceiling = (() => {
  const rows = [{ id: "basalt", start: { fields: ["CTX_SIZE"], builtInForm: true } }, { id: "llama-server", llamaConfig: true },
                { id: "pkgx", start: { fields: ["CTX_SIZE"], extra: false } }];
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => rows;
  const read = (runner, box) => {
    globalThis.__fields = { "tr-RUNNER": { value: runner }, ...(box === null ? {} : { "tr-MEMORY_CEILING_GB": { value: box } }) };
    const config = m.readConfigForm("tr-");
    return Object.hasOwn(config, "MEMORY_CEILING_GB") ? config.MEMORY_CEILING_GB : null;
  };
  const got = { basalt44: read("basalt", " 44 "), basalt40: read("basalt", "40"), basaltEmpty: read("basalt", ""),
    llama: read("llama-server", "44"), pkg44: read("pkgx", " 44 "), pkgEmpty: read("pkgx", ""), pkgNoBox: read("pkgx", null) };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  return got;
})();
out.deepseekDevices = [
  F({ RUNNER: { value: "strata-ds" }, STRATA_DEVICES: { value: " CUDA1 " } }).STRATA_DEVICES,
  F({ RUNNER: { value: "strata-ds" } }).STRATA_DEVICES ?? null,
  F({ RUNNER: { value: "strata" }, STRATA_DEVICES: { value: "CUDA1" } }).STRATA_DEVICES ?? null,
];
const items = [{ dataset: { search: "Qwen3 8B" }, hidden: false }, { dataset: { search: "gemma" }, hidden: false }, { dataset: {}, hidden: false }];
m.mcFilterList({ children: items }, "QWEN"); out.filter = { q: items.map((i) => i.hidden) };
m.mcFilterList({ children: items }, ""); out.filter.blank = items.map((i) => i.hidden);
// The HF link of the model picker's field: a plain link to the caravan's HF page, in this tab (2026-10-17: "HF ↗" in a window of its own
// took the unsaved form away or left a tab behind; no target, no arrow). Drawn for the MODEL_FILE field of a repository path only.
{
  const keep = document.createElement, keepCss = globalThis.CSS;
  globalThis.CSS = { escape: (x) => String(x) };
  document.createElement = (tag) => ({ tag, style: {}, dataset: {}, children: [], appendChild(c) { this.children.push(c); }, addEventListener(ev, fn) { (this.listeners ||= {})[ev] = fn; } });
  const trigger = { innerHTML: "", children: [], appendChild(c) { this.children.push(c); } };
  const wrap = { classList: { contains: (c) => c === "mc-wrap" }, querySelector: (sel) => (sel === ".mc-trigger" ? trigger : null) };
  const draw = (id, value) => { trigger.children.length = 0; m.mcUpdateTrigger({ id, value, previousElementSibling: wrap }); return trigger.children.find((c) => c.tag === "a") || null; };
  const link = draw("tr-MODEL_FILE", "Qwen3-GGUF/Qwen/Q4_K_M/x.gguf");
  let stopped = 0; link.listeners.click({ stopPropagation() { stopped += 1; } });
  out.hfLink = { href: link.href, text: link.textContent, target: link.target ?? null, rel: link.rel ?? null, cls: link.className, title: link.title, stopped,
                 other: draw("tr-MMPROJ_FILE", "Qwen3-GGUF/Qwen/Q4_K_M/x.gguf") !== null, flat: draw("tr-MODEL_FILE", "plain.gguf") !== null, empty: draw("tr-MODEL_FILE", "") !== null };
  document.createElement = keep; globalThis.CSS = keepCss;
}
// The searchable list says what its select holds, whoever wrote it (#750): a press in it, the form (remote-cells.js CellForm.set), somebody else's save. The
// select is hidden under it, so a button left with the former file showed the projector another person had already taken away.
{
  const keep = document.createElement;
  const make = (tag) => {
    const el = { tag, id: "", className: "", dataset: {}, style: {}, attrs: {}, children: [], heard: {}, value: "", html: "", get innerHTML() { return el.html; }, set innerHTML(html) { el.html = html; el.children = []; },
      setAttribute(name, word) { el.attrs[name] = word; }, appendChild(one) { el.children.push(one); return one; }, cloneNode: () => ({ ...el }),
      addEventListener(name, fn) { (el.heard[name] ||= []).push(fn); }, dispatchEvent(event) { for (const fn of el.heard[event.type] || []) fn(event); return true; },
      classList: { contains: (one) => el.className.split(" ").includes(one), toggle: (one, on) => { el.className = [...el.className.split(" ").filter((name) => name !== one), ...(on ? [one] : [])].join(" "); }, add: (one) => el.classList.toggle(one, true) },
      within: () => el.children.flatMap((one) => [one, ...one.within()]),
      querySelectorAll: (one) => el.within().filter((inner) => inner.classList.contains(one.slice(1))),
      querySelector: (one) => (one.startsWith(".mc-item[") ? el.querySelectorAll(".mc-item").find((row) => row.dataset.value === one.match(/data-value=["']([^"']*)["']/)[1])
        : one.startsWith(".mc-item-") ? named(el, one.slice(1)) : el.querySelectorAll(one)[0]) || null };
    return el;
  };
  // A row is written as markup: what the list asks of it is the piece with a class, and the button takes a copy of the piece.
  const named = (el, cls) => { const found = new RegExp(`class="${cls}[^"]*"[^>]*>([\\s\\S]*)`).exec(el.html); if (!found) return null; const one = make("span"); one.className = cls; one.html = found[1]; one.textContent = found[1].replace(/<\/span>[\s\S]*/, "").replace(/<[^>]*>/g, ""); return one; };
  document.createElement = make;
  const select = make("select");
  Object.assign(select, { id: "tr-MMPROJ_FILE", value: "m/p.gguf", parentNode: { insertBefore: (wrap) => { select.previousElementSibling = wrap; } } });
  m.makeModelCombobox(select);
  m.updateModelComboboxItems(select, [{ value: "", label: "Text only" }, { value: "m/p.gguf", kind: "mmproj" }, { value: "m/q.gguf", kind: "mmproj" }], "m/p.gguf");
  const wrap = select.previousElementSibling, button = wrap.querySelector(".mc-trigger");
  const shown = () => [button.within().map((one) => one.html).join(" ").match(/Text only|[pqx]\.gguf/)?.[0] ?? null, wrap.querySelectorAll(".mc-item").filter((row) => row.classList.contains("selected")).map((row) => row.dataset.value)];
  const written = (word) => { select.value = word; select.dispatchEvent(new Event("change", { bubbles: true })); return shown(); };
  const opened = shown(), heard = [];
  select.addEventListener("change", () => heard.push(select.value));
  out.comboFollows = { opened, written: ["", "m/q.gguf", "m/x.gguf"].map(written), pressed: (m.mcSelectItem(select, "m/p.gguf"), shown()), heard };
  document.createElement = keep;
}
// The rows of every package with a table (issue #440): one code over the registry's `table` and `onDisk`, not a code a runner — a row a
// word, standing on its folder of the library, named by the table and the row; its size is the library's row of that folder; a word whose
// folders the controller's library does not hold whole is dimmed, on every form. Moonshine's languages are rows of its table like any
// other: no copy of them in the page, no `moonshine/<language>`, no row "on the disk" by a promise. A runner that ignores the picker (the
// voice clone, `sharedPicker: "ignored"`) offers its table nowhere, and a folder a table names is no checkpoint of the list.
{
  const saved = st.state;
  st.setState({ ...st.state, runners: JSON.parse(process.env.RUNNERS_JSON),
    onDisk: { whisper: ["small"], moonshine: ["es"], translate: ["facebook/nllb-200-3.3B"], "voice-clone": ["xtts"] },
    artifacts: [{ path: "nllb-200-3.3B/facebook/default", name: "nllb-200-3.3B", kind: "translate", runner: "translate", word: "facebook/nllb-200-3.3B", sizeGb: 17.6, mtime: 5 },
                { path: "faster-whisper-small/Systran/default", name: "faster-whisper-small", kind: "whisper", runner: "whisper", word: "small", sizeGb: 0.5, mtime: 4 },
                { path: "Qwen3-8B/Qwen/BF16", name: "Qwen3-8B", kind: "safetensors", format: "BF16", sizeGb: 16 }] });
  const rows = (pfx) => m.ModelChoices.items(pfx, []).filter((c) => c.kind === "table");
  const seen = rows("");
  out.tableCounts = seen.reduce((n, c) => ({ ...n, [c.runner]: (n[c.runner] || 0) + 1 }), {});
  out.tableRows = ["faster-whisper-small/Systran/default", "faster-whisper-tiny/Systran/default", "small-streaming-es/moonshine-ai/quantized_26_08_24",
                   "medium-streaming-en/moonshine-ai/quantized_26_11_02", "nllb-200-3.3B/facebook/default", "nllb-200-distilled-600M/facebook/default"]
    .map((path) => seen.find((c) => c.value === path)).map((c) => c && [c.runner, c.word, c.label, c.sizeGb ?? null, c.onDisk]);
  out.tableRowsRemote = JSON.stringify(rows("tr-").map((c) => c.onDisk)) === JSON.stringify(seen.map((c) => c.onDisk));
  out.tableNotSt = m.ModelChoices.items("", []).filter((c) => c.kind === "st").map((c) => c.value);
  out.tableValuesOfBefore = m.ModelChoices.items("", []).filter((c) => /^(moonshine|whisper|translate)\//.test(String(c.value))).length;
  st.setState(saved);
}
// The rows of a table as the picker draws them (issue #440): the table's name and the row's label, its folder under it, the mark and the
// jobs of its runner as the registry's row says them; dimmed while the controller's library does not hold its word whole.
{
  const kids = [];
  const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
  const trigger = { innerHTML: "", appendChild() {} };
  const wrap = { classList: { contains: (c) => c === "mc-wrap" },
                 querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
  const saved = st.state;
  st.setState({ ...st.state, runners: JSON.parse(process.env.RUNNERS_JSON) });
  const made = document.createElement;
  document.createElement = () => { const el = { className: "", dataset: {}, style: {}, added: [], setAttribute() {}, addEventListener() {},
                                                appendChild() {}, innerHTML: "", textContent: "" };
                                   el.classList = { add: (c) => el.added.push(c) }; return el; };
  m.updateModelComboboxItems({ previousElementSibling: wrap, value: "" }, [
    { value: "small-streaming-es/moonshine-ai/quantized_26_08_24", kind: "table", runner: "moonshine", word: "es", label: "Moonshine · es", onDisk: true },
    { value: "nllb-200-3.3B/facebook/default", kind: "table", runner: "translate", word: "facebook/nllb-200-3.3B", label: "NLLB · 3.3B", sizeGb: 17.6, onDisk: false }], "");
  document.createElement = made;
  st.setState(saved);
  const one = (h, re) => (h.match(re) || [])[1] ?? null;
  out.tableDrawn = kids.map((el) => [one(el.innerHTML, /<span class="mc-item-name">([^<]*)<\/span>/), one(el.innerHTML, /<div class="mc-item-path">([^<]*)<\/div>/),
    [...el.innerHTML.matchAll(/data-t="model-job-([^"]*)"/g)].map((f) => f[1]), one(el.innerHTML, /<span class="mc-runners"[^>]*>([^<]*)</),
    one(el.innerHTML, /<span class="mc-item-size">([^<]*)<\/span>/), el.added.includes("mc-dim"), el.dataset.search]);
}
// A Qwen4 build in the picker (#562): its row of the models list says its runner, the choice carries it, and the drawn row wears that
// runner's mark alone — not llama.cpp's and vLLM's, which every other GGUF row of the list wears.
{
  const kids = [];
  const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
  const wrap = { classList: { contains: (c) => c === "mc-wrap" },
                 querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? { innerHTML: "", appendChild() {} } : null) };
  const saved = st.state;
  st.setState({ ...st.state, runners: JSON.parse(process.env.RUNNERS_JSON), artifacts: [] });
  const items = m.ModelChoices.items("", [JSON.parse(process.env.BUILD_ROW_JSON), { kind: "model", path: "Qwen3-GGUF/Qwen/Q4_K_M/x.gguf" }])
    .filter((c) => c.kind === "model");
  out.buildChoice = items.map((c) => [c.value, c.runner ?? null]);
  const made = document.createElement;
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {} }, setAttribute() {}, addEventListener() {},
                                    appendChild() {}, innerHTML: "", textContent: "" });
  m.updateModelComboboxItems({ previousElementSibling: wrap, value: "" }, items, "");
  document.createElement = made;
  st.setState(saved);
  out.buildDrawn = kids.map((el) => {
    const [, title, marks] = el.innerHTML.match(/<span class="mc-runners" title="([^"]*)">(.*?)<\/span><span class="mc-item-name">/s) || [];
    return [title ?? null, (marks ?? "").replace(/<[^>]*>/g, "")];
  });
}
// The files the three lists hold when they are drawn again: the lists' own words, and no word of a config behind them (#750).
{
  const saved = st.state;
  st.setState({ ...st.state, config: { MODEL_FILE: "cfg.gguf", MMPROJ_FILE: "cfg-mm.gguf", SPEC_DRAFT_MODEL_FILE: "cfg-d.gguf" } });
  const keep = globalThis.__fields;
  globalThis.__fields = { "tr-MODEL_FILE": { value: "", dataset: {} }, "tr-MMPROJ_FILE": { value: "" }, "tr-SPEC_DRAFT_MODEL_FILE": { value: "x-d.gguf" } };
  { const was = st.topology; st.setTopology({ ...(was || {}), modelRatings: { rated: 5, other: -2 } });
    out.ratedChoices = m.ModelChoices.items("", [{ kind: "model", path: "rated/a/Q4/m.gguf" }, { kind: "model", path: "plain/a/Q4/m.gguf" }, { kind: "model", path: "loose.gguf" }]).filter((c) => c.kind === "model").map((c) => [c.value, c.rating]);
    st.setTopology(was); }
  out.choice = { normal: m.modelChoiceOf("tr-") };
  globalThis.__fields["tr-MODEL_FILE"].value = "own.gguf";
  out.choice.own = m.modelChoiceOf("tr-").model;
  {
    // Three empty lists over a saved cell's config, over none, and a form with no lists at all.
    const form = globalThis.__fields;
    globalThis.__fields = { "tr-MODEL_FILE": { value: "", dataset: {} }, "tr-MMPROJ_FILE": { value: "" }, "tr-SPEC_DRAFT_MODEL_FILE": { value: "" } };
    (globalThis.__stubReturns ||= {})["remote-cells.formConfigOf"] = (pfx) => (pfx === "tr-" ? { MODEL_FILE: "cell.gguf", MMPROJ_FILE: "cell-mm.gguf", SPEC_DRAFT_MODEL_FILE: "cell-d.gguf" } : null);
    const saved = m.modelChoiceOf("tr-");
    delete globalThis.__stubReturns["remote-cells.formConfigOf"];
    out.choice.empty = [saved, m.modelChoiceOf("tr-"), m.modelChoiceOf("no-")].map((one) => Object.values(one).join("|"));
    globalThis.__fields = form;
  }
  {
    // The list of chat templates marks the one the field holds, not the controller's default.
    const form = globalThis.__fields, was = st.state, list = { innerHTML: "" }, field = { value: "" };
    st.setState({ ...st.state, chatTemplates: [{ path: "/t/a.jinja" }], config: { CHAT_TEMPLATE_FILE: "/t/a.jinja" } });
    globalThis.__fields = { "tr-chatTemplateFileOptions": list, "tr-CHAT_TEMPLATE_FILE": field };
    const marked = () => { m.renderChatTemplateOptions("tr-"); return />([^<]*a\.jinja[^<]*)</.exec(list.innerHTML)[1] !== "/t/a.jinja"; };
    const empty = marked(); field.value = "/t/a.jinja";
    out.choice.template = [empty, marked()];
    globalThis.__fields = form; st.setState(was);
  }
  globalThis.__fields = keep;
  st.setState(saved);
}
cst.dirtyOptionalToggles.add("FIT"); out.dirtyFit = pick(F(base)).FIT; cst.dirtyOptionalToggles.delete("FIT");
st.setState({ ...st.state, chatTemplates: [{ name: "OpenClaw Qwen", path: "/t/oq.jinja" }],
  models: [{ path: "a.gguf", suggestedMmproj: "mm-a.gguf" }], config: { ...st.state.config, MODEL_FILE: "a.gguf" } });
out.oc.withTpl = m.openClawQwenTemplatePath(); out.oc.exists1 = m.openClawQwenTemplateExists();
out.byPath = [...m.modelsByPath().keys()];
// 🎓 beside CTX_SIZE — the trained window in one press.
st.setState({ ...st.state, models: [{ path: "a.gguf", ggufMeta: { contextLength: 262144 } }] });
globalThis.__fields = { "te-MODEL_FILE": { value: "a.gguf" }, "te-CTX_SIZE": { value: "", placeholder: "", dataset: {} } };
out.ctxNative = { gguf: m.ctxNativeFor("te-") };
globalThis.__fields = { "te-MODEL_FILE": { value: "a.gguf" }, "te-CTX_SIZE": { value: "", placeholder: "4096", dataset: { trained: "131072" } } };
out.ctxNative.ggufWins = m.ctxNativeFor("te-");
globalThis.__fields = { "te-MODEL_FILE": { value: "elsewhere.gguf" }, "te-CTX_SIZE": { value: "", placeholder: "4096", dataset: { trained: "131072" } } };
out.ctxNative.running = m.ctxNativeFor("te-");
globalThis.__fields = { "te-MODEL_FILE": { value: "" }, "te-CTX_SIZE": { value: "", placeholder: "4096", dataset: {} } };
out.ctxNative.placeholder = m.ctxNativeFor("te-");
globalThis.__fields = { "te-CTX_SIZE": { value: "", placeholder: "", dataset: {} } };
out.ctxNative.unknown = m.ctxNativeFor("te-");
out.ctxNative.state = [m.ctxNativeButtonState(262144, ""), m.ctxNativeButtonState(262144, "262144"),
                       m.ctxNativeButtonState(0, "5"), m.ctxNativeButtonState(32768, "32768").label];
globalThis.__fields = { "te-MODEL_FILE": { value: "a.gguf" }, "te-CTX_SIZE": { value: "100000", placeholder: "", dataset: {} } };
out.ctxNative.apply = [m.applyCtxNative("te-"), globalThis.__fields["te-CTX_SIZE"].value];
globalThis.__fields = { "te-CTX_SIZE": { value: "100000", placeholder: "", dataset: {} } };
out.ctxNative.applyNothing = [m.applyCtxNative("te-"), globalThis.__fields["te-CTX_SIZE"].value];
// The picker row of a file only a library holds — a fake list, the real renderer.
{
  const kids = [];
  const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
  const trigger = { innerHTML: "", appendChild() {} };
  const wrap = { classList: { contains: (c) => c === "mc-wrap" },
                 querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
  const made = document.createElement;
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {} }, setAttribute() {},
                                    addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
  m.updateModelComboboxItems({ previousElementSibling: wrap, value: "" }, [
    { value: "M/a/Q4/m-Q4.gguf", kind: "model", sizeGb: 4, libraryOnly: true, store: { id: "lib-a", name: "N<AS" } },
    { value: "M/a/Q8/m-Q8.gguf", kind: "model", sizeGb: 8 }], "");
  document.createElement = made;
  const lib = (h) => (h.match(/<span class="mbadge mbadge-lib"[^>]*>[^<]*<\/span>/) || [null])[0];
  out.libRows = kids.map((el) => ({ lib: lib(el.innerHTML), llama: el.innerHTML.includes("🦙") }));
}
// A package named after the base model whose repository says Coder: its row wears the word (the owner, 2026-10-18: "I do not see the Coder
// model for Strata" — it stood in the grey folder line only).
{
  const kids = [];
  const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
  const trigger = { innerHTML: "", appendChild() {} };
  const wrap = { classList: { contains: (c) => c === "mc-wrap" },
                 querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
  const made = document.createElement;
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {} }, setAttribute() {},
                                    addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
  m.updateModelComboboxItems({ previousElementSibling: wrap, value: "" }, [
    { value: "Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF/ISTA-DASLab/IQ1_M/Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf", kind: "model", sizeGb: 54.4 },
    { value: "Qwen3.8-Flash-Next-GSQ-RCO-GGUF/ISTA-DASLab/IQ2_XS/Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf", kind: "model", sizeGb: 63.3 },
    { value: "Qwen3-Coder-30B-A3B-Instruct-GGUF/unsloth/Q4_K_M/Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf", kind: "model", sizeGb: 17.3 },
    { value: "Foo-Coder-GGUF/a/Q4/foo-Q4.gguf", kind: "model", missing: true },
    { value: "Foo-Coder-GGUF/a/Q4/asr-Q4.gguf", kind: "model", sttVariant: "ctc", sizeGb: 1 }], "");
  document.createElement = made;
  const repo = (h) => (h.match(/<span class="mbadge mbadge-repo"[^>]*>[^<]*<\/span>/) || [null])[0];
  out.repoRows = kids.map((el) => repo(el.innerHTML));
}
// #363: a folder's job chip is the word of the package that claims its architecture (`stArchs`, `jobs` of the registry rows the page
// holds); one no package claims is a chat (vLLM); the rows not in the page — no chip at all, not a chat by a guess.
{
  const drawn = (runners) => {
    const kids = [];
    const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
    const trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap" },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    const saved = st.state;
    st.setState({ ...st.state, runners });
    const made = document.createElement;
    document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {} }, setAttribute() {},
                                      addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
    m.updateModelComboboxItems({ previousElementSibling: wrap, value: "" }, [
      { value: "Qwen3-TTS/Qwen/SAFETENSORS", kind: "st", stName: "Qwen3-TTS", stArch: "qwen3_tts" },
      { value: "seamless/facebook/SAFETENSORS", kind: "st", stName: "seamless", stArch: "seamless_m4t_v2" },
      { value: "Qwen3/Qwen/SAFETENSORS", kind: "st", stName: "Qwen3", stArch: "qwen3" }], "");
    document.createElement = made;
    st.setState(saved);
    return kids.map((el) => [...el.innerHTML.matchAll(/mbadge-job" data-t="model-job-([^"]*)"/g)].map((found) => found[1]));
  };
  out.folderJobs = [drawn(JSON.parse(process.env.RUNNERS_JSON)), drawn(undefined)];
}
// The picker as a whole: renderModelSelects carries a library row's place onto
// the model, projector and draft pickers alike.
{
  const fakeSelect = () => {
    const kids = [];
    const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
    const trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    return { kids, sel: { value: "", dataset: {}, innerHTML: "", appendChild() {}, previousElementSibling: wrap } };
  };
  const [pm, pp, pd] = [fakeSelect(), fakeSelect(), fakeSelect()];
  const lib = { id: "lib-a", name: "NAS" };
  st.setState({ ...st.state, config: {}, models: [
    { path: "L/a/Q4/lib-Q4.gguf", kind: "model", sizeGb: 4, libraryOnly: true, store: lib },
    { path: "L/a/Q4/loc-Q4.gguf", kind: "model", sizeGb: 4 },
    { path: "L/a/Q4/mmproj-lib.gguf", kind: "mmproj", sizeGb: 1, libraryOnly: true, store: lib },
    { path: "L/a/Q4/mtp-lib.gguf", kind: "draft", sizeGb: 1, libraryOnly: true, store: lib }] });
  globalThis.__fields = { MODEL_FILE: pm.sel, MMPROJ_FILE: pp.sel, SPEC_DRAFT_MODEL_FILE: pd.sel };
  (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => [];
  const made = document.createElement;
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {}, toggle() {} }, setAttribute() {},
                                    addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
  // The insight panels after the pickers want a real page; the pickers are drawn by then.
  try { m.renderModelSelects(""); } catch (e) { out.pickerMapError = String((e && e.message) || e); }
  document.createElement = made;
  const rows = (p) => p.kids.filter((el) => String(el.dataset.value || "").startsWith("L/"))
    .map((el) => [el.dataset.value, el.innerHTML.includes('data-t="model-in-library"')]);
  out.pickerMap = { model: rows(pm), mmproj: rows(pp), draft: rows(pd) };
}
// A safetensors folder is offered where the form's machine reads the
// controller's models tree — asked of remote-cells, the one place that knows.
{
  const pickFor = (reads) => {
    const kids = [];
    const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
    const trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    st.setState({ ...st.state, config: {}, models: [], artifacts: [
      { path: "org/Qwen-ST", name: "Qwen-ST", sizeGb: 16, format: "safetensors", arch: "qwen2" },
      { path: "seam/FP32", name: "seamless-m4t-v2-large", sizeGb: 9, format: "FP32", arch: "seamless_m4t_v2" }] });
    const other = () => {
      const l = { innerHTML: "", appendChild() {} }, tr = { innerHTML: "", appendChild() {} };
      return { value: "", dataset: {}, innerHTML: "", appendChild() {},
               previousElementSibling: { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                                         querySelector: (q) => (q === ".mc-list" ? l : q === ".mc-trigger" ? tr : null) } };
    };
    globalThis.__fields = { "tr-MODEL_FILE": { value: "", dataset: {}, innerHTML: "", appendChild() {}, previousElementSibling: wrap },
                            "tr-MMPROJ_FILE": other(), "tr-SPEC_DRAFT_MODEL_FILE": other() };
    (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => [];
    globalThis.__stubReturns["remote-cells.formOnControllerMachine"] = (pfx) => (pfx === "tr-" ? reads : true);
    const made = document.createElement;
    document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {}, toggle() {} }, setAttribute() {},
                                      addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
    try { m.renderModelSelects("tr-"); } catch (e) { out.stPickError = String((e && e.message) || e); }
    document.createElement = made;
    delete globalThis.__stubReturns["remote-cells.formOnControllerMachine"];
    return [kids.some((el) => el.dataset.value === "org/Qwen-ST"), kids.some((el) => el.dataset.value === "seam/FP32")];
  };
  out.stRows = [pickFor(true), pickFor(false)];
}
// A split GGUF is one choice — its first part; Strata's second part sat in the
// picker as a llama.cpp model of its own (1.3.512).
{
  const kids = [];
  const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
  const trigger = { innerHTML: "", appendChild() {} };
  const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                 querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
  const other = () => {
    const l = { innerHTML: "", appendChild() {} }, tr = { innerHTML: "", appendChild() {} };
    return { value: "", dataset: {}, innerHTML: "", appendChild() {},
             previousElementSibling: { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                                       querySelector: (q) => (q === ".mc-list" ? l : q === ".mc-trigger" ? tr : null) } };
  };
  const saved = st.state;
  st.setState({ ...st.state, config: {}, artifacts: [], models: [
    { path: "S/a/IQ2/S-IQ2-00001-of-00002.gguf", kind: "model", sizeGb: 68, parts: 2, partsFound: 2, ggufMeta: { architecture: "qwen4exp" } },
    { path: "S/a/IQ2/S-IQ2-00002-of-00002.gguf", kind: "model", sizeGb: 29, ggufMeta: {} },
    { path: "O/a/Q8/one-00001-of-00001.gguf", kind: "model", sizeGb: 1, parts: 1, partsFound: 1, ggufMeta: { architecture: "llama" } },
    { path: "W/a/Q4/whole-Q4.gguf", kind: "model", sizeGb: 4, ggufMeta: { architecture: "llama" } },
    { path: "H/a/Q8/half-00001-of-00003.gguf", kind: "model", sizeGb: 5, parts: 3, partsFound: 1, ggufMeta: { architecture: "llama" } }] });
  globalThis.__fields = { "tr-MODEL_FILE": { value: "", dataset: {}, innerHTML: "", appendChild() {}, previousElementSibling: wrap },
                          "tr-MMPROJ_FILE": other(), "tr-SPEC_DRAFT_MODEL_FILE": other(),
                          "tr-RUNNER": { value: "llama-server" } };
  (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => [
    { id: "llama-server", artifacts: ["llm-gguf"] }, { id: "strata", artifacts: ["strata-gguf"], ggufArchs: ["qwen4exp"] }];
  const former = globalThis.__stubReturns["llama-edit.runnerAvailability"];
  globalThis.__stubReturns["llama-edit.runnerAvailability"] = (runner, pfx, path, rowOf) => ({
    ok: runner.id === "llama-server" && pfx === "tr-" && rowOf(path)?.path === path && !path.startsWith("H/")
  });
  const made = document.createElement;
  document.createElement = () => { const cls = new Set();
    return { className: "", dataset: {}, style: {}, cls, classList: { add: (c) => cls.add(c), toggle() {} }, setAttribute() {},
             addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" }; };
  try { m.renderModelSelects("tr-"); } catch (e) { out.splitError = String((e && e.message) || e); }
  document.createElement = made;
  globalThis.__stubReturns["llama-edit.runnerAvailability"] = former;
  st.setState(saved);
  out.splitRows = kids.map((el) => [el.dataset.value, !!(el.cls && el.cls.has("mc-dim"))])
    .filter(([v]) => /^(S|W|O|H)\//.test(v));
  out.splitSizes = kids.filter((el) => /^(S|W|O|H)\//.test(el.dataset.value))
    .map((el) => [el.dataset.value, (/class="mc-item-size">([^<]*)</.exec(el.innerHTML || "") || [])[1] ?? null]);
}
// A saved model missing from the library stays selected during a redraw.
{
  const drawTr = () => {
    const kids = [];
    const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
    const trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    const other = () => {
      const l = { innerHTML: "", appendChild() {} }, tr = { innerHTML: "", appendChild() {} };
      return { value: "", dataset: {}, innerHTML: "", appendChild() {},
               previousElementSibling: { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                                         querySelector: (q) => (q === ".mc-list" ? l : q === ".mc-trigger" ? tr : null) } };
    };
    const saved = st.state;
    st.setState({ ...st.state, config: { MODEL_FILE: "gone/q/absent.gguf" }, artifacts: [],
                  models: [{ path: "x/q/x.gguf", kind: "model", sizeGb: 4 }] });
    const opts = [];
    globalThis.__fields = { "tr-MODEL_FILE": { value: "gone/q/absent.gguf", dataset: {}, innerHTML: "",
                                               appendChild: (o) => opts.push([o.value, o.selected]), previousElementSibling: wrap },
                            "tr-MMPROJ_FILE": other(), "tr-SPEC_DRAFT_MODEL_FILE": other() };
    (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => [];
    globalThis.__stubReturns["remote-cells.formOnControllerMachine"] = () => true;
    const made = document.createElement;
    document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {}, toggle() {} }, setAttribute() {},
                                      addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
    try { m.renderModelSelects("tr-"); } catch (e) { out.redrawError = String((e && e.message) || e); }
    document.createElement = made;
    delete globalThis.__stubReturns["remote-cells.formOnControllerMachine"];
    st.setState(saved);
    return [kids.some((el) => el.dataset.value === "gone/q/absent.gguf"), opts[0] || null];
  };
  out.redraw = drawTr();
}
// A cell without a saved model has no estimate, even when the controller has a default model.
{
  const saved = st.state;
  st.setState({ ...st.state, config: { MODEL_FILE: "big.gguf" },
    models: [{ path: "big.gguf", sizeGb: 29.8, capability: "vision_likely", ggufMeta: { blockCount: 60 } }] });
  const keep = globalThis.__fields;
  TR_GPUS.push({ index: 0, name: "Card", memoryTotalMiB: 32768, memoryFreeMiB: 32768, memoryUsedMiB: 0 });
  const box = { innerHTML: "", querySelector: () => null, querySelectorAll: () => [] }, aside = { innerHTML: "" };
  globalThis.__fields = { "tr-modelInsight": box, "tr-asideVramBar": aside,
    "tr-MODEL_FILE": { value: "", dataset: {} }, "tr-MMPROJ_FILE": { value: "" } };
  const draw = () => {
    box.innerHTML = "stale"; aside.innerHTML = "stale";
    try { m.renderModelInsight("tr-"); } catch (e) { return "threw: " + String((e && e.message) || e); }
    return [box.innerHTML.includes("29.8 GB"), box.innerHTML.includes("chooseProjectorHint") || box.innerHTML.includes("multimodal"),
            box.innerHTML === "", aside.innerHTML.includes("aside-vram-empty"), aside.innerHTML === "stale", aside.innerHTML.includes("Batch size unknown")];
  };
  globalThis.__stubReturns["remote-cells.formConfigOf"] = () => ({ MODEL_FILE: "" });
  out.modelEstimate = { empty: draw() };
  globalThis.__stubReturns["remote-cells.formConfigOf"] = () => ({ MODEL_FILE: "big.gguf" });
  globalThis.__fields["tr-MODEL_FILE"].value = "big.gguf";
  out.modelEstimate.saved = draw();
  delete globalThis.__stubReturns["remote-cells.formConfigOf"];
  TR_GPUS.length = 0;
  globalThis.__fields = keep;
  st.setState(saved);
}
// The estimate bar of a runner that is not llama's, with a model chosen — the
// live defect: renderModelInsight drew llama's sum for every runner, and a Strata
// cell read "37.2 GB, won't fit" on the card it runs on. The registry is the
// server's (its VRAM plan); form and memory are real.
{
  const saved = st.state, keep = globalThis.__fields;
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  const first = "Q/I/IQ2_XS/q-00001-of-00002.gguf";
  st.setState({ ...st.state, config: {}, models: [{ path: first, sizeGb: 36.53,
    ggufMeta: { blockCount: 48, embeddingLength: 2048, headCount: 16, headCountKv: 2 } }] });
  const card = { index: 0, name: "Card", memoryTotalMiB: 32607, memoryFreeMiB: 13926, memoryUsedMiB: 18681 };
  TR_GPUS.push(card);
  const box = { innerHTML: "", querySelector: () => null, querySelectorAll: () => [] }, aside = { innerHTML: "" };
  const draw = (runner) => {
    globalThis.__fields = { "tr-modelInsight": box, "tr-asideVramBar": aside, "tr-RUNNER": { value: runner },
      "tr-MODEL_FILE": { value: first, dataset: {} }, "tr-MMPROJ_FILE": { value: "" }, "tr-CTX_SIZE": { value: "131072" },
      "tr-BATCH_SIZE": { value: "1024" }, "tr-ENV": { value: "" } };
    aside.innerHTML = "stale";
    try { m.renderModelInsight("tr-"); } catch (e) { return "threw: " + String((e && e.message) || e); }
    const h = aside.innerHTML;
    return { wontFit: h.includes("won't fit"), plan: h.includes('class="aside-vram-plan"'),
             add: (h.match(/≈ <strong>([^<]+)<\/strong>/) || [])[1] || null };
  };
  out.planBar = { strata: draw("strata"), vllm: draw("vllm"), llama: draw("llama-server") };
  // The same runner with a checkpoint that fits the card's reservation (10 GB of 28.7): no line about the weights.
  st.setState({ ...st.state, models: [{ ...st.state.models[0], sizeGb: 10 }] });
  out.planBar.vllmFits = draw("vllm");
  st.setState({ ...st.state, models: [{ ...st.state.models[0], sizeGb: 36.53 }] });
  card.memoryFreeMiB = 5632;
  out.planBar.strataShort = draw("strata");
  TR_GPUS.length = 0;
  // The bar's own options: an exact rule overflows at once, an estimate gets 1 GB
  // of grace; the start's cards alone; its note escaped.
  TR_GPUS.push({ index: 0, memoryTotalMiB: 32768, memoryFreeMiB: 5632 }, { index: 1, memoryTotalMiB: 16384, memoryFreeMiB: 16384 });
  const bar = (opts) => {
    globalThis.__fields = { "tr-asideVramBar": aside };
    m.renderAsideVramBar("tr-", 6, true, opts);
    const h = aside.innerHTML;
    return { wontFit: h.includes("won't fit"), total: (h.match(/free \/ ([^<]+)<\/span>/) || [])[1] || null,
             note: (h.match(/<div class="aside-vram-plan">([^<]*)<\/div>/) || [])[1] ?? null };
  };
  out.barOptions = { hard: bar({ hard: true, cards: [0], vramNote: "<b>x</b>" }), grace: bar({ cards: [0] }), all: bar(undefined) };
  // What the cell takes is not known (memory.js computeFitRuntimeGb answers null, #418): the bar says so above the pools, which it still
  // draws. A 0 is a cell that adds nothing; no size with nothing to draw (allowEmpty off) asks for a model, as before.
  const told = (size, allowEmpty, opts) => {
    globalThis.__fields = { "tr-asideVramBar": aside };
    m.renderAsideVramBar("tr-", size, allowEmpty, opts);
    const h = aside.innerHTML;
    return { unknown: (h.match(/<div class="aside-vram-empty" data-t="cell-remote-estimate-unknown">([^<]*)<\/div>/) || [])[1] ?? null,
             pools: h.includes('class="aside-pool"'), add: (h.match(/≈ <strong>([^<]+)<\/strong>/) || [])[1] || null,
             select: (h.match(/<span class="aside-vram-empty">([^<]*)<\/span>/) || [])[1] ?? null };
  };
  out.barUnknown = { unknown: told(null, true), zero: told(0, true), select: told(null, false),
                     // Why it is not known, said by the caller where the library's reason is not the one (a Qwen4 build: its card is weighed
                     // at the start, #547): drawn in place of the library's words; a size that is known draws no such line, whatever is said.
                     said: told(null, true, { unknown: "<b>start</b> weighs" }), saidKnown: told(0, true, { unknown: "<b>start</b> weighs" }) };
  // A cell that RUNS holds its memory already: it is drawn as "this cell", carved out of what is in use (cellHolds, memory.js — the
  // one place that reads it), and nothing is added on top — the same 6 GB on 5.5 free (by the exact rule) would not fit a cell that is not there yet.
  const running = (slot) => {
    globalThis.__stubReturns["llama-edit._commandCellSlot"] = () => slot;
    globalThis.__fields = { "tr-asideVramBar": aside };
    m.renderAsideVramBar("tr-", 6, true, { cards: [0], hard: true });
    const h = aside.innerHTML;
    delete globalThis.__stubReturns["llama-edit._commandCellSlot"];
    return { wontFit: h.includes("won't fit"), mine: (h.match(/class="aside-pool-mine">this cell <strong>([^<]+)<\/strong>/) || [])[1] ?? null };
  };
  out.barRunning = { running: running({ phase: "running", gpuMem: { 0: 5632 } }), stopped: running({ phase: "stopped", gpuMem: { 0: 5632 } }), noCell: running(null) };
  TR_GPUS.length = 0;
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  globalThis.__fields = keep;
  st.setState(saved);
}
// The estimate line of a cell with a speculative draft (2026-11-07) — the live case of 2026-10-27, a 27B with its projector and its
// MTP head on a 31.8 GB card, whose line had no draft in it: "Model 16.4 GB + MMProj 0.87 GB = Files 17.2 GB | … Runtime ≈ 27.3 GB".
// Form and memory are real; the line, its hook and the words under it are read off the box.
{
  const saved = st.state, keep = globalThis.__fields;
  const MODEL = "Qwen3.8-27B-GGUF/unsloth/UD-Q4_K_XL/Qwen3.8-27B-UD-Q4_K_XL.gguf";
  const MMPROJ = "Qwen3.8-27B-GGUF/unsloth/default/mmproj-BF16.gguf";
  const MTP = "Qwen3.8-27B-GGUF/unsloth/default/mtp-Qwen3.8-27B-Q4_0.gguf";
  const models = [{ path: MODEL, kind: "model", sizeGb: 16.4, capability: "vision_likely", suggestedDraft: MTP,
                    ggufMeta: { blockCount: 64, headCount: 24, headCountKv: 4, keyLength: 256, embeddingLength: 5120 } },
                  { path: MMPROJ, kind: "mmproj", sizeGb: 0.87 }, { path: MTP, kind: "draft", sizeGb: 1.28, ggufMeta: { blockCount: 65 } }];
  TR_GPUS.push({ index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607, memoryFreeMiB: 32000, memoryUsedMiB: 607 });
  const box = { innerHTML: "", querySelector: () => null, querySelectorAll: () => [] }, aside = { innerHTML: "" };
  const draw = (fields, list = models) => {
    st.setState({ ...saved, config: {}, models: list });
    globalThis.__fields = { "tr-modelInsight": box, "tr-asideVramBar": aside, "tr-MODEL_FILE": { value: MODEL, dataset: {} },
      "tr-MMPROJ_FILE": { value: MMPROJ }, "tr-SPEC_DRAFT_MODEL_FILE": { value: MTP }, "tr-SPEC_TYPE": { value: "draft-mtp" },
      "tr-CTX_SIZE": { value: "65536" }, "tr-CACHE_TYPE_K": { value: "q8_0" }, "tr-CACHE_TYPE_V": { value: "q8_0" }, "tr-DEVICE": { value: "CUDA1" },
      "tr-BATCH_SIZE": { value: "2048" }, "tr-UBATCH_SIZE": { value: "512" }, ...fields };
    box.innerHTML = "";
    try { m.renderModelInsight("tr-"); } catch (e) { return "threw: " + String((e && e.message) || e); }
    const h = box.innerHTML;
    const figure = (label) => (h.match(new RegExp(`${label}[^<]*<strong[^>]*>([^<]*)</strong>`)) || [])[1] ?? null;
    return { hook: (h.match(/data-t="cell-remote-draft" data-t-state="([a-z]+)"/) || [])[1] ?? null, draft: figure("Draft"), files: figure("Files"),
             model: figure("Model"), runtime: figure("Runtime"), note: (h.match(/<div class="insight-draft"[^>]*>([^<]*)<\/div>/) || [])[1] ?? null,
             said: h.includes("Draft"), raw: h.includes("<b>mtp</b>") };
  };
  // #679: the same controls survive clearing both batches, an aside redraw and the next edit.
  const memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);
  const map = { innerHTML: "", querySelector: () => null, querySelectorAll: () => [] };
  const batchLine = (batch, micro, extra = {}) => {
    const line = draw({ "tr-RUNNER": { value: "llama-server" }, "tr-placementMap": map,
      "tr-BATCH_SIZE": { value: batch }, "tr-UBATCH_SIZE": { value: micro }, ...extra });
    memory.refreshAsidePanels("tr-");
    const estimate = memory.estimateRuntimeMemoryGb("tr-");
    return { batch: estimate.batchSize, total: estimate.runtimeSize, runtime: line.runtime, fit: box.innerHTML.includes("size-chip-inline"),
             buffersUnknown: /Batch buffers ≈ <strong[^>]*>unknown<\/strong>/.test(box.innerHTML),
             barUnknown: aside.innerHTML.includes("Batch size unknown"), adds: aside.innerHTML.includes("this cell would add"),
             mapUnknown: map.innerHTML.includes("Batch size unknown"), split: memory.offloadSplit("tr-").known,
             verdict: (map.innerHTML.match(/data-t="cell-remote-placement-verdict" data-t-state="(\w+)"/) || [])[1] ?? null };
  };
  const cell = globalThis.__stubValues["remote-cells.CELL_FORM"], plain = cell.rolesOf;
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  out.batchLines = [batchLine("2048", "512"), batchLine("", ""), batchLine("2048", "512"),
                    batchLine("", "", { "tr-N_GPU_LAYERS": { value: "0" } })];
  cell.rolesOf = config => ({ ...config, roleWords: { context: "65536", batch: null, ubatch: null } });
  out.batchLines.push(batchLine("2048", "512"));
  cell.rolesOf = config => ({ ...config, roleWords: { context: "65536", batch: "2048", ubatch: "512" } });
  out.batchLines.push(batchLine("", ""));
  cell.rolesOf = plain;
  out.draftLine = { mtp: draw({}), none: draw({ "tr-SPEC_TYPE": { value: "none" } }), noFile: draw({ "tr-SPEC_DRAFT_MODEL_FILE": { value: "" } }),
                    ram: draw({ "tr-SPEC_DRAFT_N_GPU_LAYERS": { value: "0" } }),
                    unsized: draw({ "tr-SPEC_DRAFT_MODEL_FILE": { value: "x/<b>mtp</b>.gguf" } }) };
  TR_GPUS.length = 0;
  globalThis.__fields = keep;
  st.setState(saved);
}
// The RAM scale of a runner that keeps its weights in the machine's memory (Strata, 1.3.574; the owner, 2026-10-18: "I do not see the planned amount
// of RAM on the scale on the right"): its promise is drawn on the RAM pool as the VRAM's is on the VRAM pool, by the scout's own rule — no more than
// what is free, less the room the scout leaves the system. A cell that runs holds its memory already, in the used figure.
{
  const keep = globalThis.__fields, cpu = TR_CPU, aside = { innerHTML: "" };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  TR_GPUS.push({ index: 0, name: "Card", memoryTotalMiB: 32768, memoryFreeMiB: 32768, memoryUsedMiB: 0 });
  const plan = (mib, headMiB = 2048, ceiling = null, holds = null) => ({ reserveMiB: mib, addGb: mib / 1024, headroomGb: headMiB / 1024,
    // ram-plan.js says these words from the controller's answer; here they come with the plan, as they do there
    conversation: () => holds?.text || "", holdsWords: () => holds,
    ceilingWords: () => (ceiling ? { text: `memory ceiling ${ceiling}`, title: "the machine will let its assembly hold this much" } : null) });
  const pools = (ramPlan, { slot, extra } = {}) => {
    cpu.ram = { totalGb: 64, usedGb: 12 };         // 52 GB free
    if (slot !== undefined) globalThis.__stubReturns["llama-edit._commandCellSlot"] = () => slot;
    globalThis.__fields = { "tr-asideVramBar": aside, "tr-RUNNER": { value: "strata" }, "tr-ENV": { value: "" } };
    m.renderAsideVramBar("tr-", 6, true, { cards: [0], hard: true, ramPlan, ...(extra || {}) });
    delete globalThis.__stubReturns["llama-edit._commandCellSlot"];
    const ram = aside.innerHTML.split('<div class="aside-pool">')[1] || "", vram = aside.innerHTML.split('<div class="aside-pool">')[2] || "";
    return { add: (ram.match(/≈ <strong>([^<]+)<\/strong>/) || [])[1] ?? null, wontFit: ram.includes("won't fit"),
             fill: (ram.match(/aside-vram-fill (bad|warn|good)/) || [])[1] ?? null, note: (ram.match(/<div class="aside-vram-plan">([^<]*)<\/div>/) || [])[1] ?? null,
             ceiling: (ram.match(/aside-pool-ceiling" title="([^"]*)">([^<]*)</) || [null, null, null])[2] ?? null,
             ceilingTip: (ram.match(/aside-pool-ceiling" title="([^"]*)">([^<]*)</) || [null, null, null])[1] ?? null,
             holds: (ram.match(/aside-pool-holds" title="([^"]*)">([^<]*)</) || [null, null, null])[2] ?? null,
             holdsTip: (ram.match(/aside-pool-holds" title="([^"]*)">([^<]*)</) || [null, null, null])[1] ?? null,
             mine: ram.includes("aside-pool-mine"), vramNote: (vram.match(/<div class="aside-vram-plan">([^<]*)<\/div>/) || [])[1] ?? null };
  };
  out.ramPlan = { short: pools(plan(51201)), exact: pools(plan(51200)), roomy: pools(plan(40 * 1024)), near: pools(plan(49 * 1024 + 512)),
                  cache: pools(plan(null, 2048, null, { text: "conversation cache 8.0 GiB", title: "cache alone" })),
                  none: pools(null), noRoom: pools(plan(52 * 1024, 0)), noRoomOver: pools(plan(52 * 1024 + 1, 0)),
                  ceiling: pools(plan(51200, 2048, "53.0 GB")),
                  // What the cell will really hold while it works (issue #189): a line of its own, under the promise, over the ceiling.
                  holds: pools(plan(51200, 2048, "53.0 GB", { text: "while it works it holds 57.7 GB", title: "weights 46.0 GB, cache 10.0 GB" })),
                  running: pools(plan(51201), { slot: { phase: "running", gpuMem: { 0: 5632 } } }), stopped: pools(plan(51201), { slot: { phase: "stopped" } }) };
  cpu.ram = {};
  TR_GPUS.length = 0;
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => JSON.parse(process.env.RUNNERS_JSON);
  globalThis.__fields = keep;
}
// Picking a model writes its draft and the type that draft is for, by the one
// rule (draft-file.js): a head in the model's mtp/ folder was named draft-simple.
{
  const saved = st.state, keep = globalThis.__fields;
  const pick = (row) => {
    st.setState({ ...st.state, models: [row], artifacts: [] });
    globalThis.__fields = { "tr-MODEL_FILE": { value: row.path, dataset: {} }, "tr-SPEC_DRAFT_MODEL_FILE": { value: "old.gguf", dataset: {} },
                            "tr-SPEC_TYPE": { value: "stale" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null } };
    // Everything after the draft wants a real page; the draft and its type are written by then.
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { /* the insight panels */ }
    const f = globalThis.__fields;
    return [f["tr-SPEC_DRAFT_MODEL_FILE"].value, f["tr-SPEC_TYPE"].value, f["tr-SPEC_ENABLED"].checked];
  };
  out.specPick = [
    pick({ path: "gemma-4-31b-it/q4/m.gguf", suggestedDraft: "gemma-4-31b-it/mtp/gemma-4-31B-it-MTP-Q8_0.gguf", advice: [["--spec-type", "draft-mtp"]] }),
    pick({ path: "x/q4/m.gguf", suggestedDraft: "x/default/dflash-x.gguf", advice: [["--spec-type", "draft-mtp"]] }),
    pick({ path: "q/q4/m.gguf", hasMtpBuiltin: true, advice: [["--spec-type", "draft-eagle3"]] }),
    pick({ path: "p/q4/m.gguf" }),
  ];
  globalThis.__fields = keep;
  st.setState(saved);
}
// The depth of a held draft is an advice in llama.cpp's flags (#651): the rule of advice puts it on the alias the build's engine ID has
// for `--spec-draft-n-max`, and names it where no alias takes it. A build on its fields keeps an alias's value only in the fields of the
// role the alias holds (#651 step 5.4c, R0), and `draft-tokens` holds none: the pick writes the depth into no field and names it, though
// the controller's `aliasFields` still say SPEC_DRAFT_N_MAX. A build on values takes it (test_js_remote_cells.py).
{
  const saved = st.state, keep = globalThis.__fields;
  const bv = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
  const TABLE = JSON.parse(process.env.BUILD_VALUES_JSON);
  const roles = TABLE.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id }));
  const catalog = (aliases = TABLE.aliases) => ({ groups: TABLE.groups, aliases, roles, unread: 0,
    engineIds: TABLE.engineIds.map((row) => ({ ...row, aliasFields: TABLE.aliasFields[row.number] })) });
  const noDepth = TABLE.aliases.map((alias) => alias.id !== "draft-tokens" ? alias
    : { ...alias, commands: Object.fromEntries(Object.entries(alias.commands).filter(([id]) => id !== "E1")) });
  const reader = bv.AliasCatalogReader.PAGE;
  const depth = (data, { typed = "", auto = undefined, runner = "llama-server", block = 16, draft = "old.gguf" } = {}) => {
    reader.data = data;
    st.setState({ ...st.state, models: [{ path: "x/q4/m.gguf", suggestedDraft: "x/default/dflash-x.gguf" },
                                         { path: "x/default/dflash-x.gguf", ggufMeta: { specBlockSize: block } }], artifacts: [] });
    globalThis.__fields = { "tr-MODEL_FILE": { value: "x/q4/m.gguf", dataset: {} }, "tr-SPEC_DRAFT_MODEL_FILE": { value: draft, dataset: {} },
                            "tr-SPEC_TYPE": { value: "stale" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null },
                            "tr-SPEC_DRAFT_N_MAX": { value: typed, dataset: auto === undefined ? {} : { autoAdvice: auto } },
                            "tr-RUNNER": { value: runner } };
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { /* the insight panels */ }
    const f = globalThis.__fields;
    return [f["tr-SPEC_DRAFT_N_MAX"].value, f["tr-SPEC_TYPE"].value, m.FormSpeculation.of("tr-").unplaced.map((one) => one.why)];
  };
  // R0's other side (#651 step 5.4c): where the depth's alias held a role the runner's registry row keeps in a field, the depth would go
  // into that field — the form names the fields of roles by its runner's row (FormAliases.of). No role of the caravan holds the depth
  // today: the role here is the test's own, `draft-depth`, kept in SPEC_DRAFT_N_MAX.
  const depthOfRole = () => {
    const registry = globalThis.__stubReturns["llama-edit.runnerRegistry"];
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => registry().map((row) => row.id !== "llama-server" ? row
      : { ...row, roleFields: { ...row.roleFields, "draft-depth": ["SPEC_DRAFT_N_MAX"] } });
    try {
      const data = catalog(TABLE.aliases.map((alias) => alias.id === "draft-tokens" ? { ...alias, role: "draft-depth" } : alias));
      return depth({ ...data, roles: [...data.roles, { id: "draft-depth", holder: "draft-tokens" }] });
    } finally {
      globalThis.__stubReturns["llama-edit.runnerRegistry"] = registry;
    }
  };
  out.draftDepth = {
    placed: depth(catalog()),
    role: depthOfRole(),
    // A depth typed for the old file, and one our own pick wrote: no field is the depth's, and the pick writes over neither.
    typed: depth(catalog(), { typed: "7" }),
    ours: depth(catalog(), { typed: "4", auto: "4", draft: "x/default/dflash-x.gguf" }),
    noAlias: depth(catalog(noDepth)),
    noBlock: depth(catalog(), { block: 0 }),
    strata: depth(catalog(), { runner: "strata" }),
  };
  // The draft's layers on the cards by the role `draft-layers` (#651, the review of step 1, point 2): the line of fields gave every draft
  // file `--gpu-layers-draft 999`, llama.cpp's own default is `auto`. A pick of a draft file writes every layer where the build keeps
  // the role; a number typed for the file the field keeps stays; a pick that takes the file away takes the number; Strata keeps no such
  // role and is written none.
  const layers = ({ typed = "", runner = "llama-server", draft = "old.gguf", suggested = "x/default/dflash-x.gguf", roleless = false } = {}) => {
    const registry = globalThis.__stubReturns["llama-edit.runnerRegistry"];
    if (roleless) {
      globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => registry().map((row) => row.id !== runner ? row
        : { ...row, roleFields: Object.fromEntries(Object.entries(row.roleFields || {}).filter(([role]) => role !== "draft-layers")) });
    }
    reader.data = catalog();
    st.setState({ ...st.state, models: [{ path: "x/q4/m.gguf", suggestedDraft: suggested },
                                         { path: "x/default/dflash-x.gguf", ggufMeta: { specBlockSize: 16 } }], artifacts: [] });
    globalThis.__fields = { "tr-MODEL_FILE": { value: "x/q4/m.gguf", dataset: {} }, "tr-SPEC_DRAFT_MODEL_FILE": { value: draft, dataset: {} },
                            "tr-SPEC_TYPE": { value: "" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null },
                            "tr-SPEC_DRAFT_N_MAX": { value: "", dataset: {} }, "tr-SPEC_DRAFT_N_GPU_LAYERS": { value: typed, dataset: {} },
                            "tr-RUNNER": { value: runner } };
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { /* the insight panels */ }
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = registry;
    const f = globalThis.__fields;
    return [f["tr-SPEC_DRAFT_MODEL_FILE"].value, f["tr-SPEC_DRAFT_N_GPU_LAYERS"].value];
  };
  out.draftLayers = {
    picked: layers(),
    over: layers({ typed: "20" }),
    kept: layers({ typed: "20", draft: "x/default/dflash-x.gguf" }),
    gone: layers({ typed: "999", suggested: "" }),
    strata: layers({ typed: "7", runner: "strata" }),
    roleless: layers({ typed: "7", roleless: true }),
  };
  // Unread aliases: nothing written and said so; the reading is asked once, and its answer names the depth no field keeps.
  let asked = 0;
  reader.read = () => { asked += 1; return new Promise(() => {}); };
  out.draftDepth.unread = depth(null);
  reader.read = () => { asked += 1; reader.data = catalog(); return Promise.resolve(reader.data); };
  const first = depth(null);
  // setImmediate, not setTimeout: the harness unrefs every timer (_js_globals.mjs), and a probe awaiting one alone ends with node's
  // code 13, «unsettled top-level await», when the loop finds nothing else to keep it alive.
  await new Promise((resolve) => setImmediate(resolve));
  out.draftDepth.came = [first[0], globalThis.__fields["tr-SPEC_DRAFT_N_MAX"].value, globalThis.__fields["tr-SPEC_DRAFT_N_MAX"].dataset.autoAdvice ?? null,
                         m.FormSpeculation.of("tr-").unplaced.map((one) => one.why), asked];
  delete reader.read;
  reader.data = null;
  globalThis.__fields = keep;
  st.setState(saved);
}
// YaRN of a window past the training (#651): no automatic mode. The chip writes the whole recipe, as the move did: the advice by the one
// rule of advice into the values of the aliases that write its three flags, and the window told to the model in the build's own words
// (`--override-kv <arch>.context_length=int:<window>`). It reads «set» by the same rule and against the window, takes the three values
// and the pair as written away when pressed set, says a recipe of another window, and names under the field each word with no place — a
// press then writes nothing. A build on values here (#651 step 5): the form is a double of CellForm (remote-cells.js is a stub in this
// probe) that holds the values by alias ID, writes them by the form's rule (BuildAliasValues.written) and gives the window by the role
// `context` as the form does (AliasRoles.laidOf); test_js_remote_cells.py holds the real form to the same press. A build on its fields
// keeps the three in no field: their aliases hold no role (#651 step 5.4c, R0) — the chip names each word and writes nothing.
{
  const saved = st.state, keep = globalThis.__fields;
  const bv = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
  const { AliasCatalog } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-catalog.js").href);
  const { AliasRoles } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-roles.js").href);
  const TABLE = JSON.parse(process.env.BUILD_VALUES_JSON);
  const roles = TABLE.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id }));
  const catalog = (aliases = TABLE.aliases) => ({ groups: TABLE.groups, aliases, roles, unread: 0,
    engineIds: TABLE.engineIds.map((row) => ({ ...row, fromCommands: true, aliasFields: TABLE.aliasFields[row.number] })) });
  const noScale = TABLE.aliases.map((alias) => alias.id !== "rope-scale" ? alias
    : { ...alias, commands: Object.fromEntries(Object.entries(alias.commands).filter(([id]) => id !== "E1")) });
  const reader = bv.AliasCatalogReader.PAGE;
  const events = [];
  const input = (value) => ({ value, dataset: {}, dispatchEvent: (event) => events.push(event.type) });
  // The double of the form: what it holds, by alias ID; the stub is given back as it was at the end — the members it had, and no other.
  const cf = globalThis.__stubValues["remote-cells.CELL_FORM"];
  const DOUBLE = ["values", "valuesNow", "roleWord", "write"];
  const stub = Object.fromEntries(DOUBLE.filter((key) => Object.hasOwn(cf, key)).map((key) => [key, cf[key]]));
  let writes = 0;
  Object.assign(cf, {
    values: null,
    valuesNow() { return this.values ? { ...this.values } : null; },
    roleWord(role) {
      if (!this.values || !reader.data) return null;
      const aliases = new AliasCatalog(reader.data);
      const laid = AliasRoles.laidOf(aliases, aliases.buildId("", globalThis.__fields["tr-RUNNER"]?.value || ""), this.values);
      return AliasRoles.of(null, { [AliasRoles.KEY]: laid }).word(role);
    },
    write({ values = {} } = {}) { writes += 1; this.values = bv.BuildAliasValues.written(this.values, values); return { unread: false, unheld: [], refused: [] }; },
  });
  const IDS = { ROPE_SCALING: "rope-scaling", ROPE_SCALE: "rope-scale", YARN_ORIG_CTX: "yarn-orig-ctx" };
  const fieldsOf = (window, held, own) => ({ "tr-MODEL_FILE": { value: "a.gguf", dataset: {} }, "tr-RUNNER": { value: "llama-server" },
    "tr-CTX_SIZE": { value: String(window), placeholder: "", dataset: {}, closest: () => null },
    "tr-ROPE_SCALING": input(held.ROPE_SCALING || ""), "tr-ROPE_SCALE": input(held.ROPE_SCALE || ""),
    "tr-YARN_ORIG_CTX": input(held.YARN_ORIG_CTX || ""), "tr-EXTRA_ARGS": input(own) });
  const model = (architecture) => st.setState({ ...st.state, models: [{ path: "a.gguf", ggufMeta: { contextLength: 32768, architecture } }] });
  // A build on values: its window and the three in its values; the fields its move left say a window of 8192 and no YaRN, never read.
  const form = (window, held = {}, architecture = "qwen3") => {
    events.length = 0;
    writes = 0;
    model(architecture);
    cf.values = { context: String(window),
      ...Object.fromEntries(Object.entries(IDS).filter(([field]) => held[field]).map(([field, id]) => [id, held[field]])) };
    globalThis.__fields = fieldsOf(8192, {}, held.EXTRA_ARGS || "");
  };
  // A build on its fields: the window and the three in its fields.
  const formOnFields = (window, held = {}) => {
    events.length = 0;
    model("qwen3");
    cf.values = null;
    globalThis.__fields = fieldsOf(window, held, held.EXTRA_ARGS || "");
  };
  const draw = () => {
    const hint = { textContent: "", hidden: true };
    const chip = { hidden: true, disabled: false, dataset: {}, className: "", textContent: "", title: "" };
    m.YarnChip.draw("tr-", hint, chip);
    return { hint: hint.hidden ? null : hint.textContent, state: chip.dataset.tState, shown: !chip.hidden, disabled: chip.disabled,
             cls: chip.className, text: chip.textContent, title: chip.title };
  };
  // The three values and the own words of a build on values; the window and the three fields, and the own words, of a build on fields.
  const values = () => [...Object.values(IDS).map((id) => String(cf.values?.[id] ?? "")), globalThis.__fields["tr-EXTRA_ARGS"].value];
  const fields = () => ["CTX_SIZE", "ROPE_SCALING", "ROPE_SCALE", "YARN_ORIG_CTX", "EXTRA_ARGS"].map((field) => globalThis.__fields["tr-" + field].value);
  const press = () => { m.YarnChip.press("tr-"); return values(); };
  const YARN = { ROPE_SCALING: "yarn", ROPE_SCALE: "3.06", YARN_ORIG_CTX: "32768" };
  reader.data = catalog();
  form(100000);
  out.yarn = { unset: draw() };
  m.YarnChip.press("tr-");
  out.yarn.written = [values(), events.slice(), writes, fields().slice(0, 4)];
  out.yarn.set = draw();
  m.YarnChip.press("tr-");
  out.yarn.cleared = [values(), draw()];
  // The own words of the operator: the model's pair given the number in place, taken away as written, every other word kept.
  form(100000, { EXTRA_ARGS: "--jinja --override-kv qwen3.context_length=int:65536 -fa on" });
  out.yarn.ownBefore = draw();
  out.yarn.ownWritten = [press(), draw().state];
  out.yarn.ownTitle = draw().title;
  out.yarn.ownCleared = press();
  form(100000, { EXTRA_ARGS: "--override-kv=\"qwen3.context_length=int:65536\"" });
  out.yarn.quoted = [press(), draw().state, press()];
  // A list of keys: the model's key given the number inside it; the list is the operator's and stays when YaRN is taken away.
  form(100000, { EXTRA_ARGS: "--override-kv tokenizer.ggml.add_bos_token=bool:false,qwen3.context_length=int:65536" });
  out.yarn.list = [press(), draw()];
  out.yarn.listCleared = press();
  form(100000, { EXTRA_ARGS: "--override-kv llama.context_length=int:65536" });
  out.yarn.otherArch = press();
  // The recipe lies in the build: a window changed after it is said, and a press writes the window's recipe.
  form(120000, { ...YARN, EXTRA_ARGS: "--override-kv qwen3.context_length=int:100000" });
  out.yarn.stale = [draw(), press(), draw().state];
  form(100000, { ...YARN, EXTRA_ARGS: "--override-kv qwen3.context_length=int:65536" });
  out.yarn.staleTold = [draw(), press()];
  form(100000, YARN);
  out.yarn.untold = [draw(), press(), draw().state];
  form(30000, { ...YARN, EXTRA_ARGS: "--jinja --override-kv qwen3.context_length=int:100000" });
  out.yarn.staleOff = [draw(), press()];
  form(32768);
  out.yarn.within = draw();
  form(16384, { ROPE_SCALING: "yarn", ROPE_SCALE: "2", YARN_ORIG_CTX: "8192" });
  out.yarn.setWithin = draw();
  m.YarnChip.press("tr-");
  out.yarn.setWithinCleared = values();
  form(100000, { ROPE_SCALING: "linear" });
  out.yarn.linear = draw();
  form(100000, {}, "");
  out.yarn.noArch = [draw(), press()];
  // PrismML: the same chip on its own engine ID — the ready aliases of YaRN carry its commands (contract/ready_aliases.json), and its
  // own words are EXTRA_ARGS as llama-server's are. Here only its ID has them, and its window's: a chip that read llama-server's would
  // write nothing.
  const YARN_IDS = ["rope-scaling", "rope-scale", "yarn-orig-ctx"];
  reader.data = { ...catalog(), engineIds: [...catalog().engineIds, { number: "E5", engine: "prism", fromCommands: true }],
    aliases: TABLE.aliases.map((alias) => [...YARN_IDS, "context"].includes(alias.id) ? { ...alias, commands: { E5: alias.commands.E1 } } : alias) };
  form(100000, { EXTRA_ARGS: "--jinja" });
  globalThis.__fields["tr-RUNNER"].value = "prism";
  out.yarn.prism = [draw(), press(), draw().state, press()];
  reader.data = catalog(noScale);
  form(100000);
  out.yarn.noScale = draw();
  m.YarnChip.press("tr-");
  out.yarn.noScaleWritten = values();
  // A build on its fields (#651 step 5.4c, R0): no field keeps the three — their aliases hold no role, whatever the controller's
  // `aliasFields` say —, so the chip names each word and is disabled, and a press writes nothing; the recipe already in its fields is
  // not read as YaRN held.
  reader.data = catalog();
  formOnFields(100000, YARN);
  out.yarn.onFields = [draw(), (m.YarnChip.press("tr-"), fields())];
  // The aliases unread: every word named, the chip drawn but disabled, the reading asked once per draw that finds it unread.
  let asked = 0;
  reader.data = null;
  reader.read = () => { asked += 1; return new Promise(() => {}); };
  formOnFields(100000);
  out.yarn.unread = [draw(), asked];
  m.YarnChip.press("tr-");
  out.yarn.unreadPressed = fields().slice(1);
  delete reader.read;
  reader.data = null;
  for (const key of DOUBLE) delete cf[key];
  Object.assign(cf, stub);
  globalThis.__fields = keep;
  st.setState(saved);
}
// A pick ends by drawing the previews, after every write: what the draw sees is what the pick
// filled in. Drawn before the alias is written (the runner switch's draw on a pick,
// applyConfigToForm's on an opening) a preview names the model it replaced — on the live board
// (v1.3.515) GR00T's `--name` kept the alias of the first model of the list. llama-edit is a stub
// here, so the stub IS the draw: it records what the form held at the moment it was called.
{
  const saved = st.state, keep = globalThis.__fields, seen = [];
  globalThis.__stubReturns["llama-edit.renderCellPreviews"] = (pfx) => {
    const f = globalThis.__fields;
    seen.push([pfx, f["tr-ALIAS"].value, f["tr-SPEC_DRAFT_MODEL_FILE"].value, f["tr-MODEL_NAME"].value]);
  };
  const fill = (opts, alias, auto) => {
    seen.length = 0;
    st.setState({ ...st.state, models: [{ path: "x/q4/m.gguf", suggestedDraft: "x/mtp/d.gguf" }], artifacts: [] });
    globalThis.__fields = { "tr-MODEL_FILE": { value: "x/q4/m.gguf", dataset: {} },
      "tr-ALIAS": { value: alias, dataset: auto ? { autoAlias: alias } : {} },
      "tr-SPEC_DRAFT_MODEL_FILE": { value: "old.gguf", dataset: {} }, "tr-MODEL_NAME": { value: "typed" } };
    try { m.maybeAutofillModelHelpersPfx("tr-", opts); } catch (e) { return "threw: " + String((e && e.message) || e); }
    return seen.map((s) => s.slice());
  };
  // The alias a model gets while the operator gives none (ModelAlias, 2026-10-25): its own name, an HF cache folder by its repository.
  out.alias = [
    cfg.ModelAlias.of("gemma-4-12B-it-GGUF/bartowski/Q5_K_M/gemma-4-12B-it-Q5_K_M.gguf"),
    cfg.ModelAlias.of("Q/u/UD-IQ4_XS/Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf"),
    cfg.ModelAlias.of("whisper/models--Systran--faster-whisper-large-v3-turbo"),
    cfg.ModelAlias.of("translate/models--facebook--nllb-200-distilled-600M"),
    cfg.ModelAlias.of("Qwen3-TTS-12Hz-1.7B-Base/Qwen/SAFETENSORS", { name: "Qwen3-TTS-12Hz-1.7B-Base" }),
    cfg.ModelAlias.of("models-of-mine/q8/x.gguf"),
    cfg.ModelAlias.of("x/models--only"),
    cfg.ModelAlias.of(""),
  ];
  // Issue #228: an NLLB checkpoint's library folder ends in "default" — its alias is its repository's name, by the runner's catalog.
  st.setState({ ...st.state, runners: JSON.parse(process.env.RUNNERS_JSON) });
  out.aliasNllb = [cfg.ModelAlias.of("nllb-200-distilled-600M/facebook/default"), cfg.ModelAlias.of("nllb-finetune/someone/default")];
  out.previewsLast = {
    pick: fill({ aliasFollow: true }, "old-model", true),
    pickOverTyped: fill({ aliasFollow: true }, "typed-by-hand", false),
    openKeepsSaved: fill({}, "saved-alias", false),
    openFillsEmpty: fill({}, "", false),
  };
  delete globalThis.__stubReturns["llama-edit.renderCellPreviews"];
  globalThis.__fields = keep;
  st.setState(saved);
}
// The projector and draft pickers offer a model's companions as the SERVER lists them — its own folder, default/ and the
// repository's other quant folders — not only the files of the model's own folder (2026-10-17: gemma-4-12B Q5_K_M had its
// draft in Q8_0/, the suggested draft had no option, the field stayed empty and the speculative type stayed "draft-mtp").
{
  const saved = st.state, keep = globalThis.__fields;
  const en = (await import(pathToFileURL(process.env.JS_ROOT + "/i18n/en.js").href)).default;
  const picker = () => {
    const kids = [], opts = [];
    const list = { innerHTML: "", appendChild: (el) => kids.push(el) };
    const trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    return { kids, opts, sel: { value: "", dataset: {}, innerHTML: "", appendChild: (o) => opts.push([o.value, o.textContent]), previousElementSibling: wrap } };
  };
  const ROWS = [
    { path: "G/b/Q5/g-Q5.gguf", kind: "model", sizeGb: 8, compatibleMmprojs: ["G/b/Q8/mmproj-g.gguf"], suggestedMmproj: "G/b/Q8/mmproj-g.gguf",
      compatibleDrafts: ["G/b/Q8/mtp-g.gguf", "G/b/default/mtp-d.gguf"], suggestedDraft: "G/b/Q8/mtp-g.gguf" },
    { path: "G/b/Q8/g-Q8.gguf", kind: "model", sizeGb: 12 },
    { path: "G/b/Q8/mmproj-g.gguf", kind: "mmproj", sizeGb: 1 }, { path: "G/b/Q8/mtp-g.gguf", kind: "draft", sizeGb: 1 },
    { path: "G/b/default/mtp-d.gguf", kind: "draft", sizeGb: 1 },
    { path: "H/c/Q4/mmproj-h.gguf", kind: "mmproj", sizeGb: 1 }, { path: "H/c/Q4/mtp-h.gguf", kind: "draft", sizeGb: 1 },
    { path: "Z/q/mmproj-z.gguf", kind: "mmproj", sizeGb: 1 }, { path: "Z/other/mmproj-z2.gguf", kind: "mmproj", sizeGb: 1 },
    { path: "Z/q/mtp-z.gguf", kind: "draft", sizeGb: 1 }, { path: "Z/other/mtp-z2.gguf", kind: "draft", sizeGb: 1 }];
  const draw = (model, mmproj = "", draft = "", rows = ROWS, runner = null) => {
    const [pm, pp, pd] = [picker(), picker(), picker()];
    pp.sel.value = mmproj; pd.sel.value = draft; pm.sel.value = model;
    st.setState({ ...st.state, config: {}, artifacts: [], models: rows });
    globalThis.__fields = { MODEL_FILE: pm.sel, MMPROJ_FILE: pp.sel, SPEC_DRAFT_MODEL_FILE: pd.sel, ...(runner ? { RUNNER: { value: runner.id } } : {}) };
    (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => (runner ? [runner] : []);
    const made = document.createElement, keepCss = globalThis.CSS;
    globalThis.CSS = { escape: (x) => String(x) };
    document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {}, toggle() {} }, setAttribute() {},
                                      addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
    let error = null;
    try { m.renderModelSelects(""); } catch (e) { error = String((e && e.message) || e); }
    document.createElement = made; globalThis.CSS = keepCss;
    const rowsOf = (pk) => pk.kids.map((el) => el.dataset.value).filter((v) => v);
    return { mmproj: rowsOf(pp), draft: rowsOf(pd), heldMmproj: pp.sel.value, heldDraft: pd.sel.value,
             emptyMmproj: (pp.opts.find(([v]) => v === "") || [])[1], emptyDraft: (pd.opts.find(([v]) => v === "") || [])[1], error };
  };
  const q5 = "G/b/Q5/g-Q5.gguf";
  const a = draw(q5);
  out.companions = {
    siblings: [a.mmproj, a.draft],
    labels: [a.emptyMmproj === en.textOnlyOption, a.emptyDraft === en.noDraftOption, a.emptyDraft === en.textOnlyOption, en.noDraftOption !== en.textOnlyOption],
    // A companion of another repository: replaced by the model's own suggestion; one of a sibling quant folder: kept.
    stale: [draw(q5, "H/c/Q4/mmproj-h.gguf", "H/c/Q4/mtp-h.gguf"), draw(q5, "G/b/Q8/mmproj-g.gguf", "G/b/default/mtp-d.gguf")].map((d) => [d.heldMmproj, d.heldDraft]),
    // issue #712 (I6): the form puts right only the companions its runner takes. A saved companion of an engine that takes none (Basalt: its
    // line names no draft and no projector) is held as saved — the form changing it by itself made the build another build to the controller,
    // and the window's peak "stale". The same files under a runner that takes them (llama.cpp, a package whose line names the field) go.
    other: ["H/c/Q4/mmproj-h.gguf", "H/c/Q4/mtp-h.gguf"],
    taken: [{ id: "llama-server", llamaConfig: true, modelFiles: ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"] },
            { id: "pkg", modelFiles: ["MODEL_FILE"], start: { fields: ["SPEC_DRAFT_MODEL_FILE", "MMPROJ_FILE"] } },
            { id: "basalt", modelFiles: ["MODEL_FILE"], start: { fields: ["CTX_SIZE", "PARALLEL"] } },
            { id: "pkg-half", modelFiles: ["MODEL_FILE"], start: { fields: ["MMPROJ_FILE"] } },
            { id: "unlisted", start: { fields: ["CTX_SIZE"] } }]
      .map((runner) => [runner.id, ...(({ heldMmproj, heldDraft }) => [heldMmproj, heldDraft])(draw(q5, "H/c/Q4/mmproj-h.gguf", "H/c/Q4/mtp-h.gguf", ROWS, runner))]),
    unknownModel: (({ mmproj, draft }) => [mmproj, draft])(draw("Z/q/z.gguf")),
    noRow: (({ mmproj, draft }) => [mmproj, draft])(draw(q5, "", "", ROWS.map(({ compatibleMmprojs, compatibleDrafts, ...r }) => r))),
    errors: [a.error],
  };
  // What the draft field HOLDS decides the speculative type: a <select> drops a value it has no option for. The type goes where
  // llama.cpp's build keeps the role `draft-type` (#651), as its registry row says.
  const LLAMA = { id: "llama-server", llamaConfig: true, roleFields: { "draft-type": ["SPEC_TYPE"] } };
  const picky = (allowed) => ({ dataset: {}, allowed, _v: "old.gguf", get value() { return this._v; }, set value(x) { this._v = this.allowed.includes(x) ? x : ""; } });
  const fill = (allowed) => {
    st.setState({ ...st.state, models: [{ path: "x/q4/m.gguf", suggestedDraft: "x/mtp/d.gguf" }], artifacts: [] });
    globalThis.__fields = { "tr-MODEL_FILE": { value: "x/q4/m.gguf", dataset: {} }, "tr-SPEC_DRAFT_MODEL_FILE": picky(allowed),
                            "tr-SPEC_TYPE": { value: "stale" }, "tr-SPEC_ENABLED": { checked: true, closest: () => null } };
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [LLAMA];
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { /* the insight panels */ }
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [];
    const f = globalThis.__fields;
    return [f["tr-SPEC_DRAFT_MODEL_FILE"].value, f["tr-SPEC_TYPE"].value, f["tr-SPEC_ENABLED"].checked];
  };
  // Strata's one draft layer lies in the ORIGINAL's folder, and the server lists it for the Coder's pack by architecture
  // (DraftPairing, 2026-10-17): another repository's file, offered and kept — while a model whose row does not list it still loses it.
  const SROWS = [
    { path: "C/c/IQ1_M/c-IQ1_M-00001-of-00002.gguf", kind: "model", sizeGb: 54,
      compatibleDrafts: ["O/o/IQ2_XS/mtp-q2_0.gguf"], suggestedDraft: "O/o/IQ2_XS/mtp-q2_0.gguf" },
    { path: "G/b/Q5/g-Q5.gguf", kind: "model", sizeGb: 8, compatibleDrafts: [], suggestedDraft: "" },
    { path: "O/o/IQ2_XS/mtp-q2_0.gguf", kind: "draft", sizeGb: 1 }];
  const coder = "C/c/IQ1_M/c-IQ1_M-00001-of-00002.gguf", layer = "O/o/IQ2_XS/mtp-q2_0.gguf";
  out.pairedDraft = [draw(coder, "", layer, SROWS), draw(coder, "", "", SROWS), draw("G/b/Q5/g-Q5.gguf", "", layer, SROWS)]
    .map((d) => [d.draft, d.heldDraft]);
  out.heldDraft = [fill(["x/mtp/d.gguf"]), fill([])];
  // A pick writes the companions into pickers whose options are THOSE OF THE NEW MODEL: the options are drawn first. Pickers that
  // keep only the options drawn since their last redraw (a <select> drops any other value) show the difference.
  const keepCss = globalThis.CSS, made = document.createElement;
  globalThis.CSS = { escape: (x) => String(x) };
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {}, toggle() {} }, setAttribute() {},
                                    addEventListener() {}, appendChild() {}, innerHTML: "", textContent: "" });
  const select = (initial = "") => {
    const list = { innerHTML: "", appendChild() {} }, trigger = { innerHTML: "", appendChild() {} };
    const wrap = { classList: { contains: (c) => c === "mc-wrap", toggle() {}, add() {} },
                   querySelector: (q) => (q === ".mc-list" ? list : q === ".mc-trigger" ? trigger : null) };
    return { dataset: {}, allowed: [], _v: initial, previousElementSibling: wrap,
             get value() { return this._v; }, set value(x) { this._v = (x === "" || this.allowed.includes(x)) ? x : ""; },
             set innerHTML(h) { this.allowed = []; this._v = ""; }, get innerHTML() { return ""; },
             appendChild(o) { this.allowed.push(o.value); if (o.selected) this._v = o.value; } };
  };
  st.setState({ ...st.state, config: {}, artifacts: [], models: ROWS });
  globalThis.__fields = { "tr-MODEL_FILE": select("G/b/Q5/g-Q5.gguf"),
                          "tr-MMPROJ_FILE": select(), "tr-SPEC_DRAFT_MODEL_FILE": select(),
                          "tr-SPEC_TYPE": { value: "stale" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null } };
  (globalThis.__stubReturns ||= {})["llama-edit.runnerRegistry"] = () => [LLAMA];
  try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { out.pickThenWriteError = String((e && e.stack) || e).split("\n").slice(0, 4).join(" | "); }
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [];
  const f = globalThis.__fields;
  out.pickThenWrite = [f["tr-MMPROJ_FILE"].value, f["tr-SPEC_DRAFT_MODEL_FILE"].value, f["tr-SPEC_TYPE"].value, f["tr-SPEC_ENABLED"].checked];
  // The form OPENED on a saved build (issue #712, I6): the same autofill runs without a human pick. A runner that takes no companion keeps the
  // files the build holds — the pickers offer them as «current, not in the list» and the <select> holds them —, and what Save reads is what
  // the build was saved with; a runner that takes them has them put right, as before. The model is picked by nobody here: its companions are
  // those of the list, and the saved ones are of another repository.
  const opening = (runner) => {
    st.setState({ ...st.state, config: {}, artifacts: [], models: ROWS });
    globalThis.__fields = { "tr-MODEL_FILE": select("G/b/Q5/g-Q5.gguf"), "tr-RUNNER": { value: runner.id },
                            "tr-MMPROJ_FILE": select("H/c/Q4/mmproj-h.gguf"), "tr-SPEC_DRAFT_MODEL_FILE": select("H/c/Q4/mtp-h.gguf"),
                            "tr-SPEC_TYPE": { value: "" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null } };
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [runner];
    let failed = null;
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { failed = String((e && e.stack) || e).split("\n").slice(0, 3).join(" | "); }
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [];
    const g = globalThis.__fields;
    return [runner.id, g["tr-MMPROJ_FILE"].value, g["tr-SPEC_DRAFT_MODEL_FILE"].value, failed];
  };
  out.opened = [opening({ id: "basalt", modelFiles: ["MODEL_FILE"], start: { fields: ["CTX_SIZE", "PARALLEL"] } }), opening(LLAMA)];
  // A runner that names its companions itself (the registry's ownCompanions: Strata's DeepSeek sets, 2026-11-03): the drafter and the
  // picture reader the cell names stay through the form's open — of another repository, paired with the model by no list — and are
  // offered by name; the same files under another runner are another repository's: stale, and the list's suggestion (none) goes over them.
  const DS = "D/i/IQ1_M/d-IQ1_M-00001-of-00006.gguf", DSPARK = "U/u/Q8_0/dspark-d.gguf", DMM = "D/i/default/mmproj-d.gguf";
  const REG = [{ id: "strata-ds", ownCompanions: ["STRATA_ENGRAM_FILE", "STRATA_META_FILE", "SPEC_DRAFT_MODEL_FILE", "MMPROJ_FILE"] }, { id: "llama-server" }];
  const opened = (runner) => {
    st.setState({ ...st.state, config: {}, artifacts: [], models: [
      { path: DS, kind: "model", sizeGb: 120, compatibleMmprojs: [], suggestedMmproj: "", compatibleDrafts: [], suggestedDraft: "" },
      { path: DSPARK, kind: "draft", sizeGb: 8 }, { path: DMM, kind: "mmproj", sizeGb: 1 }] });
    const draft = select(DSPARK), mmproj = select(DMM);
    draft.allowed = [DSPARK]; mmproj.allowed = [DMM];
    // The draft picker's labels of its last drawing: the drafter is offered by its name, not as a file outside the scanned list.
    const pushed = draft.appendChild.bind(draft);
    draft.labels = [];
    draft.appendChild = (o) => { draft.labels.push(o.textContent); pushed(o); };
    Object.defineProperty(draft, "innerHTML", { set() { this.allowed = []; this._v = ""; this.labels = []; }, get() { return ""; } });
    globalThis.__fields = { "tr-MODEL_FILE": select(DS), "tr-MMPROJ_FILE": mmproj, "tr-SPEC_DRAFT_MODEL_FILE": draft,
                            "tr-SPEC_TYPE": { value: "" }, "tr-SPEC_ENABLED": { checked: false, closest: () => null } };
    globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => REG;
    globalThis.__stubReturns["llama-edit.effectiveRunnerId"] = () => runner;
    let error = null;
    try { m.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { error = String((e && e.message) || e); }
    delete globalThis.__stubReturns["llama-edit.effectiveRunnerId"];
    const g = globalThis.__fields;
    const d = g["tr-SPEC_DRAFT_MODEL_FILE"];
    return [g["tr-MMPROJ_FILE"].value, d.value, g["tr-SPEC_TYPE"].value, d.allowed, d.labels.filter((label) => label.includes("dspark")), error];
  };
  out.ownCompanions = { strataDs: opened("strata-ds"), llama: opened("llama-server") };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [];
  document.createElement = made; globalThis.CSS = keepCss;
  globalThis.__fields = keep;
  st.setState(saved);
}
// The engine's API key is a secret (constants.js secretFields, #650): its field draws it by dots and asks the browser not to keep it;
// any other field stays text. A made-up key.
{
  const saved = st.state;
  st.setState({ ...st.state, config: { API_KEY: "sk-fake-650", CORS_ORIGINS: "*" } });
  const made = document.createElement;
  document.createElement = () => ({ className: "", dataset: {}, style: {}, classList: { add() {} }, setAttribute() {}, addEventListener() {},
    appendChild() {}, innerHTML: "", querySelector: () => ({ addEventListener() {} }), querySelectorAll: () => [] });
  const input = (field) => (m.renderField(field, "tr-").innerHTML.match(/<input [^>]*>/) || [""])[0];
  try { out.secretField = { key: input("API_KEY"), cors: input("CORS_ORIGINS") }; } catch (e) { out.secretField = { error: String((e && e.message) || e) }; }
  document.createElement = made;
  st.setState(saved);
}
""" + emit("out")

# The build's row as the shared table of kinds says it (#554, #562): the program's trial of an engine is held to take none of it.
BUILD_ROW = next(case["row"] for case in Contract.table("model_artifact_kinds")["notTrialModels"] if case["name"] == "strata_qwen4_build")

node = find_node()
if node is None:
    print("js form: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)

harness = ROOT / "scripts" / "_js_harness.mjs"
probe_path = ROOT / "scripts" / ".probe_js_form.tmp.mjs"
probe_path.write_text(PROBE)
try:
    env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"),
           "JS_STUBS": "favorites,config-locator,llama-edit,polling,remote-cells,system-panels,cloud,topology-render,charts,dialogs",
           "RUNNERS_JSON": json.dumps(Contract.table("controller")["runners"]),
           "BUILD_ROW_JSON": json.dumps(BUILD_ROW),
           "BUILD_VALUES_JSON": json.dumps(Contract.table("build_values")),
           # mcFormatMtime — toLocaleDateString: the value depends on Node's locale and timezone.
           "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
    run = subprocess.run(
        probe_args(node, harness, probe_path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=60)
finally:
    probe_path.unlink(missing_ok=True)
if run.returncode != 0:
    print(run.stdout); print(run.stderr)
    print("js form FAILED: node вышел с кодом %d" % run.returncode)
    sys.exit(1)
got = json.loads(run.stdout.strip().splitlines()[-1])

print("модуль:")
_ICONS = {row["id"]: row["icon"] for row in Contract.table("controller")["runners"]}
check(got["buildChoice"] == [[BUILD_ROW["path"], "strata"], ["Qwen3-GGUF/Qwen/Q4_K_M/x.gguf", None]],
      f"#562: выбор модели несёт `runner` строки сборки; negative: у обычного GGUF его нет (got {got['buildChoice']})")
check(got["buildDrawn"] == [["Strata", _ICONS["strata"]], ["llama.cpp · vLLM (experimental)", _ICONS["llama-server"] + _ICONS["vllm"]]],
      f"#562: значок строки сборки называет её движок; negative: обычный GGUF носит значки llama.cpp и vLLM, как раньше (got {got['buildDrawn']})")
check(got["ratedChoices"] == [["rated/a/Q4/m.gguf", 5], ["plain/a/Q4/m.gguf", 0], ["loose.gguf", 0]],
      f"выбор модели знает оценку папки, в которой она лежит — число нажатий (issue #180) (владелец, 2026-10-31: «в месте, где выбираем»); negative: у другой модели и у файла прямо в библиотеке её нет (got {got['ratedChoices']})")
_form_js = (ROOT / "static" / "js" / "form.js").read_text(encoding="utf-8")
check('<span class="mc-item-name">${escapeHtml(fname)}</span>${ModelRating.markHtml(item.rating, t)}' in _form_js, "строка выбора рисует оценку сразу за именем файла")
check(got["exports"] == 41, "form.js экспортирует 41 имя (−mcOpen, −mcAwaitPick, #193; −getFamilyRecommendations, −familyRecChipHtml, "
      "+FormSpeculation, #651)")
_secret = got.get("secretField", {})
check('type="password"' in _secret.get("key", "") and 'autocomplete="off"' in _secret.get("key", "")
      and 'type="password"' not in _secret.get("cors", "x type=\"password\"") and 'value="*"' in _secret.get("cors", ""),
      f"#650: поле «Ключ API» рисует ключ точками (type=password) и просит браузер его не хранить; negative: другое поле — текст (got {_secret})")
check(got["tableCounts"] == {"whisper": 7, "moonshine": 8, "translate": 4},
      "строки выбора (#440) — из таблиц пакетов в реестре, одним кодом: размеры whisper, языки Moonshine, чекпоинты NLLB; "
      f"negative: у клона голоса (раннер не читает общий выбор) строк нет (got {got['tableCounts']})")
check(got["tableRows"] == [
    ["whisper", "small", "Whisper · small", 0.5, True],
    ["whisper", "tiny", "Whisper · tiny", None, False],
    ["moonshine", "es", "Moonshine · es", None, True],
    ["moonshine", "en", "Moonshine · en", None, False],
    ["translate", "facebook/nllb-200-3.3B", "NLLB · 3.3B", 17.6, True],
    ["translate", "facebook/nllb-200-distilled-600M", "NLLB · 600M distilled", None, False]],
      "строка стоит на папке слова в библиотеке и несёт раннер и слово; размер — у строки библиотеки этой папки; "
      "negative: слова нет в `onDisk` — строка тусклая, у Moonshine тоже (раньше «на диске» всегда); размера, которого библиотека "
      f"не знает, нет — ни «~250 MB», ни 0 (got {got['tableRows']})")
check(got["tableRowsRemote"] is True,
      "форма машины (tr-) тушит строки по тому же правилу, что своя: одно правило на все таблицы (раньше NLLB на машине не тускнел)")
check(got["tableNotSt"] == ["Qwen3-8B/Qwen/BF16"] and got["tableValuesOfBefore"] == 0,
      "negative: папка таблицы — не чекпоинт safetensors в выборе (её не предложат vLLM); значений прежнего выбора "
      f"«moonshine/<язык>» и папок кэша прежних раскладок нет (got {got['tableNotSt']}, {got['tableValuesOfBefore']})")
check(got["tableDrawn"] == [
    ["Moonshine · es", "small-streaming-es/moonshine-ai/quantized_26_08_24/", ["asr", "tts"], "🌙", None, False,
     "small-streaming-es/moonshine-ai/quantized_26_08_24 Moonshine · es"],
    ["NLLB · 3.3B", "nllb-200-3.3B/facebook/default/", ["translate"], "🔄", "17.6 GB", True,
     "nllb-200-3.3B/facebook/default NLLB · 3.3B"]],
      "строка таблицы в выборе: имя таблицы и строки, папка библиотеки под ним, знак и работы раннера из строки реестра, размер "
      f"библиотеки; negative: слова нет на диске контроллера — строка тусклая (got {got['tableDrawn']})")
a = got["alias"]
check(a[:2] == ["gemma-4-12b-it-q5_k_m", "qwen3.8-flash-next-ud-iq4_xs"],
      "алиас по умолчанию — имя модели строчными: GGUF без .gguf и без «-00001-of-00003» частей")
check(a[2:4] == ["faster-whisper-large-v3-turbo", "nllb-200-distilled-600m"],
      "defect-history (2026-10-25): папка кэша HF — по имени репозитория, без «models--Systran--»: так whisper стоял в списке "
      "моделей машины как models--systran--faster-whisper-large-v3-turbo")
check(a[4] == "qwen3-tts-12hz-1.7b-base", "safetensors — по папке модели, а не по папке формата, которой кончается путь")
check(a[5:] == ["x", "models--only", ""],
      "negative: «models» в начале имени — не кэш HF; папка без репозитория после «models--» остаётся как есть; нет пути — нет алиаса")
check(got["aliasNllb"] == ["nllb-200-distilled-600m", "default"],
      "папка библиотеки NLLB (#228) — по имени репозитория из каталога раннера; negative: такая же папка репозитория не из "
      f"таблицы не угадывается (got {got['aliasNllb']})")
check(got["familyGone"] == [],
      f"negative: чипов «Рекомендации для …» и кнопки «Применить рекомендации» больше нет: совет семейства — флаги в совете модели, "
      f"он идёт в алиасы по флагу (#651) (got {got['familyGone']})")
check(got["classicGone"] == [],
      f"negative: помощников классической формы одиночного сервера больше нет — Gemma-режимы, автошаблон, "
      f"сырой вывод; она ушла с ячейками контроллера в шаге 6.9 (got {got['classicGone']})")

print("readConfigForm — поля:")
rc = got["rc"]
check(rc["llama"]["n"] == 155 and rc["empty"]["n"] == 155,
      "конфиг всегда из 155 полей, даже с пустой формы — необязательный переключатель, о котором форма молчит, без ключа (#667), и в счёт идёт как поле (2026-11-08: −HOST, ячейка слушает петлю своей машины; −PORT, порт даёт скаут при старте; 1.3.512: +4 поля Strata; 1.3.515: +3 поля GR00T; 1.3.550: +TRUST_REMOTE_CODE; 1.3.697: +CPU_OFFLOAD_GB; "
      "1.3.555: +MAX_NUM_SEQS, KV_CACHE_DTYPE, REASONING_PARSER; 1.3.611: +TTS_ENGINE; 1.3.613: +PAGE_URL; 2.0.x: +STRATA_ENGRAM_FILE, STRATA_META_FILE; "
      "issue #127: +PLACE_THREADS, потоки места — их пишут плитки и карта памяти, и форма их сохраняет; "
      "issue #192: +MEMORY_CEILING_GB, мягкий предел памяти ячейки — его пишет скаут в область процесса при старте, ни один движок его не знает; "
      "issue #503: +LAZY_MODE, MOE_CACHE_MIB, MOE_CACHE_CPU_SHARE — где llama.cpp держит части модели: таблицу n-грамм на диске, кэш экспертов на карте и долю его промахов на CPU)")
check(rc["named"]["NAME"] == "gemma" and rc["namedWhisper"]["NAME"] == "ear" and rc["llama"]["NAME"] == "",
      "MODEL_NAME (1.3.507) — имя модели на входе машины, у любого раннера, без пробелов; поля нет — пусто")
check(rc["llama"]["CTX"] == "8192", "числовое поле обрезано от пробелов")
check(rc["llama"]["HAS_PORT"] is False and rc["empty"]["HAS_PORT"] is False,
      "negative: в конфиге нет PORT — даже когда на странице осталось поле порта: порт ячейки берёт её скаут при старте")
check(rc["llama"]["FA"] == "1" and rc["empty"]["FA"] == "0", "чекбокс → \"1\"; отсутствующий чекбокс → \"0\"")
check(rc["llama"]["THREADS"] == "", "отсутствующее числовое поле → \"\", не undefined")
check(rc["llama"]["KV"] is None,
      "negative (issue #122): конфиг самого контроллера (state.config: KV_OFFLOAD=\"0\") не говорит за ячейку — необязательный тумблер без "
      "пометки читается без ключа (с #667; не \"\") и при включённом чекбоксе; прежде скрипт старта контроллера вписывал его в каждую ячейку, которая о нём молчала")
check(rc["llama"]["MMAP"] is None and rc["llama"]["FIT"] is None,
      "необязательный тумблер без значения и не тронутый → без ключа — даже при включённом чекбоксе")
check(got["dirtyFit"] == "0", "тронутый (dirty) необязательный тумблер читает чекбокс: \"0\"")
check(got["prefixed"] == "9", "префикс формы \"tr-\" читает tr-THREADS, а не THREADS")
check(got["placeThreads"] == {"PLACE_THREADS": "16", "THREADS": "4"} and got["placeThreadsNone"] == ""
      and '<input id="tr-PLACE_THREADS" name="PLACE_THREADS" type="hidden"' in (ROOT / "static/index.html").read_text(encoding="utf-8"),
      "issue #127: потоки места из скрытого поля формы ячейки (index.html) сохраняются с ячейкой, рядом с THREADS оператора; "
      "negative: поля нет — пусто, не undefined")
check(got["hfLink"] == {"href": "/hf?q=Qwen%2FQwen3-GGUF", "text": "HF", "target": None, "rel": None, "cls": "mc-hf-link",
                        "title": "Open Qwen/Qwen3-GGUF in HF Browser", "stopped": 1, "other": False, "flat": False, "empty": False},
      "ссылка «HF» у поля модели — обычная ссылка на страницу HF каравана с репозиторием в запросе, в ЭТОЙ ЖЕ вкладке (2026-10-17): без target и без стрелки ↗; щелчок по ней не открывает список "
      "(stopPropagation); negative: у поля mmproj, у файла без папки репозитория и у пустого поля ссылки нет "
      f"(получено {got['hfLink']})")

check(got["comboFollows"] == {"opened": ["p.gguf", ["m/p.gguf"]], "written": [["Text only", [""]], ["q.gguf", ["m/q.gguf"]], ["x.gguf", []]], "pressed": ["p.gguf", ["m/p.gguf"]],
                              "heard": ["", "m/q.gguf", "m/x.gguf", "m/p.gguf"]},
      "#750: кнопка списка и отмеченная строка говорят то, что стоит в поле, кто бы его ни записал — нажатие, форма (CellForm.set) или чужое сохранение; "
      "прежде кнопка оставалась с проектором, который другой человек уже убрал. Файл, которого в списке нет, назван по имени и не отмечен "
      f"(получено {got['comboFollows']})")
check(rc["vllmTrusted"]["TRUST"] == "1" and rc["vllm"]["TRUST"] == "" and rc["empty"]["TRUST"] == "",
      "TRUST_REMOTE_CODE (--trust-remote-code у vLLM): отмеченный флажок → \"1\" (не \"on\" — значение флажка), неотмеченный и отсутствующий → \"\", а не \"0\"")

check(rc["vllmRecipe"]["SEQS"] == "8" and rc["vllmRecipe"]["KVDT"] == "fp8" and rc["vllmRecipe"]["PARSER"] == "nano_v3",
      "рецепт модели (--max-num-seqs, --kv-cache-dtype, --reasoning-parser): три поля читаются обрезанными от пробелов, как остальные текстовые поля vLLM")
check(rc["vllm"]["SEQS"] == "" and rc["vllm"]["KVDT"] == "" and rc["vllm"]["PARSER"] == "" and rc["empty"]["SEQS"] == ""
      and rc["empty"]["KVDT"] == "" and rc["empty"]["PARSER"] == "",
      "negative: поля не заполнены (или их нет на форме) — пустая строка, а не «0», «auto» и не undefined: пусто значит «флага нет»")

print("readConfigForm — раннер:")
check(got["deepseekDevices"] == ["CUDA1", None, None],
      "форма сохраняет карту Strata · DeepSeek. Пустое поле и поле другого раннера не попадают в конфиг")
check(rc["llama"]["RUNNER"] == "llama-server" and rc["llama"]["KIND"] == "", "RUNNER по умолчанию llama-server")
check(rc["command"]["RUNNER"] == "custom" and rc["command"]["KIND"] == "command" and rc["command"]["COMMAND"] == "run.sh --x",
      "command-ячейка: RUNNER custom, COMMAND обрезан")
check(rc["commandRunner"]["RUNNER"] == "custom-x", "явный RUNNER побеждает умолчание command-ячейки")
check(rc["seamless"]["RUNNER"] == "seamless", "RUNNER обрезан от пробелов")
check(all(rc[r]["MODEL_FILE"] == "" and rc[r]["MMPROJ_FILE"] == "" and rc[r]["DRAFT"] == "" for r in ("vllm", "whisper", "moonshine", "translate", "command")),
      "vllm/whisper/moonshine/translate/command сбрасывают MODEL_FILE, MMPROJ_FILE, SPEC_DRAFT_MODEL_FILE: модель такой ячейки — в поле "
      "её строки реестра (`modelField`), а не в общем выборе; NLLB до #440 хранил чужой MODEL_FILE — правило было списком id")
check(rc["voiceClone"].get("TTS") == "f5" and rc["voiceClone"]["MODEL_FILE"] == "" and rc["voiceClone"]["MMPROJ_FILE"] == ""
      and rc["voiceClone"]["DRAFT"] == "" and rc["llama"].get("TTS") == "",
      "клон голоса (1.3.611): движок сохраняется обрезанным, файла модели нет — раннер не читает общий выбор (sharedPicker "
      "ignored, по слову реестра); у llama.cpp поле пустое")
check(rc["personaplex"]["PAGE"] == "https://personaplex.example.org",
      "адрес страницы ячейки (1.3.613): у раннера, который отдаёт свою страницу (строка реестра `page`), он сохраняется обрезанным")
check(rc["pageOnLlama"]["PAGE"] == "" and rc["pageOnMinicpm"]["PAGE"] == "" and rc["empty"]["PAGE"] == "",
      "negative: у раннера без своей страницы адреса нет, даже если в поле что-то осталось; поля нет на форме — пусто")
check(rc["vllm"]["VLLM"] == "org/m", "VLLM_MODEL обрезан")
check(all(rc[r]["MODEL_FILE"] == "a.gguf" and rc[r]["MMPROJ_FILE"] == "mm.gguf" and rc[r]["DRAFT"] == "d.gguf" for r in ("seamless", "transcribe")),
      "seamless/transcribe СОХРАНЯЮТ модель — как есть, не в списке сброса")

print("readConfigForm — предел памяти (#730):")
ce = got["ceiling"]
check(ce["basalt44"] == "44" and ce["basalt40"] == "40" and ce["llama"] == "44",
      "предел памяти сохраняется у сборки Basalt (44, затем 40) и у llama.cpp (44) — обрезанным от пробелов")
check(ce["basaltEmpty"] == "" and ce["pkgEmpty"] == "",
      "negative: пустое поле хранится пустым, не «0»: предел считает Караван")
check(got["ceilingNames"] == [True, True],
      "одно имя поля предела памяти: константа, список numericFields и группа grpScope называют одно и то же")
check(ce["pkg44"] == "44" and ce["pkgNoBox"] is None,
      "движок с пакетным запуском (строка реестра с `start` без builtInForm и launcher) сохраняет предел; нет поля на форме — нет и ключа")

print("readConfigForm — каталог моделей:")
check(rc["llama"]["DIR"] == "/srv/models", "без поля — state.paths.modelsDir, хвостовой слеш срезан")
check(rc["dirField"]["DIR"] == "/x/y", "поле побеждает state, двойной хвостовой слеш срезан")

print("toggleChecked:")
tc = got["tc"]
check(tc["undef"] is True and tc["blank"] is True, "KV_OFFLOAD без значения/пробел → включён по умолчанию")
check(tc["off"] is False and tc["yes"] is True, "\"0\" → выкл, \"YES\" → вкл (formatBool)")
check(tc["nonDefault"] is False, "ENABLE_MLOCK без значения → выкл (не в списке default-on)")
check(tc["stateDefault"] is False, "без второго аргумента читает state.config (KV_OFFLOAD=\"0\")")

print("пути и шаблоны:")
check(got["paths"]["qwen"] == [True, False, False],
      "isQwenModelPath: регистронезависимо, null/undefined → false")
oc = got["oc"]
check(oc["noTpl"] == "/opt/llama/models/templates/openclaw-qwen.jinja" and oc["exists0"] is False,
      "без шаблонов — путь из state.paths.llamaHome, exists=false")
check(oc["withTpl"] == "/t/oq.jinja" and oc["exists1"] is True, "шаблон с openclaw+qwen в имени найден по регэкспу, exists=true")
check(got["byPath"] == ["a.gguf"], "modelsByPath — Map по path из state.models")

print("форматтеры:")
fmt = got["fmt"]
check(fmt["badge"] == '<span class="badge warn"><b></span>', "badge НЕ экранирует текст — как есть")
check(fmt["badgeNoKind"] == '<span class="badge ">x</span>', "badge без kind — пустой класс с пробелом, как есть")
check(fmt["mbadge"] == '<span class="mbadge mbadge-fault" title="a&quot;&lt;b" data-t="id&lt;1">T</span>',
      "mbadge экранирует title и data-t")
check(fmt["mbadgePlain"] == '<span class="mbadge mbadge-ok">T</span>', "mbadge без title/testId — без атрибутов")
jobs = fmt["jobs"]
check(jobs["llm"] == '<span class="mbadge mbadge-job" data-t="model-job-llm">⟦text⟧ LLM</span>',
      "positive: у обычной модели работа СКАЗАНА словом — раньше «LLM» выражалось тем, что про строку молчат")
check(jobs["two"] == ('<span class="mbadge mbadge-job" data-t="model-job-asr">⟦asr⟧ speech \u2192 text</span>'
                      '<span class="mbadge mbadge-job" data-t="model-job-tts">⟦tts⟧ text \u2192 speech</span>'),
      f"две работы — два чипа, в порядке словаря (got {jobs['two']})")
check(jobs["compound"] == '<span class="mbadge mbadge-job" data-t="model-job-speech-translate">⟦speech-translate⟧ speech \u2192 translation</span>',
      "составная работа несёт ОБА значка: 🌐 в одиночку читался бы как обычный перевод текста")
check(jobs["none"] == "" and jobs["unknown"] == "",
      "negative: работы нет или она неизвестна — чипа НЕТ, а не выдуманный «LLM»")
check(fmt["label"] == "p.gguf (4.1 GB) - Vision likely / Proj", "modelOptionLabel: vision + projector")
check(fmt["labelText"] == "p (1 GB) - Text", "modelOptionLabel: текстовая модель без проектора")
check(fmt["mtime"][:3] == ["", "", ""], "mcFormatMtime: 0, отрицательное, мусор → \"\"")
check(fmt["mtime"][3] == "Nov 14, 2023" and fmt["mtime"][4] == "Nov 14, 2023", "mcFormatMtime: секунды (число и строка) → короткая дата en_US")

print("mcFilterList:")
check(got["filter"]["q"] == [False, True, True], "фильтр регистронезависим; элемент без data-search прячется")
check(got["filter"]["blank"] == [False, False, False], "пустой запрос показывает всё")

print("modelChoiceOf:")
check(got["choice"]["normal"] == {"model": "", "mmproj": "", "draft": "x-d.gguf"} and got["choice"]["own"] == "own.gguf",
      f"перерисовка держит то, что стоит в списках, а модель контроллера в пустой список не приходит (2026-11-01) (got {got['choice']['normal']})")
check(got["choice"]["empty"] == ["||"] * 3,
      f"defect-history #750: пустой список — это выбор «нет»: проектор, черновик и модель из записи, с которой открыли форму, в него не возвращаются (got {got['choice']['empty']})")
check(got["choice"]["template"] == [False, True],
      f"#750, тот же приём: в списке шаблонов чата «текущим» назван тот, что стоит в поле; пустое поле не берёт шаблон контроллера (got {got['choice']['template']})")
check(got.get("redraw") == [True, ["gone/q/absent.gguf", True]] and "redrawError" not in got,
      "перерисовка списка сохраняет выбранной модель ячейки, даже если файла нет на диске "
      f"(got {got.get('redraw')}, {got.get('redrawError', '')})")

pb = got.get("planBar") or {}
check(pb.get("strata") == {"wontFit": False, "plan": True, "add": "13.6 GB"},
      "defect-history: форма Strata с выбранной моделью рисует её план — всё свободное на карте (13.6 ГБ) и строку "
      "«как она берёт память»; было «≈ 37.2 GB ✗ won't fit» по сумме llama на карте, где она работает "
      f"(живая проверка 2026-10-13) (got {pb.get('strata')})")
check(pb.get("strataShort") == {"wontFit": True, "plan": True, "add": "6.00 GB"},
      "на карте свободно 5.5 ГБ из нужных 6 — «won't fit» сразу, без запаса в 1 ГБ: скаут откажет ровно здесь "
      f"(got {pb.get('strataShort')})")
check(pb.get("vllm") == {"wontFit": True, "plan": True, "add": "28.7 GB"},
      "vLLM с моделью — его резерв (0.9 × 31.8 ГБ карты), а не сумма llama по файлу; при 13.6 ГБ свободных — "
      "не влезет; и строка под полосой: веса 36.5 ГБ не помещаются в резерв одной карты (CardShare) "
      f"(got {pb.get('vllm')})")
check(pb.get("vllmFits") == {"wontFit": True, "plan": False, "add": "28.7 GB"},
      "negative: та же карта и тот же резерв, но веса 10 ГБ в него помещаются — строки о весах нет (резерв по-прежнему не влезает в 13.6 свободных) "
      f"(got {pb.get('vllmFits')})")
check((pb.get("llama") or {}).get("plan") is False and (pb.get("llama") or {}).get("add") not in (None, "13.6 GB"),
      "negative: llama.cpp с той же моделью — по-прежнему своя цифра (доля VRAM при выгрузке слоёв), "
      f"без строки плана (got {pb.get('llama')})")
bo = got.get("barOptions") or {}
check(bo.get("hard") == {"wontFit": True, "total": "32.0 GB", "note": "&lt;b&gt;x&lt;/b&gt;"},
      f"точное правило: 6 ГБ на 5.5 свободных — «won't fit»; только её карта (32 ГБ); строка экранирована (got {bo.get('hard')})")
check(bo.get("grace") == {"wontFit": False, "total": "32.0 GB", "note": None},
      f"оценка без hard — запас 1 ГБ, как было: 6 на 5.5 ещё «впритык», строки плана нет (got {bo.get('grace')})")
check(bo.get("all") == {"wontFit": False, "total": "48.0 GB", "note": None},
      f"без cards — все карты машины, как было (got {bo.get('all')})")
bu = got.get("barUnknown") or {}
check(bu.get("unknown") == {"unknown": english("estimateUnknown"), "pools": True, "add": None, "select": None},
      "размер ячейки не известен (null, #418): над картиной машины полоса говорит словами «не известно», без «≈» и без отрезка ячейки "
      f"(got {bu.get('unknown')})")
check(bu.get("zero") == {"unknown": None, "pools": True, "add": None, "select": None},
      f"negative: 0 — ячейка ничего не добавляет, слов «не известно» нет, как было (got {bu.get('zero')})")
check(bu.get("select") == {"unknown": None, "pools": False, "add": None, "select": english("selectModelEstimate")},
      f"negative: без allowEmpty (llama.cpp без модели) — по-прежнему «выберите модель», без картины машины (got {bu.get('select')})")
check(bu.get("said") == {"unknown": "&lt;b&gt;start&lt;/b&gt; weighs", "pools": True, "add": None, "select": None},
      "#547: почему размер не известен, говорит вызывающий (сборка Qwen4: её карту считает старт) — полоса рисует его слова вместо слов "
      f"библиотеки, экранированными, над картиной машины (got {bu.get('said')})")
check(bu.get("saidKnown") == {"unknown": None, "pools": True, "add": None, "select": None},
      f"negative: размер известен (0) — строки «не известно» нет, какие бы слова ни дали (got {bu.get('saidKnown')})")
br = got.get("barRunning") or {}
check(br.get("running") == {"wontFit": False, "mine": "5.50 GB"},
      f"работающая ячейка уже держит свою память: полоса рисует её «this cell 5.50 GB» внутри занятого и ничего не добавляет (got {br.get('running')})")
check(br.get("stopped") == {"wontFit": True, "mine": None} and br.get("noCell") == {"wontFit": True, "mine": None},
      f"negative: остановленная ячейка и «ячейки нет» ничего не держат — те же 6 ГБ на 5.5 свободных «won't fit», без «this cell» (got {br.get('stopped')}, {br.get('noCell')})")
known, missing, restored, cpu, unset, values = got["batchLines"]
check(missing == unset == {"batch": None, "total": None, "runtime": "Batch size unknown", "fit": False, "buffersUnknown": True,
                           "barUnknown": True, "adds": False, "mapUnknown": True, "split": False, "verdict": "unknown"}
      and cpu == {**missing, "mapUnknown": False, "verdict": None},
      f"#679: пустые поля или роли исключают итог, старую полосу и прогноз размещения, в том числе на CPU {missing}, {unset}, {cpu}")
check(known == restored and known["batch"] == values["batch"] == 0.859375
      and all(line["total"] and line["fit"] and line["adds"] and line["split"] and line["verdict"] not in (None, "unknown")
              and not (line["buffersUnknown"] or line["barUnknown"] or line["mapUnknown"]) for line in (known, values)),
      "#679: поля и значения алиасов возвращают оценку, полосу и карту")
check(got.get("modelEstimate") == {"empty": [False, False, True, True, False, False], "saved": [True, True, False, True, False, True]},
      "ячейка без модели не получает оценку модели контроллера. Сохранённая модель даёт размер и подсказку про проектор "
      f"(got {got.get('modelEstimate')})")

print("строка оценки с черновиком спекуляции (живой случай 2026-10-27):")
dl = got.get("draftLine") or {}


def gb_of(text):
    """The number of a figure the line shows ("27.9 GB"), or None."""
    return float(text.split()[0]) if text and text.split()[0].replace(".", "", 1).isdigit() else None


mtp_line, none_line = dl.get("mtp") or {}, dl.get("none") or {}
check(mtp_line.get("hook") == "cards" and mtp_line.get("draft") == "1.28 GB" and mtp_line.get("model") == "16.4 GB",
      f"в строке своя часть «Draft 1.28 GB» с крючком cell-remote-draft (cards) — между MMProj и Files (got {mtp_line})")
check(gb_of(mtp_line.get("files")) is not None and gb_of(none_line.get("files")) is not None
      and abs(gb_of(mtp_line["files"]) - gb_of(none_line["files"]) - 1.28) < 0.06
      and abs(gb_of(mtp_line.get("runtime")) - gb_of(none_line.get("runtime")) - 1.28) < 0.06,
      f"positive (дефект): файлы и Runtime больше на 1.28 — черновик в сумме (got {mtp_line.get('files')}, {mtp_line.get('runtime')} "
      f"против {none_line.get('files')}, {none_line.get('runtime')})")
check(html_lib.unescape(mtp_line.get("note") or "") == "⟦mtp⟧ The draft's own KV cache is not counted.",
      f"под строкой сказано, что собственный KV-кэш черновика не посчитан, — а не пропущено молча (got {mtp_line.get('note')!r})")
for name in ("none", "noFile"):
    line = dl.get(name) or {}
    check(line.get("hook") is None and line.get("said") is False and line.get("note") is None and line.get("files") == "17.3 GB",
          f"negative ({name}): SPEC_TYPE none или файла нет — ни части «Draft», ни строки о нём; файлы — модель с проектором (got {line})")
ram_line = dl.get("ram") or {}
check(ram_line.get("hook") == "ram" and ram_line.get("draft") == "1.28 GB" and ram_line.get("runtime") == mtp_line.get("runtime")
      and html_lib.unescape(ram_line.get("note") or "").startswith("⟦mtp⟧ The draft is in RAM (SPEC_DRAFT_N_GPU_LAYERS 0)"),
      f"SPEC_DRAFT_N_GPU_LAYERS 0 — черновик в RAM: так и сказано, в целом он есть (got {ram_line})")
un_line = dl.get("unsized") or {}
check(un_line.get("hook") == "unsized" and un_line.get("draft") == "—" and un_line.get("runtime") == none_line.get("runtime")
      and html_lib.unescape(un_line.get("note") or "") == "⟦mtp⟧ The draft x/<b>mtp</b>.gguf is not in the library: neither its size nor its KV cache is counted."
      and un_line.get("raw") is False,
      f"черновика нет в библиотеке — «Draft —» и сказано, какого файла нет (экранировано), а не 0 в сумме (got {un_line})")

rp = got.get("ramPlan") or {}
check(rp["cache"]["holds"] == "conversation cache 8.0 GiB" and rp["cache"]["note"] is None,
      "кэш в RAM виден и без обещания весов на сборке, которая помещается на картах")
note = "keeps its weights in memory · needs 50.0 GB free, plus 2.00 GB left for the system"
check(rp.get("short") == {"add": "50.0 GB", "wontFit": True, "fill": "bad", "note": note, "ceiling": None, "ceilingTip": None,
                          "holds": None, "holdsTip": None, "mine": False, "vramNote": None},
      f"шкала RAM показывает обещание Strata: 51201 МиБ при 52 ГБ свободных и 2 ГБ, что скаут оставляет системе, — «≈ 50.0 GB ✗ won't fit», красный отрезок и строка под полосой (got {rp.get('short')})")
check(rp.get("exact", {}).get("wontFit") is False and rp.get("exact", {}).get("add") == "50.0 GB" and rp.get("exact", {}).get("fill") == "warn",
      f"boundary: ровно 50 ГБ (51200 МиБ) — влезает до МиБ, как режет скаут (MemoryLedger.short); запас меньше 1 ГБ — жёлтый (got {rp.get('exact')})")
check(rp.get("roomy", {}).get("wontFit") is False and rp.get("roomy", {}).get("fill") == "good" and rp.get("roomy", {}).get("add") == "40.0 GB",
      f"обещание 40 ГБ при 52 свободных — влезает, зелёный отрезок (got {rp.get('roomy')})")
check(rp.get("near", {}).get("fill") == "warn" and rp.get("near", {}).get("wontFit") is False and rp.get("near", {}).get("add") == "49.5 GB",
      f"49.5 ГБ при 52 − 2 = 50 «свободных» после запаса: влезает, но меньше ГБ в запасе — жёлтый, не красный (got {rp.get('near')})")
check(rp.get("none") == {"add": None, "wontFit": False, "fill": None, "note": None, "ceiling": None, "ceilingTip": None,
                         "holds": None, "holdsTip": None, "mine": False, "vramNote": None},
      f"negative: без плана (движок, которому контроллер ничего не обещает) на шкале RAM ничего, кроме занятого, — как было до 1.3.574; "
      f"и потолка нет: он считается из обещания (got {rp.get('none')})")
check(rp.get("ceiling", {}).get("note") == note and rp.get("ceiling", {}).get("ceiling") == "memory ceiling 53.0 GB"
      and rp.get("ceiling", {}).get("ceilingTip") == "the machine will let its assembly hold this much",
      f"строка под полосой RAM: потолок, который машина выставит этой сборке, — тот же ответ контроллера, что и обещание, и под ним (issue #183 шаг 3; "
      f"сборка Basalt держала 42.4 ГиБ под потолком 42.3 ГиБ, и форма про потолок молчала) (got {rp.get('ceiling')})")
check(rp.get("holds", {}).get("holds") == "while it works it holds 57.7 GB"
      and rp.get("holds", {}).get("holdsTip") == "weights 46.0 GB, cache 10.0 GB"
      and rp.get("holds", {}).get("ceiling") == "memory ceiling 53.0 GB" and rp.get("holds", {}).get("note") == note,
      f"под обещанием — строка того, что сборка будет держать, пока работает, а под ней потолок: обещание это веса, а к весам ид\n"
      f"дут кэш окна и буферы батчей, и ровно этой разницы не хватило сборке Basalt (issue #189); её подсказка называет части "
      f"(got {rp.get('holds')})")
check(rp.get("ceiling", {}).get("holds") is None,
      f"negative: плана потребности нет (части не взвешены, или контроллер их не слал) — строки «держит» нет, а не строка с нулём "
      f"вместо неё (got {rp.get('ceiling')})")
check(rp.get("noRoom", {}).get("wontFit") is False and rp.get("noRoomOver", {}).get("wontFit") is True,
      f"запаса системе нет (ответ без него) — обещание сравнивается со свободным как есть: 52 ГБ влезает, МиБ сверху — нет (got {rp.get('noRoom')}, {rp.get('noRoomOver')})")
check(rp.get("running", {}).get("add") is None and rp.get("running", {}).get("note") is None and rp.get("running", {}).get("wontFit") is False,
      f"negative: работающая ячейка уже держит память внутри «занято» — обещание поверх не рисуется, дважды не считается (got {rp.get('running')})")
check(rp.get("stopped", {}).get("wontFit") is True and rp.get("stopped", {}).get("add") == "50.0 GB",
      f"остановленная ячейка ничего не держит — обещание рисуется, как у новой (got {rp.get('stopped')})")

print("🎓 у CTX_SIZE — обученное окно одним нажатием:")
cn = got["ctxNative"]
check(cn["gguf"] == 262144, "заголовок GGUF выбранного файла — обученное окно (модель ещё не загружена)")
check(cn["ggufWins"] == 262144, "заголовок файла главнее стэша с карточки и плейсхолдера")
check(cn["running"] == 131072, "файла нет в каталоге — число с карточки запущенной ячейки, спрятанное редактором на поле")
check(cn["placeholder"] == 4096, "as-is: плейсхолдер прошлого прохода — последний источник")
check(cn["unknown"] == 0, "никто не знает — ноль, кнопки не будет")
title = ("Set CTX_SIZE to the trained window — 262144 tokens, what the weights were trained with. "
         "Going above it needs YaRN; going below saves KV memory.")
check(cn["state"][0] == {"hidden": False, "label": "262k", "title": title, "active": False},
      "подпись кнопки — само число, подсказка называет его обученным")
check(cn["state"][1]["active"] is True, "active, когда поле уже держит ровно это число")
check(cn["state"][2] == {"hidden": True, "label": "", "title": "", "active": False}, "без числа кнопка спрятана")
check(cn["state"][3] == "32.8k", "формат тот же, что у ⟦context-window⟧ на карточке")
check(cn["apply"] == [262144, "262144"], "нажатие пишет обученное окно в поле и возвращает его")
check(cn["applyNothing"] == [0, "100000"], "без числа поле не трогается")

print("💻 слово из имени репозитория:")
repo_rows = got["repoRows"]
check(repo_rows == ['<span class="mbadge mbadge-repo" title="Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF">⟦repository⟧ Coder</span>', None, None, None, None],
      f"пакет Coder назван по базовой модели (…GSQ-RCO-IQ1_M-…), и слово «Coder» стояло только в серой строке папки: на строке имени теперь чип 💻 Coder, подсказка — репозиторий; "
      f"negative: у базовой модели чипа нет, у Qwen3-Coder нет (слово уже в имени файла), у файла, которого нет на диске, и у распознавателя речи — тоже (got {repo_rows})")

print("работа папки в пикере (#363):")
check(got["folderJobs"] == [[["tts"], ["speech-translate"], ["llm"]], [[], [], []]],
      "работа строки папки — слово пакета, который заявил её архитектуру (строки раннеров в state); папку, которую не заявил "
      f"никто, берёт vLLM — чат; negative: строк раннеров нет — чипа нет, а не «LLM» по догадке (got {got['folderJobs']})")

print("📚 строка пикера из библиотеки:")
lib_rows = got["libRows"]
check(lib_rows[0] == {"lib": '<span class="mbadge mbadge-lib" title="In the library N&lt;AS, not on this disk" '
                             'data-t="model-in-library">⟦library⟧ N&lt;AS</span>', "llama": True},
      f"файл только из библиотеки — в пикере как любой другой (🦙: ячейка стартует и оттуда), с чипом 📚 и именем "
      f"библиотеки; имя экранировано и в тексте, и в подсказке (got {lib_rows[0]})")
check(lib_rows[1] == {"lib": None, "llama": True}, f"negative: файл с этого диска — без чипа ⟦library⟧ (got {lib_rows[1]})")
pmap = got["pickerMap"]
check(pmap == {"model": [["L/a/Q4/lib-Q4.gguf", True], ["L/a/Q4/loc-Q4.gguf", False]],
               "mmproj": [["L/a/Q4/mmproj-lib.gguf", True]], "draft": [["L/a/Q4/mtp-lib.gguf", True]]},
      f"пикер целиком: место файла доходит до всех трёх выборов — модели, проектора и черновика; строка с этого диска "
      f"без 📚 (got {pmap}, {got.get('pickerMapError')})")
check(got.get("splitRows") == [["S/a/IQ2/S-IQ2-00001-of-00002.gguf", False],
                               ["O/a/Q8/one-00001-of-00001.gguf", False],
                               ["W/a/Q4/whole-Q4.gguf", False],
                               ["H/a/Q8/half-00001-of-00003.gguf", True]] and got.get("splitError") is None,
      f"разбитый GGUF — один выбор, его первая часть (вторая часть Strata стояла в пикере моделью llama.cpp); "
      f"qwen4exp доступен под llama.cpp; пикер приглушает только отказ редактора; boundary: «часть 1 из 1» — "
      f"обычная модель (got {got.get('splitRows')}, {got.get('splitError')})")
check(got.get("splitSizes") == [["S/a/IQ2/S-IQ2-00001-of-00002.gguf", "68 GB \u00d72"], ["O/a/Q8/one-00001-of-00001.gguf", "1 GB"],
                               ["W/a/Q4/whole-Q4.gguf", "4 GB"], ["H/a/Q8/half-00001-of-00003.gguf", "5 GB \u00d71/3"]],
      f"модель из частей в пикере — размер ВСЕЙ модели и число частей («68 GB ×2»); недостающая часть названа («×1/3»: её нельзя запустить, а выглядела бы целой); "
      f"negative: целый файл и «часть 1 из 1» — без «×» (got {got.get('splitSizes')})")
check(got["stRows"] == [[True, True], [True, True]] and got.get("stPickError") is None,
      f"папка safetensors — в пикере на любой машине: скаут приносит её через контроллер или показывает, смонтировано ли что-нибудь или нет "
      f"(got {got['stRows']}, {got.get('stPickError')})")
check(got["specPick"] == [["gemma-4-31b-it/mtp/gemma-4-31B-it-MTP-Q8_0.gguf", "draft-mtp", True],
                          ["x/default/dflash-x.gguf", "draft-dflash", True],
                          ["", "draft-mtp", True],
                          ["", "", False]],
      f"выбор модели пишет черновик и его тип по одному правилу: голова из папки mtp/ — draft-mtp (было draft-simple); "
      f"negative: DFlash не получает тип из совета модели; без файла с MTP внутри — draft-mtp, совет --spec-type форма сама не пишет "
      f"(#651); без черновика и без MTP — пусто и выключено (got {got['specPick']})")
dd = got["draftDepth"]
check(dd["placed"] == ["", "draft-dflash", ["unheld"]],
      "глубина черновика — совет `--spec-draft-n-max 15` (блок 16 у DFlash минус один): правило совета кладёт её в алиас, которому "
      "команда айдишника сборки E1 даёт этот флаг (#651); у сборки на полях этот алиас не держит роли — поля у глубины нет (R0, "
      "#651 шаг 5.4c): выбор её не пишет и называет (unheld), а тип пишет по роли draft-type "
      f"(got {dd['placed']})")
check(dd["role"] == ["15", "draft-dflash", []],
      "R0, вторая сторона: держи алиас глубины роль, которую строка реестра движка хранит в поле (роль теста draft-depth → "
      "SPEC_DRAFT_N_MAX), — выбор пишет глубину в это поле и ничего не называет: форма берёт поля ролей по строке своего раннера "
      f"(FormAliases.of); negative к «placed» выше (got {dd['role']})")
check(dd["typed"] == ["7", "draft-dflash", ["unheld"]] and dd["ours"] == ["4", "draft-dflash", ["unheld"]],
      "negative: поле SPEC_DRAFT_N_MAX выбор не трогает — ни набранную глубину, ни записанную прошлым выбором: "
      f"aliasFields контроллера страница не читает (got {dd['typed']}, {dd['ours']})")
check(dd["noAlias"] == ["", "draft-dflash", ["none"]],
      "negative: на E1 нет алиаса с флагом --spec-draft-n-max — глубина не записана, и форма её называет: поле по имени не "
      f"угадывается (got {dd['noAlias']})")
check(dd["noBlock"] == ["", "draft-dflash", []],
      f"файл без размера блока и модель без совета глубины — совета нет, писать и называть нечего (got {dd['noBlock']})")
check(dd["strata"] == ["", "stale", []],
      "negative: Strata — у её сборки нет роли draft-type и совета llama.cpp: форма не пишет ей ни тип, ни глубину "
      f"(got {dd['strata']})")
dl = got["draftLayers"]
check(dl["picked"] == ["x/default/dflash-x.gguf", "999"] and dl["over"] == ["x/default/dflash-x.gguf", "999"],
      "#651: выбор файла черновика пишет draft-layers = 999 через роль (как строка полей ставила --gpu-layers-draft 999 каждому "
      f"файлу черновика; умолчание llama.cpp — auto); другой файл — 999 поверх числа, набранного для прежнего (got {dl['picked']}, {dl['over']})")
check(dl["kept"] == ["x/default/dflash-x.gguf", "20"] and dl["gone"] == ["", ""],
      "negative: файл тот же — число оператора остаётся; выбор убрал файл — число уходит вместе с ним, как в переносе "
      f"(got {dl['kept']}, {dl['gone']})")
check(dl["strata"][1] == "7" and dl["roleless"] == ["x/default/dflash-x.gguf", "7"],
      "negative: у Strata роли draft-layers нет — форма это поле не пишет; движок, чья строка реестра не держит роль, получает новый "
      f"файл черновика, а поле слоёв — нет (got {dl['strata']}, {dl['roleless']})")
check(dd["unread"] == ["", "draft-dflash", ["unread"]] and dd["came"] == ["", "", None, ["unheld"], 2],
      "алиасы не прочитаны — глубина не записана и названа (unread), тип записан; чтение спрошено один раз на выбор, а его ответ "
      f"называет глубину, которую не держит ни одно поле сборки на полях (got {dd['unread']}, {dd['came']})")
yr = got["yarn"]


def said(key, **words):
    """An en.js string with its placeholders filled, as t() fills them."""
    text = english(key)
    for name, word in words.items():
        text = text.replace("{" + name + "}", str(word))
    return text


YARN_WORDS = "--rope-scaling yarn --rope-scale 3.06 --yarn-orig-ctx 32768"
TOLD = "--override-kv qwen3.context_length=int:100000"
YARN_HINT = said("ctxYarnHint", native=32768, factor="3.06")
PUT = said("yarnToldPut", told=TOLD)
UNSET_TITLE = said("yarnChipUnsetTitle", factor="3.06", words=YARN_WORDS)
SET_TITLE = said("yarnChipSetTitle", flags="--rope-scaling, --rope-scale, --yarn-orig-ctx")
check(yr["unset"] == {"hint": YARN_HINT, "state": "unset", "shown": True, "disabled": False, "cls": "yarn-chip unset",
                      "text": english("yarnChipUnset"), "title": f"{UNSET_TITLE} {PUT}"},
      "#651: окно 100000 при обученных 32768 — подсказка говорит правду: без YaRN llama-server обрежет окно до 32768; чип «YaRN не "
      f"задан» говорит, что запишет нажатие: ×3.06 тремя флагами и пару --override-kv в EXTRA_ARGS (got {yr['unset']})")
check(yr["written"] == [["yarn", "3.06", "32768", TOLD], ["input", "change"], 1, ["8192", "", "", ""]],
      "нажатие пишет весь рецепт, как перенос: совет правилом совета в значения алиасов rope-scaling, rope-scale и yarn-orig-ctx "
      "айдишника E1 одной записью формы (CellForm.write) — фактор вверх до сотых, окно обучения — и пару "
      "--override-kv <arch>.context_length=int:<окно> в свои слова: поле EXTRA_ARGS слышит input и change, как запись формы; окно "
      f"сборка берёт из своих значений (роль context), поля, что оставил перенос, не тронуты (got {yr['written']})")
check(yr["set"]["state"] == "set" and yr["set"]["hint"] is None and yr["set"]["text"] == english("yarnChipSet")
      and yr["set"]["cls"] == "yarn-chip set"
      and yr["set"]["title"] == f"{SET_TITLE} {said('yarnToldTake', told=TOLD)}",
      "«YaRN задан» форма читает тем же правилом и по окну: алиас --rope-scaling держит yarn, фактор и пара — от этого окна; title "
      f"говорит прямо, что нажатие уберёт три значения и пару, а другие слова останутся (got {yr['set']})")
check(yr["cleared"][0] == ["", "", "", ""] and yr["cleared"][1]["state"] == "unset",
      f"нажатие на заданный YaRN убирает три значения и пару, и чип снова предлагает записать (got {yr['cleared']})")
check(yr["ownBefore"]["state"] == "unset" and yr["ownWritten"] == [
        ["yarn", "3.06", "32768", "--jinja --override-kv qwen3.context_length=int:100000 -fa on"], "set"],
      "в своих словах уже есть --override-kv с qwen3.context_length — чип меняет его число на окно и второй такой не пишет; "
      f"другие слова стоят как стояли (got {yr['ownBefore']}, {yr['ownWritten']})")
check(yr["ownTitle"] == f"{SET_TITLE} {said('yarnToldTake', told=TOLD)}" and yr["ownCleared"] == ["", "", "", "--jinja -fa on"],
      "«YaRN задан» убирает три значения и пару, которая стоит как есть, а --jinja и -fa on оставляет "
      f"(got {yr['ownTitle']}, {yr['ownCleared']})")
check(yr["quoted"] == [["yarn", "3.06", "32768", "--override-kv=\"qwen3.context_length=int:100000\""], "set",
                       ["", "", "", ""]],
      "пара через = и в кавычках — та же пара: число меняется на месте, кавычки остаются; нажатие на «задан» её убирает "
      f"(got {yr['quoted']})")
LIST = "--override-kv tokenizer.ggml.add_bos_token=bool:false,qwen3.context_length=int:100000"
check(yr["list"][0] == ["yarn", "3.06", "32768", LIST] and yr["list"][1]["state"] == "set"
      and yr["list"][1]["title"] == SET_TITLE and yr["listCleared"] == ["", "", "", LIST],
      "ключ модели внутри списка ключей одного --override-kv (llama.cpp берёт список через запятую) — чип меняет число там и второй "
      "пары не пишет; список — слова оператора: «задан» его не трогает, и title не обещает убрать пару "
      f"(got {yr['list']}, {yr['listCleared']})")
check(yr["otherArch"] == ["yarn", "3.06", "32768", f"--override-kv llama.context_length=int:65536 {TOLD}"],
      f"negative: ключ другой архитектуры — не окно этой модели: чип его не трогает и пишет свою пару (got {yr['otherArch']})")
FRESH_120 = "--rope-scaling yarn --rope-scale 3.67 --yarn-orig-ctx 32768 --override-kv qwen3.context_length=int:120000"
check(yr["stale"][0]["state"] == "stale" and yr["stale"][0]["cls"] == "yarn-chip stale" and yr["stale"][0]["disabled"] is False
      and yr["stale"][0]["text"] == english("yarnChipStale")
      and yr["stale"][0]["hint"] == said("yarnStale", window=120000, held=f"{YARN_WORDS} {TOLD}", fresh=FRESH_120)
      and yr["stale"][0]["title"] == said("yarnChipStaleTitle", words="--rope-scaling yarn --rope-scale 3.67 --yarn-orig-ctx 32768")
      + " " + said("yarnToldPut", told="--override-kv qwen3.context_length=int:120000"),
      "окно сборки поменялось (100000 → 120000), а --rope-scale и число в --override-kv посчитаны от прежнего — форма говорит это "
      f"под полем окна: что в сборке и что нужно окну (got {yr['stale'][0]})")
check(yr["stale"][1] == ["yarn", "3.67", "32768", "--override-kv qwen3.context_length=int:120000"] and yr["stale"][2] == "set",
      f"клик по чипу пишет рецепт заново: ×3.67 и окно 120000 в той же паре (got {yr['stale'][1:]})")
check(yr["staleTold"][0]["state"] == "stale"
      and yr["staleTold"][0]["hint"] == said("yarnStale", window=100000,
                                             held=f"{YARN_WORDS} --override-kv qwen3.context_length=int:65536",
                                             fresh=f"{YARN_WORDS} {TOLD}")
      and yr["staleTold"][1] == ["yarn", "3.06", "32768", TOLD],
      "фактор по окну, а число в --override-kv — от прежнего окна: тоже «не по окну», нажатие меняет число "
      f"(got {yr['staleTold']})")
check(yr["untold"][0]["state"] == "stale"
      and yr["untold"][0]["hint"] == said("yarnStale", window=100000, held=YARN_WORDS, fresh=f"{YARN_WORDS} {TOLD}") + " "
      + said("yarnUntold", native=32768)
      and yr["untold"][1] == ["yarn", "3.06", "32768", TOLD] and yr["untold"][2] == "set",
      "три значения YaRN без пары: подсказка говорит правду — без --override-kv llama-server обрежет окно до 32768; нажатие "
      f"дописывает пару (got {yr['untold']})")
check(yr["staleOff"][0]["state"] == "stale" and yr["staleOff"][0]["disabled"] is False
      and yr["staleOff"][0]["hint"] == said("yarnStaleOff", window=30000, native=32768, held=f"{YARN_WORDS} {TOLD}")
      and yr["staleOff"][1] == ["", "", "", "--jinja"],
      "окно стало меньше обученного, а YaRN в сборке остался — форма говорит это, нажатие убирает три значения и пару, --jinja "
      f"остаётся (got {yr['staleOff']})")
check(yr["within"] == {"hint": None, "state": "none", "shown": False, "disabled": False, "cls": "yarn-chip", "text": "", "title": ""},
      f"negative: окно не больше обученного — ни подсказки, ни чипа (got {yr['within']})")
check(yr["setWithin"]["state"] == "set" and yr["setWithin"]["hint"] is None and yr["setWithinCleared"] == ["", "", "", ""],
      "YaRN от своего исходного окна (8192 → 16384), окно в пределах обучения — пара не нужна: чип показывает «задан» и убирает "
      f"по нажатию (got {yr['setWithin']}, {yr['setWithinCleared']})")
check(yr["linear"]["state"] == "unset",
      f"negative: --rope-scaling linear — не YaRN: чип «не задан» (got {yr['linear']})")
check(yr["noArch"][0]["hint"] == f"{YARN_HINT} {english('yarnUnplaced')} {english('yarnToldUnknown')}"
      and yr["noArch"][0]["disabled"] is True and yr["noArch"][0]["title"] == UNSET_TITLE and yr["noArch"][1] == ["", "", "", ""],
      "архитектура модели неизвестна — ключа для --override-kv нет: чип выключен, под полем названо почему, нажатие не пишет и трёх "
      f"значений (растянутые позиции в обрезанном окне хуже, чем ничего; так делали перенос и старый код) (got {yr['noArch']})")
check(yr["prism"][0]["state"] == "unset" and yr["prism"][0]["title"] == f"{UNSET_TITLE} {PUT}" and yr["prism"][0]["disabled"] is False
      and yr["prism"][1] == ["yarn", "3.06", "32768", f"--jinja {TOLD}"] and yr["prism"][2] == "set"
      and yr["prism"][3] == ["", "", "", "--jinja"],
      "PrismML ведёт себя так же: алиасы YaRN его айдишника пишут три значения, пара ложится в его свои слова; «задан» убирает "
      f"три значения и пару, --jinja остаётся (got {yr['prism']})")
NO_SCALE = said("bvAdviceNone", words="--rope-scale 3.06", id="E1", flag="--rope-scale")
check(yr["noScale"]["hint"] == f"{YARN_HINT} {english('yarnUnplaced')} {NO_SCALE}" and yr["noScale"]["disabled"] is True
      and yr["noScaleWritten"] == ["", "", "", ""],
      "на E1 нет алиаса с --rope-scale — это слово названо под полем, как пропущенный совет модели; рецепт без него не целый: "
      f"чип выключен, нажатие ничего не пишет (got {yr['noScale']}, {yr['noScaleWritten']})")
UNHELD = " ".join(f"{english('yarnUnplaced')} {said('bvAdviceUnheld', words=w, aliases=a)}"
                  for w, a in (("--rope-scaling yarn", "RoPE scaling method"), ("--rope-scale 3.06", "RoPE context factor"),
                               ("--yarn-orig-ctx 32768", "YaRN original context, tokens")))
check(yr["onFields"][0]["hint"] == f"{YARN_HINT} {UNHELD}" and yr["onFields"][0]["disabled"] is True
      and yr["onFields"][1] == ["100000", "yarn", "3.06", "32768", ""],
      "#651 5.4c, R0: сборка на полях — три алиаса YaRN не держат роли, и ни одно поле сборки не держит их значения, что бы ни "
      "говорил aliasFields контроллера: каждое слово названо со словами выхода на значения, чип выключен, нажатие ничего не пишет; "
      "окно такой сборки и чип под ним вкладка «Настройки» прячет (R3, test_js_cell_settings.py) "
      f"(got {yr['onFields']})")
UNREAD = " ".join(f"{english('yarnUnplaced')} {said('bvAdviceUnread', words=w)}"
                  for w in ("--rope-scaling yarn", "--rope-scale 3.06", "--yarn-orig-ctx 32768"))
check(yr["unread"][0]["hint"] == f"{YARN_HINT} {UNREAD}" and yr["unread"][0]["disabled"] is True and yr["unread"][1] == 1
      and yr["unreadPressed"] == ["", "", "", ""],
      "алиасы не прочитаны — все три слова названы, чип выключен, нажатие ничего не пишет; чтение спрошено один раз "
      f"(got {yr['unread']}, {yr['unreadPressed']})")
comp = got["companions"]
check(comp["errors"] == [None], f"пикеры рисуются без ошибок (got {comp['errors']})")
check(comp["siblings"] == [["G/b/Q8/mmproj-g.gguf"], ["G/b/Q8/mtp-g.gguf", "G/b/default/mtp-d.gguf"]],
      f"пикеры предлагают компаньонов так, как их назвал сервер: проектор и черновик из соседней папки кванта Q8_0 и из default/, "
      f"а не только из своей папки; negative: файлы чужого репозитория (H/c) не предложены (got {comp['siblings']})")
check(comp["labels"] == [True, True, False, True],
      f"пустой пункт проектора — «только текст», пустой пункт черновика — «без черновика», а не слова про mmproj (got {comp['labels']})")
check(comp["stale"] == [["G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf"], ["G/b/Q8/mmproj-g.gguf", "G/b/default/mtp-d.gguf"]],
      "положительный и отрицательный: сохранённые компаньоны чужого репозитория заменены предложением модели; компаньоны из соседней папки "
      f"кванта и из default/ — это компаньоны модели, они остаются (got {comp['stale']})")
check(comp["taken"] == [["llama-server", "G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf"], ["pkg", "G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf"],
                        ["basalt", "H/c/Q4/mmproj-h.gguf", "H/c/Q4/mtp-h.gguf"], ["pkg-half", "G/b/Q8/mmproj-g.gguf", "H/c/Q4/mtp-h.gguf"],
                        ["unlisted", "G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf"]],
      "issue #712 (I6): форма поправляет только тех спутников, которых берёт движок сборки. У Basalt (его ряд называет файлом только модель, "
      "строка — ни черновика, ни проектора) сохранённые файлы другого репозитория остаются, как сохранены: форма сама не делает сборку другой; negative: те же файлы "
      "у llama.cpp и у пакета, чья строка называет оба поля, заменены предложением модели, как раньше; пакет, чья строка называет только "
      f"проектор, поправляет проектор и держит черновик; ряд без списка файлов (vLLM, команда) не говорит, что не берёт: поправляет, как раньше "
      f"(получено {comp['taken']})")
check(got["pairedDraft"] == [[["O/o/IQ2_XS/mtp-q2_0.gguf"], "O/o/IQ2_XS/mtp-q2_0.gguf"], [["O/o/IQ2_XS/mtp-q2_0.gguf"], ""], [[], ""]],
      "defect-history (2026-10-17): the Coder's pack has no draft in its own repository; the server lists the original's draft layer for it "
      "(by architecture), and the picker OFFERS that other repository's file and KEEPS it when the cell holds it; negative: with nothing "
      "chosen nothing is written by the redraw, and a model whose row does not list the file is offered none and loses it "
      f"(got {got['pairedDraft']})")
check(comp["unknownModel"] == [["Z/q/mmproj-z.gguf"], ["Z/q/mtp-z.gguf"]],
      f"модель, которой сервер не знает (путь набран руками): остаётся одно правило — своя папка (got {comp['unknownModel']})")
check(comp["noRow"] == [[], []],
      f"ответ без списков (сервер старой версии): то же единственное правило — своя папка; в папке Q5 компаньонов нет (got {comp['noRow']})")
check(got["pickThenWrite"] == ["G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf", "draft-mtp", True],
      "выбор модели пишет проектор и черновик в пикеры, у которых уже варианты ЭТОЙ модели (соседняя папка кванта): значения остались, "
      f"тип — draft-mtp, ускорение включено; пикеры с вариантами прежней модели значения сбросили бы (got {got['pickThenWrite']}, {got.get('pickThenWriteError')})")
check(got["opened"] == [["basalt", "H/c/Q4/mmproj-h.gguf", "H/c/Q4/mtp-h.gguf", None], ["llama-server", "G/b/Q8/mmproj-g.gguf", "G/b/Q8/mtp-g.gguf", None]],
      "issue #712 (I6): форма, открытая на сохранённой сборке Basalt, держит проектор и черновик, как они сохранены, — Сохранить не сотрёт их, "
      "и отпечаток вопроса окна тот же; negative: у llama.cpp те же чужие файлы заменены предложением модели, как раньше "
      f"(получено {got['opened']})")
own = got["ownCompanions"]
check(own["strataDs"] == ["D/i/default/mmproj-d.gguf", "U/u/Q8_0/dspark-d.gguf", "", ["", "U/u/Q8_0/dspark-d.gguf"],
                         ["U/u/Q8_0/dspark-d.gguf"], None],
      "раннер, который сам находит спутников модели (ownCompanions — наборы DeepSeek в Strata): открытие формы оставляет проектор и драфтер, "
      "которые назвала ячейка, хотя список моделей их модели не сопоставил и они из другого репозитория; драфтер предложен по имени; "
      "тип ускорения форма не пишет: роли draft-type у этой сборки нет, её строка берёт драфтер по файлу (--dspark), #651 "
      f"(got {own['strataDs']})")
check(own["llama"] == ["", "", "", [""], [], None],
      "negative: те же файлы у llama-server — чужой репозиторий, «устаревшие», и подсказка списка (ничего) ложится поверх: "
      f"правило списка для остальных раннеров прежнее (got {own['llama']})")
check(got["heldDraft"] == [["x/mtp/d.gguf", "draft-mtp", True], ["", "", False]],
      "тип ускорения следует за тем, что поле УДЕРЖАЛО: поле приняло черновик — draft-mtp включён; поле значения не приняло "
      f"(нет такого пункта) — тип пуст и ускорение выключено, а не draft-mtp без файла (got {got['heldDraft']})")
pl = got["previewsLast"]
check(pl["pick"] == [["tr-", "m", "x/mtp/d.gguf", "typed"]],
      f"выбор модели рисует превью ОДИН раз и ПОСЛЕ записей: рисунок видит новый алиас и новый черновик (было: старые — "
      f"превью называло прежнюю модель); negative: имя модели, набранное оператором, алиас не трогает (got {pl['pick']})")
check(pl["pickOverTyped"] == [["tr-", "m", "x/mtp/d.gguf", "typed"]],
      f"явный выбор заменяет и алиас, набранный руками, — и превью рисуется уже с новым (got {pl['pickOverTyped']})")
check(pl["openKeepsSaved"] == [["tr-", "saved-alias", "x/mtp/d.gguf", "typed"]],
      f"negative: открытие формы не затирает сохранённый алиас, а превью всё равно рисуется после автозаполнения "
      f"(got {pl['openKeepsSaved']})")
check(pl["openFillsEmpty"] == [["tr-", "m", "x/mtp/d.gguf", "typed"]],
      f"positive: открытие формы дописывает пустой алиас — и превью рисуется после этого (got {pl['openFillsEmpty']})")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail: print("  - " + m)
    sys.exit(1)
print("js form OK: настоящий модуль в node, форма ячейки значениями")
