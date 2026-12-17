#!/usr/bin/env python3
"""Snapshot of the cell form's previews: they follow what the operator does — a model pick, a typed edit.

A pick rewrites the runner, alias and helper fields. Each edit or pick must ask
for the final settings. The request pins check those fields, and the drawing
pins supply controller replies without starting a server.

Run: python3 scripts/test_js_cell_previews.py
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(ROOT))
from _js_pins import run  # noqa: E402
from _contract import Contract  # noqa: E402

LLAMA = "llama-3.3-70b-instruct-q4_k_m.gguf"
GEMMA = "gemma-3-27b-it-q4_k_m.gguf"
STRATA_1 = "Q/I/IQ2_XS/Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf"
STRATA_1_MTP = "Q/I/IQ2_XS/mtp-q2_0.gguf"
STRATA_2 = "Q/J/Q4_0/Qwen3.8-Flash-Next-Q4_0-00001-of-00002.gguf"
STRATA_2_MTP = "Q/J/Q4_0/mtp-q2_0.gguf"
UNSLOTH = "Q/unsloth/Q4_K_XL/Qwen3.8-Flash-Next-Q4_K_XL.gguf"
UNSLOTH_MTP = "Q/unsloth/default/mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf"
ASR_1 = "stt/gigaam-v2.gguf"
ASR_2 = "stt/gigaam-v3.gguf"
GR00T_1 = "GR00T-N1.7-3B/nvidia/BF16"
GR00T_2 = "GR00T-N1.6-3B/nvidia/BF16"
SEAMLESS_1 = "seamless-m4t-v2-large/facebook/BF16"
SEAMLESS_2 = "seamless-m4t-medium/facebook/BF16"
QWEN = "Qwen3-8B/Qwen/BF16"
MISTRAL = "Mistral-7B/mistralai/BF16"
PORT = "22002"
#: A Qwen4-35B-A3B build where the library keeps it (#529): its `.strata` file, the model a Strata cell of the build names (#546).
QWEN4 = next(path for path in json.loads((ROOT / "scripts/fixtures/strata-qwen4-places.json").read_text(encoding="utf-8"))["sets"]["compact"]
             if path.endswith(".strata"))

MODELS = [
    {"path": LLAMA, "kind": "model", "ggufMeta": {"architecture": "llama"}},
    {"path": GEMMA, "kind": "model", "ggufMeta": {"architecture": "gemma3"}},
    {"path": STRATA_1, "kind": "model", "ggufMeta": {"architecture": "qwen4exp"}, "suggestedDraft": UNSLOTH_MTP,
     "compatibleStrataDrafts": [STRATA_1_MTP, STRATA_2_MTP]},
    {"path": STRATA_1_MTP, "kind": "draft"},
    {"path": STRATA_2, "kind": "model", "ggufMeta": {"architecture": "qwen4exp"}, "suggestedDraft": UNSLOTH_MTP,
     "compatibleStrataDrafts": [STRATA_2_MTP]},
    {"path": STRATA_2_MTP, "kind": "draft"},
    {"path": UNSLOTH, "kind": "model", "ggufMeta": {"architecture": "qwen4exp"}, "suggestedDraft": UNSLOTH_MTP},
    {"path": UNSLOTH_MTP, "kind": "draft", "ggufMeta": {"architecture": "qwen35"}},
    {"path": ASR_1, "kind": "model", "ggufMeta": {"sttVariant": "gigaam"}},
    {"path": ASR_2, "kind": "model", "ggufMeta": {"sttVariant": "gigaam"}},
]
ARTIFACTS = [
    {"path": GR00T_1, "name": "GR00T-N1.7-3B", "arch": "Gr00tN1d7", "format": "bf16"},
    {"path": GR00T_2, "name": "GR00T-N1.6-3B", "arch": "Gr00tN1d7", "format": "bf16"},
    {"path": SEAMLESS_1, "name": "seamless-m4t-v2-large", "arch": "seamless_m4t_v2", "format": "bf16"},
    {"path": SEAMLESS_2, "name": "seamless-m4t-medium", "arch": "seamless_m4t_v2", "format": "bf16"},
    {"path": QWEN, "name": "Qwen3-8B", "arch": "qwen3", "format": "bf16"},
    {"path": MISTRAL, "name": "Mistral-7B", "arch": "mistral", "format": "bf16"},
]

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const cp = await import(pathToFileURL(process.env.JS_ROOT + "/command-preview.js").href);
const le = await import(pathToFileURL(process.env.JS_ROOT + "/llama-edit.js").href);
const rc = await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href);
const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);
const REG = __REG__, MODELS = __MODELS__, ARTIFACTS = __ARTIFACTS__, VLLM_REPLY = __VLLM_REPLY__;
const freshState = () => st.setState({ config: {}, runners: REG, artifacts: ARTIFACTS, models: MODELS, paths: {} });
const freshTopology = (nodes = []) => st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes });
globalThis.__stubReturns = { "dialogs.appConfirm": async () => true };

const el = (props = {}) => ({ value: "", dataset: {}, style: { removeProperty() {}, setProperty() {} }, textContent: "", innerHTML: "",
  classList: { add() {}, remove() {}, toggle() {}, contains: () => false },
  addEventListener() {}, closest: () => null, querySelector: () => null, querySelectorAll: () => [], prepend() {}, ...props });
const aliasField = (value = "", auto = true) => el({ value, dataset: auto && value ? { autoAlias: value } : {} });
// The model field. The page registers its change listeners on the first one it
// meets, once (fillCellForm); LISTENERS keeps them, in the order they came,
// and every later field runs them as a browser's dispatch would.
const LISTENERS = [];
let capturing = true;
// The form's own input and change listeners, kept the same way: what an edit of any field runs.
const FORM = { input: [], change: [] };
const formField = () => el({ addEventListener(ev, fn) { if (capturing && FORM[ev]) FORM[ev].push(fn); } });
const modelField = (value) => el({ value, closest: () => ({ style: {}, classList: { remove() {} } }),
  addEventListener(ev, fn) { if (capturing && ev === "change") LISTENERS.push(fn); },
  dispatchEvent(ev) { for (const fn of LISTENERS) fn(ev); return true; } });
const page = (over = {}) => {
  const scriptPanel = el({ style: { display: "none" } });
  // The Loop switch of the Strata panel (#547): its box, inside the panel the form's loader walks, and the block that shows or hides it,
  // in a display of neither answer until the form says one.
  const loopBox = el({ id: "tr-STRATA_LOOP", tagName: "INPUT", type: "checkbox", checked: over.loop ?? false, defaultChecked: false });
  globalThis.__fields = {
    "tr-STRATA_LOOP": loopBox,
    "tr-strataLoop": el({ style: { display: "unset" } }),
    "tr-strataFields": el({ querySelectorAll: () => [loopBox] }),
    toast: el(),
    cellEditor: el(),
    "tr-MODEL_FILE": modelField(over.model ?? "__LLAMA__"),
    "tr-ALIAS": over.alias ?? aliasField("llama-3.3-70b-instruct-q4_k_m"),
    "tr-MODEL_NAME": el({ value: over.modelName ?? "" }),
    "tr-RUNNER": el({ value: over.runner ?? "llama-server" }),
    "tr-CELL_KIND": el(),
    "tr-SPEC_DRAFT_MODEL_FILE": el({ value: over.draft ?? "" }),
    "tr-PORT": el({ value: "__PORT__" }),
    llamaRemoteEditForm: formField(),
    "tr-SEAMLESS_TGT_LANG": el(), "tr-TRANSLATE_MODEL": el(), "tr-TRANSLATE_SRC_LANG": el(), "tr-TRANSLATE_TGT_LANG": el(),
    "tr-MOONSHINE_MODEL": el(), "tr-COMMAND": el(), "tr-ENV": el(), "tr-QUANTIZATION": el(),
    "tr-cmdPreview": el(),
    "tr-scriptMeta": el(),
    "tr-scriptPreview": el({ closest: () => scriptPanel }),
    "tr-strataDraft": el(),
    "tr-previewCmdline": el(),
    "tr-currentCmdline": el(),
  };
  return globalThis.__fields;
};
const F = () => globalThis.__fields;
const reset = () => {
  freshState(); freshTopology(); page();
  rc.CELL_FORM.held.hostId = "h1";
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {};
  for (const k of Object.keys(cp._cmdPreviewTimers)) clearTimeout(cp._cmdPreviewTimers[k]);
};
freshState(); freshTopology();
// The first opening of the form wires it, and the listeners are kept.
page();
rc.fillCellForm("h1", "gpu0", [], "");
capturing = false;
if (!LISTENERS.length) throw new Error("opening the form put no change listener on the model field");
if (!FORM.input.length || !FORM.change.length) throw new Error("opening the form put no input or change listener on the form");

// The operator types into a field (the input event bubbles to the form), or sets a select (the change event does).
const typeInto = (id, value) => { F()["tr-" + id].value = value; FORM.input.forEach((fn) => fn({ target: { id: "tr-" + id } })); };
const chooseIn = (id, value) => { F()["tr-" + id].value = value; FORM.change.forEach((fn) => fn({ target: { id: "tr-" + id } })); };

// The click on a picker row, and the reading of the form after it.
const pickModel = (value) => fm.mcSelectItem(F()["tr-MODEL_FILE"], value);
const shown = () => F()["tr-cmdPreview"].textContent;
const flagIn = (flag) => (new RegExp(flag + " (\\S+)").exec(shown()) || [])[1] ?? null;
// A form of that runner, holding that model, as it stands when the operator has not touched it since.
const form = (runner, model, alias, extra = {}) => {
  page({ runner, model, alias: aliasField(alias), ...extra });
  le.renderCommandCellPreview("tr-");
};
// A saved cell on port __PORT__, opened as the board opens it. Opening a saved cell asks the controller for its
// command (setEditCurrentCommand), writes the answer into "Current command" and draws once more: wait for that here,
// in this pin. A late draw would land in whichever pin runs next, and could answer a question that pin never put.
const openSaved = async (config) => {
  freshTopology([{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c__PORT__", port: null, slotConfig: config }] }]);
  page({ alias: aliasField("") });
  globalThis.__fetchReply["/api/llama-command-preview"] = { tokens: ["bash", "run.sh"] };
  rc.fillCellForm("h1", "gpu0", [], "c__PORT__");
  for (let i = 0; i < 100 && !F()["tr-currentCmdline"].textContent; i++) await delay(10);
};
// The machine's list of saved configs holds one backup; the returned function loads it as a click on its row does.
const backup = (config) => {
  let click = null;
  const row = { dataset: { remoteBackup: "b1.json" }, addEventListener(ev, fn) { if (ev === "click") click = fn; } };
  F()["tr-backupInfo"] = el();
  F()["tr-backups"] = el({ querySelectorAll: (sel) => (sel === "[data-remote-backup]" ? [row] : []) });
  globalThis.__fetchReply["/api/topology/client-llama/configs?hostId=h1"] = { configs: [{ filename: "b1.json", savedAt: "2026-10-13", config }] };
  return async () => { await rc.fetchAndRenderRemoteBackups("h1"); click(); };
};
// The controller's line for a Strata cell of a Qwen4 build, as it answers the request it is asked (StrataRunner, #546, #530): the build's
// family, and Loop where the request's config says it. The program's own words are pinned by the program's tests (strata.rs,
// param_dictionary_tests.rs); this reply follows the request, so a line that says Loop says the form asked for it.
const STRATA_LINE = ({ body }) => {
  const config = JSON.parse(body).config || {};
  const tokens = ["bash", "$HOME/run_strata.sh", "$PORT", config.MODEL_FILE, "--family", "qwen4", "--context", "131072", "--kv", "int8",
                  ...(config.STRATA_LOOP === "1" ? ["--loop", "on"] : [])];
  return { ok: true, tokens, command: tokens.join(" ") };
};
const tick = (id) => { F()["tr-" + id].checked = true; FORM.change.forEach((fn) => fn({ target: { id: "tr-" + id } })); };
const requests = () => globalThis.__fetchCalls.filter((c) => c.path === "/api/llama-command-preview")
  .map((c) => JSON.parse(c.body)).filter((req) => req.hostId);
const asked = () => requests().map((req) => req.config);
const lastConfig = () => asked().at(-1) || {};
const fromRequest = (fields) => Object.fromEntries(fields.map((field) => [field, lastConfig()[field]]));
const untilAsked = async () => { for (let i = 0; i < 100 && !asked().length; i++) await delay(10); };
"""


def _requested(runner, fields):
    return {"RUNNER": runner, **fields}


def _pin(pid, setup, expr, expected, msg):
    return (pid, setup, expr, json.dumps(expected, ensure_ascii=False), msg)


def _request_pin(pid, setup, expr, expected, msg):
    # Project only the fields the case edits or depends on. The request also carries the rest of the form.
    fields = json.dumps(list(expected.get("request", expected)))
    return _pin(pid, f"const fields = {fields}; {setup}", expr, expected, msg)


GR00T_FORM = f'form("gr00t", "{GR00T_1}", "gr00t-n1.7-3b");'
CELL = '({ runner: F()["tr-RUNNER"].value, alias: F()["tr-ALIAS"].value, request: fromRequest(fields) })'

PINS = [
    _pin("linked_package_uses_controller_line",
         'form("sierra-serve", "m/q.gguf", "sierra");',
         'await (async () => { globalThis.__fetchReply["/api/llama-command-preview"] = '
         '{ ok: true, tokens: ["CUDA_DEVICE_ORDER=PCI_BUS_ID", "SERVE_LIB=/engine/lib", "serve", "m/q.gguf"], '
         'command: "CUDA_DEVICE_ORDER=PCI_BUS_ID SERVE_LIB=/engine/lib serve m/q.gguf" }; '
         'le.renderCellPreviews("tr-"); await untilAsked(); return shown(); })()',
         "CUDA_DEVICE_ORDER=PCI_BUS_ID SERVE_LIB=/engine/lib serve m/q.gguf",
         "#405: a linked package shows the controller's environment and command in order"),
    _pin("vllm_shows_the_start_address",
         'form("vllm", "Qwen/author/NVFP4", "nvfp4");',
         'await (async () => { globalThis.__fetchReply["/api/llama-command-preview"] = VLLM_REPLY; '
         'le.renderCellPreviews("tr-"); await untilAsked(); return flagIn("--host"); })()',
         "127.0.0.1", "#394: the vLLM preview shows the start's loopback address"),
    _pin("no_machine_clears_the_previous_command",
         'form("custom", "", ""); rc.CELL_FORM.held.hostId = ""; F()["tr-cmdPreview"].textContent = "old command";',
         '(() => { le.renderCellPreviews("tr-"); return [shown(), requests().length]; })()',
         ["Select a machine.", 0], "#405: a form with no machine shows one line and asks for no command"),
    _pin("missing_reply_clears_the_previous_command",
         'form("custom", "", ""); F()["tr-cmdPreview"].textContent = "old command"; '
         'globalThis.__fetchReply["/api/llama-command-preview"] = { __status: 503 };',
         'await (async () => { await untilAsked(); return shown(); })()',
         "The controller did not return a command.", "#405: a missing reply leaves only the reason"),
    _pin("empty_reply_names_the_missing_model",
         'form("vllm", "", ""); globalThis.__fetchReply["/api/llama-command-preview"] = { ok: true, tokens: [] };',
         'await (async () => { await untilAsked(); return shown(); })()',
         "Select a model.", "#405: no model and no tokens leaves only the reason"),
    _pin("refused_reply_reads_the_controller_error",
         'form("custom", "", ""); globalThis.__fetchReply["/api/llama-command-preview"] = '
         '{ ok: false, error: "The controller refused this line.", tokens: [] };',
         'await (async () => { await untilAsked(); return shown(); })()',
         "The controller refused this line.", "#405: a refusal displays the controller's error"),
    _pin("script_uses_a_whole_token_and_stays_hidden_for_vllm",
         'form("custom", "", ""); const script = F()["tr-scriptPreview"]; const panel = script.closest(); '
         'const reply = { ok: true, tokens: [\'LABEL=skip.py\', "bash", "$HOME/run one.sh"], command: "controller display text" };',
         '(() => { const target = F()["tr-cmdPreview"]; cp.drawCommandReply("tr-", target, false, reply); '
         'const custom = [shown(), F()["tr-scriptMeta"].textContent, panel.style.display]; '
         'F()["tr-RUNNER"].value = "vllm"; le.renderCellPreviews("tr-"); '
         'cp.drawCommandReply("tr-", target, false, reply); return [...custom, panel.style.display]; })()',
         ["controller display text", "~/run one.sh", "", "none"],
         "#405: the script path comes from the whole controller token; vLLM has no script panel"),
    # ── the live defect: a pick that switches the runner ──
    _request_pin("gr00t_pick_from_llama_names_the_new_alias",
         "",
         f'await (async () => {{ pickModel("{GR00T_1}"); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b"})},
         "defect-history: picking the GR00T folder over the first model of the list — the form switches to GR00T and "
         "ALIAS follows the folder; the preview request carries the new model and alias (it kept the first "
         "model's alias until another field was edited, v1.3.515)"),
    _request_pin("strata_pick_from_transcribe_names_the_new_alias_and_the_draft",
         f'form("transcribe", "{ASR_1}", "gigaam-v2");',
         f'await (async () => {{ pickModel("{STRATA_1}"); await untilAsked(); return {{ ...{CELL}, draft: F()["tr-SPEC_DRAFT_MODEL_FILE"].value }}; }})()',
         {"runner": "strata", "alias": "qwen3.8-flash-next-gsq-rco-iq2_xs", "draft": STRATA_1_MTP,
          "request": _requested("strata", {"MODEL_FILE": STRATA_1, "SPEC_DRAFT_MODEL_FILE": STRATA_1_MTP,
                                   "ALIAS": "qwen3.8-flash-next-gsq-rco-iq2_xs"})},
         "positive: picking the Strata model — its preview request carries the new alias and the draft layer the pick filled "
         "in (--mtp), both written after the first draw"),
    _pin("strata_pick_with_only_an_unsloth_llama_draft_warns_before_start",
         f'form("strata", "{STRATA_1}", "", {{ draft: "{UNSLOTH_MTP}" }});',
         f'await (async () => {{ pickModel("{UNSLOTH}"); const n = F()["tr-strataDraft"]; '
         'await untilAsked(); return [F()["tr-SPEC_DRAFT_MODEL_FILE"].value, n.dataset.state, (lastConfig().SPEC_DRAFT_MODEL_FILE || null)]; })()',
         ["", "off", None],
         "defect-history #253: Strata cannot use the llama.cpp MTP sidecar in Unsloth's default folder"),
    _pin("strata_pick_from_transcribe_redraws_the_draft_note",
         f'form("transcribe", "{ASR_1}", "gigaam-v2");',
         f'(() => {{ pickModel("{STRATA_1}"); const n = F()["tr-strataDraft"]; '
         f'return [n.dataset.state, n.textContent.includes("{STRATA_1_MTP.split("/")[-1]}")]; }})()',
         ["on", True],
         "positive: the Strata panel's draft line names the draft the pick filled in (it said none was found: it was "
         "drawn before the draft was written)"),
    _pin("vllm_pick_from_llama_names_the_new_alias",
         "",
         f'await (async () => {{ pickModel("{QWEN}"); await untilAsked(); return [F()["tr-RUNNER"].value, F()["tr-ALIAS"].value, lastConfig().ALIAS]; }})()',
         ["vllm", "qwen3-8b", "qwen3-8b"],
         "positive: a checkpoint folder over a llama.cpp model — the form switches to vLLM, whose --served-model-name "
         "is the alias the pick wrote"),
    # ── a pick that keeps the runner: it used to draw nothing (GR00T, seamless) or draw before the alias ──
    _request_pin("gr00t_pick_within_gr00t_names_the_new_folder",
         GR00T_FORM,
         f'await (async () => {{ pickModel("{GR00T_2}"); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.6-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_2, "ALIAS": "gr00t-n1.6-3b"})},
         "positive: another GR00T folder while the GR00T runner stays — the preview names the new folder and its alias "
         "(it was not drawn at all)"),
    _request_pin("seamless_pick_within_seamless_names_the_new_folder",
         f'form("seamless", "{SEAMLESS_1}", "seamless-m4t-v2-large");',
         f'await (async () => {{ pickModel("{SEAMLESS_2}"); await untilAsked(); return {CELL}; }})()',
         {"runner": "seamless", "alias": "seamless-m4t-medium", "request": _requested("seamless", {"MODEL_FILE": SEAMLESS_2})},
         "positive: another SeamlessM4T folder while the Seamless runner stays — the preview names the new folder (it "
         "was not drawn at all)"),
    _request_pin("strata_pick_within_strata_names_the_new_alias_and_draft",
         f'form("strata", "{STRATA_1}", "qwen3.8-flash-next-gsq-rco-iq2_xs", {{ draft: "{STRATA_1_MTP}" }});',
         f'await (async () => {{ pickModel("{STRATA_2}"); await untilAsked(); return {{ ...{CELL}, draft: F()["tr-SPEC_DRAFT_MODEL_FILE"].value }}; }})()',
         {"runner": "strata", "alias": "qwen3.8-flash-next-q4_0", "draft": STRATA_2_MTP,
          "request": _requested("strata", {"MODEL_FILE": STRATA_2, "SPEC_DRAFT_MODEL_FILE": STRATA_2_MTP,
                                   "ALIAS": "qwen3.8-flash-next-q4_0"})},
         "positive: another Strata model while the Strata runner stays — new model, alias and draft in the preview"),
    _pin("vllm_pick_within_vllm_names_the_new_alias",
         f'form("vllm", "{QWEN}", "qwen3-8b");',
         f'await (async () => {{ pickModel("{MISTRAL}"); await untilAsked(); return [F()["tr-RUNNER"].value, F()["tr-ALIAS"].value, lastConfig().ALIAS]; }})()',
         ["vllm", "mistral-7b", "mistral-7b"],
         "positive: another checkpoint folder while the vLLM runner stays — --served-model-name is the new alias"),
    _request_pin("transcribe_pick_within_transcribe_names_the_new_file",
         f'form("transcribe", "{ASR_1}", "gigaam-v2");',
         f'await (async () => {{ pickModel("{ASR_2}"); await untilAsked(); return {CELL}; }})()',
         {"runner": "transcribe", "alias": "gigaam-v3", "request": _requested("transcribe", {"MODEL_FILE": ASR_2})},
         "positive: the runner that was drawn after a pick before — it still is"),
    _pin("claimed_gguf_keeps_llama_selected",
         "",
         f'await (async () => {{ pickModel("{STRATA_1}"); await untilAsked(); return [F()["tr-RUNNER"].value, lastConfig().MODEL_FILE]; }})()',
         ["llama-server", STRATA_1],
         "#484: выбор qwen4exp сохраняет активный llama.cpp и передаёт файл в предпросмотр"),
    # ── llama.cpp: the controller draws its line; the request must carry the pick's fields ──
    _pin("llama_pick_asks_the_controller_with_the_new_alias",
         "",
         f'await (async () => {{ pickModel("{GEMMA}"); await untilAsked(); '
         'const last = asked().at(-1) || {}; return [asked().length > 0, last.MODEL_FILE, last.ALIAS]; })()',
         [True, GEMMA, "gemma-3-27b-it-q4_k_m"],
         "positive: a llama.cpp pick — the line the controller is asked for carries the new model and its alias"),
    # ── the operator's MODEL_NAME is not the pick's to touch ──
    _request_pin("gr00t_pick_keeps_the_typed_model_name",
         'page({ modelName: "my-robot" });',
         f'await (async () => {{ pickModel("{GR00T_1}"); await untilAsked(); return {{ ...{CELL}, name: F()["tr-MODEL_NAME"].value }}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b", "name": "my-robot",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b", "MODEL_NAME": "my-robot"})},
         "negative: a name the operator typed (MODEL_NAME) is not overwritten by the alias the pick writes, and the "
         "preview names the cell by it, not by the alias"),
    _request_pin("strata_pick_keeps_the_typed_model_name",
         'page({ runner: "transcribe", modelName: "my-strata" });',
         f'await (async () => {{ pickModel("{STRATA_1}"); await untilAsked(); return {{ ...{CELL}, name: F()["tr-MODEL_NAME"].value }}; }})()',
         {"runner": "strata", "alias": "qwen3.8-flash-next-gsq-rco-iq2_xs", "name": "my-strata",
          "request": _requested("strata", {"MODEL_FILE": STRATA_1, "SPEC_DRAFT_MODEL_FILE": STRATA_1_MTP,
                                   "ALIAS": "qwen3.8-flash-next-gsq-rco-iq2_xs", "MODEL_NAME": "my-strata"})},
         "negative: the same for Strata"),
    # ── ALIAS follows an explicit pick even over a value the operator typed ──
    _request_pin("pick_over_a_typed_alias_follows_the_model",
         'page({ alias: aliasField("my-own-alias", false) });',
         f'await (async () => {{ pickModel("{GR00T_1}"); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b"})},
         "positive: an alias typed by hand is replaced on an explicit pick (aliasFollow), and the preview shows the "
         "replacement"),
    # The request follows the last write of ALIAS.
    _pin("preview_is_drawn_after_the_alias_is_written",
         "",
         f'await (async () => {{ pickModel("{GR00T_1}"); await untilAsked(); return lastConfig().ALIAS; }})()',
         "gr00t-n1.7-3b",
         "order: the preview asks after the form writes ALIAS"),
    # ── opening the form: the autofill rules of the open, and the preview after them ──
    _pin("strata_open_keeps_the_chosen_packed_alternative",
         "",
         f'await (async () => {{ await openSaved({{ RUNNER: "strata", MODEL_FILE: "{STRATA_1}", '
         f'SPEC_DRAFT_MODEL_FILE: "{STRATA_2_MTP}" }}); '
         'return [F()["tr-MODEL_FILE"].value, F()["tr-SPEC_DRAFT_MODEL_FILE"].value]; })()',
         [STRATA_1, STRATA_2_MTP],
         "a saved compatible Strata alternative stays with the configured model"),
    _request_pin("open_keeps_a_saved_alias",
         "",
         f'await (async () => {{ await openSaved({{ RUNNER: "gr00t", MODEL_FILE: "{GR00T_1}", ALIAS: "robot-saved" }}); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "robot-saved",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "robot-saved"})},
         "negative: a cell saved with its own alias opens with it — the open does not derive one from the model; "
         "the preview names it"),
    _request_pin("open_keeps_a_saved_model_name",
         "",
         f'await (async () => {{ await openSaved({{ RUNNER: "gr00t", MODEL_FILE: "{GR00T_1}", MODEL_NAME: "gr00t-n1.7-droid" }}); '
         f'await untilAsked(); return {{ ...{CELL}, name: F()["tr-MODEL_NAME"].value }}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b", "name": "gr00t-n1.7-droid",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b", "MODEL_NAME": "gr00t-n1.7-droid"})},
         "negative: a cell saved with a model name opens with it; the empty ALIAS is filled in, and the preview "
         "still names the cell by its MODEL_NAME"),
    # ── loading a backup: the same two calls as an opening ──
    _request_pin("backup_without_names_fills_the_alias_and_shows_it",
         "",
         f'await (async () => {{ await backup({{ RUNNER: "gr00t", MODEL_FILE: "{GR00T_1}" }})(); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b"})},
         "positive: a backup saved with neither name, loaded over a llama.cpp form — the alias is derived from its "
         "model and the preview carries it"),
    _request_pin("backup_keeps_a_saved_alias",
         "",
         f'await (async () => {{ await backup({{ RUNNER: "gr00t", MODEL_FILE: "{GR00T_1}", ALIAS: "robot-saved" }})(); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "robot-saved",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "robot-saved"})},
         "negative: a backup saved with its own alias keeps it, over the alias of the model the form held"),
    _request_pin("open_without_names_fills_the_alias_and_shows_it",
         "",
         f'await (async () => {{ await openSaved({{ RUNNER: "gr00t", MODEL_FILE: "{GR00T_1}" }}); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b"})},
         "positive: a cell saved with neither name opens with the alias derived from its model, and the preview "
         "carries it (the open drew the preview first and wrote the alias after)"),

    # ── a typed edit: the form's own listeners draw every preview ──
    _request_pin("typed_alias_in_gr00t_names_the_typed_alias",
         GR00T_FORM,
         f'await (async () => {{ typeInto("ALIAS", "my-robot"); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "my-robot",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "my-robot"})},
         "defect-history: an alias typed into a GR00T form — «New command» names it (the fixed list of fields that drew "
         "after an edit had no ALIAS, so the line kept the alias of the pick)"),
    _pin("typed_alias_in_vllm_names_the_served_model",
         f'form("vllm", "{QWEN}", "qwen3-8b");',
         'await (async () => { typeInto("ALIAS", "my-qwen"); await untilAsked(); return [F()["tr-RUNNER"].value, lastConfig().ALIAS]; })()',
         ["vllm", "my-qwen"],
         "positive: an alias typed into a vLLM form — --served-model-name follows it"),
    _request_pin("typed_alias_in_strata_names_the_cell",
         f'form("strata", "{STRATA_1}", "qwen3.8-flash-next-gsq-rco-iq2_xs", {{ draft: "{STRATA_1_MTP}" }});',
         f'await (async () => {{ typeInto("ALIAS", "my-strata"); await untilAsked(); return {CELL}; }})()',
         {"runner": "strata", "alias": "my-strata",
          "request": _requested("strata", {"MODEL_FILE": STRATA_1, "SPEC_DRAFT_MODEL_FILE": STRATA_1_MTP, "ALIAS": "my-strata"})},
         "positive: an alias typed into a Strata form — --name follows it, the draft layer stays"),
    _request_pin("typed_draft_in_strata_redraws_mtp_and_its_note",
         f'form("strata", "{STRATA_1}", "qwen3.8-flash-next-gsq-rco-iq2_xs", {{ draft: "{STRATA_1_MTP}" }});',
         f'await (async () => {{ typeInto("SPEC_DRAFT_MODEL_FILE", "{STRATA_2_MTP}"); const n = F()["tr-strataDraft"]; '
         f'await untilAsked(); return {{ ...{CELL}, state: n.dataset.state, names: n.textContent.includes("{STRATA_2_MTP.split("/")[-1]}") }}; }})()',
         {"runner": "strata", "alias": "qwen3.8-flash-next-gsq-rco-iq2_xs", "state": "on", "names": True,
          "request": _requested("strata", {"MODEL_FILE": STRATA_1, "SPEC_DRAFT_MODEL_FILE": STRATA_2_MTP,
                                   "ALIAS": "qwen3.8-flash-next-gsq-rco-iq2_xs"})},
         "positive: a draft file typed into a Strata form — --mtp names it, and so does the panel's draft line"),
    _request_pin("typed_model_name_beats_the_alias",
         GR00T_FORM,
         f'await (async () => {{ typeInto("MODEL_NAME", "my-named"); await untilAsked(); return {CELL}; }})()',
         {"runner": "gr00t", "alias": "gr00t-n1.7-3b",
          "request": _requested("gr00t", {"MODEL_FILE": GR00T_1, "ALIAS": "gr00t-n1.7-3b", "MODEL_NAME": "my-named"})},
         "positive: a model name typed into a GR00T form — the line names the cell by it, not by the alias (a field the old list "
         "had: the form-wide listener keeps what the list did)"),
    _pin("typed_alias_twice_draws_the_last_value",
         GR00T_FORM,
         'await (async () => { typeInto("ALIAS", "a"); typeInto("ALIAS", "ab"); await untilAsked(); return lastConfig().ALIAS; })()',
         "ab",
         "boundary: two edits in a row — the preview is the last one's, nothing of the first is left"),
    _request_pin("chosen_seamless_language_redraws_the_command",
         f'form("seamless", "{SEAMLESS_1}", "seamless-m4t-v2-large");',
         'await (async () => { chooseIn("SEAMLESS_TGT_LANG", "eng"); await untilAsked(); return fromRequest(fields); })()',
         _requested("seamless", {"MODEL_FILE": SEAMLESS_1, "SEAMLESS_TGT_LANG": "eng"}),
         "positive: a target language set on the Seamless select (a change event) — the command ends with it"),
    _request_pin("typed_nllb_fields_redraw_the_command",
         'form("translate", "", "");',
         'await (async () => { typeInto("TRANSLATE_MODEL", "facebook/nllb-200-distilled-1.3B"); typeInto("TRANSLATE_SRC_LANG", "fra_Latn"); '
         'typeInto("TRANSLATE_TGT_LANG", "deu_Latn"); await untilAsked(); return fromRequest(fields); })()',
         _requested("translate", {"TRANSLATE_MODEL": "facebook/nllb-200-distilled-1.3B", "TRANSLATE_SRC_LANG": "fra_Latn",
                             "TRANSLATE_TGT_LANG": "deu_Latn"}),
         "positive: the NLLB model and both languages typed — the command carries all three, in the server's order"),
    _request_pin("typed_moonshine_language_redraws_the_command",
         'form("moonshine", "", "");',
         'await (async () => { typeInto("MOONSHINE_MODEL", "es"); await untilAsked(); return fromRequest(fields); })()',
         _requested("moonshine", {"MOONSHINE_MODEL": "es"}),
         "positive: a language typed into a Moonshine form — the command names it"),
    _pin("the_exported_port_is_the_one_the_scout_leases",
         GR00T_FORM,
         'await (async () => { typeInto("PORT", "22044"); await untilAsked(); return Boolean(lastConfig().PORT); })()',
         False,
         "negative: the form leaves the port to the scout"),
    _pin("typed_custom_command_and_env_redraw",
         'form("custom", "", "");',
         'await (async () => { typeInto("COMMAND", "python serve.py --x"); typeInto("ENV", "A=1"); '
         'await untilAsked(); return [lastConfig().COMMAND, lastConfig().ENV]; })()',
         ["python serve.py --x", "A=1"],
         "positive: the custom runner asks for both the edited command and environment"),
    _pin("chosen_vllm_quantization_redraws_the_command",
         f'form("vllm", "{QWEN}", "qwen3-8b");',
         'await (async () => { chooseIn("QUANTIZATION", "awq"); await untilAsked(); return lastConfig().QUANTIZATION; })()',
         "awq",
         "positive: a vLLM select set (a change event) — its flag is in the command (a field the old list had)"),
    # ── #547: the Loop switch of a Qwen4-35B-A3B build ──
    _pin("loop_switch_on_shows_loop_in_the_line",
         f'form("strata", "{QWEN4}", "qwen4-35b-a3b-compact", {{ loop: true }}); '
         'globalThis.__fetchReply["/api/llama-command-preview"] = STRATA_LINE;',
         'await (async () => { le.renderCellPreviews("tr-"); await untilAsked(); '
         'return [F()["tr-strataLoop"].style.display, lastConfig().STRATA_LOOP ?? null, flagIn("--loop")]; })()',
         ["", "1", "on"],
         "#547: у сборки Qwen4 переключатель Loop виден; включён — запрос строки несёт STRATA_LOOP «1», и превью команды "
         "показывает --loop on из ответа контроллера"),
    _pin("loop_switch_ticked_redraws_the_line",
         f'form("strata", "{QWEN4}", "qwen4-35b-a3b-compact"); '
         'globalThis.__fetchReply["/api/llama-command-preview"] = STRATA_LINE;',
         'await (async () => { await untilAsked(); const before = [lastConfig().STRATA_LOOP ?? null, flagIn("--loop")]; '
         'globalThis.__fetchCalls.length = 0; tick("STRATA_LOOP"); await untilAsked(); '
         'return [...before, lastConfig().STRATA_LOOP ?? null, flagIn("--loop")]; })()',
         [None, None, "1", "on"],
         "#547: оператор отмечает переключатель — форма тут же просит строку заново (слушатель change формы), и превью показывает "
         "--loop on; negative: до отметки в запросе Loop нет, и строка его не говорит"),
    _pin("loop_box_under_a_pack_asks_no_loop",
         f'form("strata", "{STRATA_1}", "qwen3.8-flash-next-gsq-rco-iq2_xs", {{ draft: "{STRATA_1_MTP}", loop: true }}); '
         'globalThis.__fetchReply["/api/llama-command-preview"] = STRATA_LINE;',
         'await (async () => { le.renderCellPreviews("tr-"); await untilAsked(); '
         'return [F()["tr-strataLoop"].style.display, "STRATA_LOOP" in lastConfig(), flagIn("--loop")]; })()',
         ["none", False, None],
         "#547, negative: у пакета Flash-Next переключателя нет, и отметка, оставленная под ним, в запрос не идёт — контроллер "
         "отказал бы пакету словами о поле, которого оператор не видит (#530)"),
    _pin("loop_switch_opens_ticked_on_a_saved_build",
         "",
         f'await (async () => {{ await openSaved({{ RUNNER: "strata", MODEL_FILE: "{QWEN4}", STRATA_LOOP: "1" }}); '
         'globalThis.__fetchReply["/api/llama-command-preview"] = STRATA_LINE; globalThis.__fetchCalls.length = 0; '
         'le.renderCellPreviews("tr-"); await untilAsked(); return [F()["tr-strataLoop"].style.display, F()["tr-STRATA_LOOP"].checked, '
         'lastConfig().STRATA_LOOP ?? null, flagIn("--loop")]; })()',
         ["", True, "1", "on"],
         "#547: сохранённая сборка с Loop открывается с видимым и отмеченным переключателем, и превью говорит --loop on — так "
         "живой замер включает Loop в форме уже созданной сборки"),
    _pin("typed_alias_in_llama_form_asks_the_controller_not_the_page",
         f'form("llama-server", "{LLAMA}", "llama-3.3-70b-instruct-q4_k_m");',
         'await (async () => { typeInto("ALIAS", "my-llama"); await untilAsked(); '
         'return [requests().at(-1).runnerCommand, asked().at(-1).ALIAS]; })()',
         [True, "my-llama"],
         "positive: llama.cpp asks for the full controller preview with the edited alias"),
]

if __name__ == "__main__":
    vllm_reply = next(row["said"]["json"] for row in map(json.loads, (ROOT / "tests/frozen/admin.jsonl").read_text().splitlines())
                      if row["key"] == "launch-settings-next · POST /api/llama-command-preview #2")
    pre = (PREAMBLE.replace("__REG__", json.dumps(Contract.table("controller")["runners"]))
           .replace("__MODELS__", json.dumps(MODELS)).replace("__ARTIFACTS__", json.dumps(ARTIFACTS))
           .replace("__VLLM_REPLY__", json.dumps(vllm_reply))
           .replace("__LLAMA__", LLAMA).replace("__PORT__", PORT))
    sys.exit(run("js cell-previews", ".probe_js_cell_previews.tmp.mjs", pre, PINS,
                 stubs="topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
                       "system-panels,onboarding,topology-dnd,canvas,usage-stats,dialog-llamas,models-page,system-page,"
                       "onboarding-tours"))
