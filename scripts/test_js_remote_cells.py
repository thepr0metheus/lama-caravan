#!/usr/bin/env python3
"""Snapshot of static/js/remote-cells.js — the actions behind client cells' buttons.

What's pinned for an action: WHAT goes out on the wire (calls(): path,
method, body), WHAT the operator sees (toastText()), and WHAT stays in state
(the sets _stoppingCells/_pendingCellActions/_deletingSlots/_reservingCells/
_newReservedCells). A history of fixes: instant busy and
pending state (2026-07-02), a "starting" card shown before the real one appears.
Since 2026-11-08 a cell is known by its id alone (cellId): it holds a port only
while it runs, the one its scout leased — no body, key, question or title here
names a port, and the port picker, swap, exclusions and scan are gone.

fetch is a recorder (_js_globals.mjs): calls land in __fetchCalls, the reply
comes from __fetchReply[path] or defaults to {ok:true}; __status makes api()
throw. appConfirm's confirmation is a stub with a set answer (__stubReturns).
A toast is an element from the __fields dict, and its textContent is exactly
the text the operator sees. Time is frozen.

Run: python3 scripts/test_js_remote_cells.py
"""

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _counted_words import CountedWords  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

def _table(code):
    """Every one-string line of a language file (en.js, ru.js) — a pin quotes the page's own words, not a
    copy of them that can drift. A key written in quotes (`"aliasRoles.context.name"`) is read too."""
    import re
    out = {}
    for key, raw in re.findall(r'^  "?([\w.-]+)"?: (".*"),$', (ROOT / f"static/js/i18n/{code}.js").read_text(encoding="utf-8"), re.M):
        try:
            out[key] = json.loads(raw)
        except ValueError:
            continue
    return out


EN = _table("en")
RU = _table("ru")


def en(key, **kw):
    return CountedWords.written(EN[key], **kw)


def ru(key, **kw):
    """The same words in Russian: an English literal left in the code says the English words there too."""
    return CountedWords.written(RU[key], "ru", **kw)


STUBS = ("topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
         "onboarding,topology-dnd,usage-stats,dialog-llamas,models-page,system-page,onboarding-tours")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {}, runners: [], artifacts: [], models: [], paths: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [] });
// vLLM's registry row as the program says it (contract/controller.json): the shared picker aims at its model field (`sharedPicker`
// "aim", `modelField`), a word of its package — the page reads that, not the id (#363).
globalThis.__vllmRow = JSON.parse((await import("node:fs")).readFileSync(process.env.JS_ROOT + "/../../contract/controller.json", "utf8"))
  .runners.find((row) => row.id === "vllm");
const withVllm = () => st.setState({ ...st.state, runners: [globalThis.__vllmRow] });
globalThis.__withVllm = withVllm;
// llama.cpp's row as the program says it: the Apply's check of the KV cache reads the build by role, by the fields this row names (#650).
globalThis.__llamaRow = JSON.parse((await import("node:fs")).readFileSync(process.env.JS_ROOT + "/../../contract/controller.json", "utf8"))
  .runners.find((row) => row.id === "llama-server");
globalThis.__withLlama = () => st.setState({ ...st.state, runners: [globalThis.__llamaRow] });
Date.now = () => 1_700_000_100_000;
globalThis.__stubReturns = { "dialogs.appConfirm": async () => true, "dialogs.appConfirmTyped": async () => true };
const le = await import(pathToFileURL(process.env.JS_ROOT + "/llama-edit.js").href);
const rc = await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href);
// The page's one reader of the aliases (#651 step 5): the form reads the role words of the values it holds through it.
const bv = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
const cst = await import(pathToFileURL(process.env.JS_ROOT + "/constants.js").href);
// What was saved over which process (#652): the page's memory, which each reading of the board keeps up with. Two pins share no process.
const { SettingsRun } = await import(pathToFileURL(process.env.JS_ROOT + "/settings-run.js").href);
const { SavedRun } = await import(pathToFileURL(process.env.JS_ROOT + "/saved-run.js").href);
const ui = st.ui;
const norm = (s) => String(s).replace(/\s+/g, " ").trim();
const toastEl = () => ({ textContent: "", classList: { add() {}, remove() {} } });
// The editor is one node hosts take turns holding (#196): the fakes can hold it too, and giving it away takes it
// out of the first holder's hands — a host the editor left stays empty, which is itself a thing a pin checks.
const movable = (el) => {
  if (el && typeof el === "object" && !el.appendChild) {
    el.appendChild = (n) => {
      const was = n.parentElement;
      if (was && Array.isArray(was.children)) {
        const at = was.children.indexOf(n);
        if (at >= 0) was.children.splice(at, 1);
      }
      n.parentElement = el;
      (el.children || (el.children = [])).push(n);
      return n;
    };
  }
  return el;
};
const F = (fields) => { globalThis.__fields = { toast: toastEl(), ...fields }; for (const v of Object.values(globalThis.__fields)) movable(v); };
const reset = () => { SettingsRun.kept.clear(); SavedRun.seen.clear(); st.setState({ config: {}, runners: [], artifacts: [], models: [], paths: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [] });
  F({}); globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; globalThis.__stubReturns = { "dialogs.appConfirm": async () => true, "dialogs.appConfirmTyped": async () => true };
  for (const c of [rc._stoppingHosts, rc._stoppingCells, rc._deletingSlots, rc._newReservedCells, rc._pendingCellActions, rc._reservingCells]) c.clear();
  // A stop asked holds the board's word until the topology says the cell let go (CellStopHold): between pins the topology never answers,
  // so a pin that stops a cell sees the word held, as a real stop does until its scout reports — unless the pin answers itself.
  Object.assign(rc.CELL_STOP_HOLD, { refresh: () => new Promise(() => {}), pause: async () => {}, now: () => Date.now() });
  // What a held stop's cell held (issue #124) is the hold's own; a stop left waiting by an earlier pin leaves nothing to the next one.
  rc.CELL_STOP_HOLD.stops.clear();
  // The cell form's hearers are the module's one form's: none between pins.
  // What the form HOLDS is cleared too — it is the form's own state now, and a pin that filled it for a machine of two cards
  // and 64 GB must not leave those figures to the next one, the way module state used to.
  rc.CELL_FORM.held = { cellId: "", hostId: "", gpuName: "", gpus: [], cpu: {}, startRefusal: null };
  // The one editor node and where it stands are the form's too: a pin that moved it somewhere leaves no ghost of it
  // to the next one, and no listener of "moved" outlives the pin that asked for it.
  rc.CELL_FORM.node = null; rc.CELL_FORM.host = ""; rc.CELL_FORM.listeners.moved = [];
  rc.CELL_FORM.openedOn = null; rc.CELL_FORM.cachedModels = new Set(); rc.CELL_FORM.purging = false;
  rc.CELL_FORM.host = "";
  for (const k of Object.keys(rc.CELL_FORM.listeners)) rc.CELL_FORM.listeners[k].length = 0;
  // The build the form holds — its engine ID and its values (#651 step 5) — and the aliases the page read are the pin's own too.
  rc.CELL_FORM.engine = { number: "", runner: "" }; rc.CELL_FORM.values = null; rc.CELL_FORM.advised = {};
  Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null });
  delete globalThis.MutationObserver; };
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body }));
const toastText = () => globalThis.__fields.toast.innerHTML || globalThis.__fields.toast.textContent;
/** A reading of the board came (the page's own is a stub that answers at once), and whoever waits for it has heard it. */
const boardRead = () => new Promise((go) => { setImmediate(go); });
const out = {};
"""

# (id, setup, expression, expected JSON string, message). Filled from the pin
# workflow; see the OOP-rewrite journal (private), phase 7, snapshot 6.
def rsc_add(body):
    return [{"path": "/api/topology/server-slot/add", "method": "POST", "body": json.dumps(body, separators=(",", ":"))}]


# The "+" on an engine model's line reserves with no dialog at all: every dialog
# records that it was asked, and the spinner is caught at its first render.
ERC_SETUP = (
    'globalThis.__snap = null; globalThis.__asked = [];'
    ' globalThis.__stubReturns["topology-render.renderTopology"] = () => { if (globalThis.__snap === null) globalThis.__snap = [...rc._reservingCells.entries()]; };'
    ' for (const d of ["appConfirm", "appConfirmChoice", "appPrompt"]) globalThis.__stubReturns["dialogs." + d] = async () => { globalThis.__asked.push(d); return null; };'
)
ERC_RESULT = ('{ calls: calls(), toast: toastText(), asked: globalThis.__asked, reserving: [...rc._reservingCells.entries()], '
              'fresh: [...rc._newReservedCells], snap: globalThis.__snap }')


# The model-cache panel of the cell form, as fake elements the page writes to, and the form opened over them.
OPEN_FORM = 'try { rc.fillCellForm("h1", "gpu0", [], ""); } catch (e) {}'
# Three kept cells of machine h1 on the board, by their ids: c22013 configured (a cell made before 2026-11-07 keeps its old
# port in its name only), c3f9a02b1 configured, c0a1b2c3d reserved. None runs, so none has a port. The form is filled for one by
# its id, and its machine is read from its row.
KEPT_CELLS = (
    'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }], nodes: [{ id: "h1", role: "host", servers: ['
    '{ isSlot: true, clientId: "h1", cellId: "c22013", port: null, phase: "stopped", model: "model", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/model.gguf", KV_OFFLOAD: "0" } },'
    ' { isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: null, phase: "stopped", model: "other", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/other.gguf" } },'
    ' { isSlot: true, clientId: "h1", cellId: "c0a1b2c3d", port: null, phase: "reserved", slotConfig: {} }] }] });'
    # The editor node as the form's first filling wires it (wireCellKindToggle): a dataset to mark, nothing to find in it.
    ' F({ cellEditor: { dataset: {}, querySelector: () => null } });')
CACHE_PANEL = (
    'const panel = { note: { textContent: "kept" }, status: { textContent: "" }, '
    'btn: { disabled: false, textContent: "Clear", classList: { add() {}, remove() {} } }, '
    'list: { innerHTML: "" } }; globalThis.__panel = panel; '
    'F({ llamaRemoteEditTitle: { textContent: "" }, "tr-purgeCache": panel.btn, '
    '"tr-purgeCacheNote": panel.note, "tr-purgeCacheStatus": panel.status, "tr-cacheList": panel.list }); ')
# The form's clearing of machine h1 over a scout that says what it says of the last copies (`rule`), and its answer; the confirm keeps what it was asked with.
def purge_pin(rule, result):
    return (CACHE_PANEL + 'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", modelCache: ' + json.dumps(rule) + ', servers: [] }] }); ' + OPEN_FORM
            + ' globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (words) => { globalThis.__asked.push(words); return true; };'
            ' globalThis.__fetchReply["/api/topology/client-llama/purge-cache"] = { ok: true, result: ' + json.dumps(result) + ' };')


STAYED = [{"name": "c-Q4", "sizeBytes": 4_000_000_000, "pair": "none"}, {"name": "d-Q4", "sizeBytes": 2_500_000_000, "pair": "unknown"}]
PURGED = "⟦done⟧ " + en("topologyPurgeCacheDone") + ": " + en("topologyPurgeCacheResult", n=3, gb="12.34")
PURGED_RU = "⟦done⟧ " + ru("topologyPurgeCacheDone") + ": " + ru("topologyPurgeCacheResult", n=3, gb="12.34")
REFUSED_RU = ru("modelFolderKeepsCopies", why=ru("modelCopiesNone", models="c-Q4"))
# A stop pressed over the board's own reports, one a step: [what the card uses, MiB, the cell's row, true for the same report read once more];
# the last one is said again by every later report. The first is what the board holds when the stop is pressed. The answer: at which reading the
# word "stopping" went, "held" while it is still there. The rows are the scout's: a process has a pid and the moment it began, a start that has
# no process yet only the moment it was asked, and `loading` with no pid is such a start (issue #652, cells/view.rs `status_of`).
STOP_OF = (
    'globalThis.__stopOf = async (first, ...rest) => { let seen = 100, n = 0, t = 0;'
    ' const put = ([used, row, again]) => { seen += again ? 0 : 5; st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", online: true, lastSeen: seen,'
    ' gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: used }], servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", ...row }] }] }); };'
    ' put(first); let last = first; Object.assign(rc.CELL_STOP_HOLD, { refresh: async () => { n += 1; last = rest.shift() || last.slice(0, 2); put(last); },'
    ' pause: async (ms) => { t += ms; }, now: () => t });'
    ' await rc.cellServiceAction("c22001", "stop");'
    ' for (let i = 0; i < 3000 && rc._stoppingCells.size; i++) await Promise.resolve();'
    ' return rc._stoppingCells.size || rc._pendingCellActions.size || rc.CELL_STOP_HOLD.stops.size ? "held" : n; };'
    ' globalThis.__run = (pid, startedAt, phase = "running") => ({ phase, pid, startedAt, gpuMem: pid ? { 0: 816 } : {} }); const STOPPED = { phase: "stopped", pid: null };'
)
# The page in Russian for the length of a pin, and English again after it, whatever the pin does.
IN_RUSSIAN = ('const i18n = await import(new URL("i18n.js", "file://" + process.env.JS_ROOT + "/").href); await i18n.setLang("ru"); '
              'try { return {BODY}; } finally { await i18n.setLang("en"); }')

PINS = [
    # ── remote_actions ──
    # ── moving scout clients under the board's ownership ──
    # ── a route's context window ──
    ('route_ctx_number',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => " 8192 ";',
     'await (async () => { await rc.editRouteContext("h","a","primary",0,false); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\",\\"contextLength\\":\\"8192\\"}"}], "toast": ""}',
     'positive: число уходит обрезанным, оба поля — одно состояние'),
    ('route_ctx_word_refused',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "AUTO";',
     'await (async () => { await rc.editRouteContext("h","a","primary",0,false); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [], "toast": "Enter a number of tokens, or nothing to clear"}',
     'defect-history: слово «auto» больше не режим — галка «модель, если больше» живёт отдельно; слово отклоняется как опечатка'),
    ('route_ctx_number_keeps_switch',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "8192";',
     'await (async () => { await rc.editRouteContext("h","a","primary",0,true); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\",\\"contextLength\\":\\"8192\\",\\"contextAuto\\":true}"}]',
     'positive: правка числа при включённой галке шлёт и галку — пропущенное поле сервер читает как «снять»'),
    ('route_ctx_clear_keeps_switch',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "";',
     'await (async () => { await rc.editRouteContext("h","a","primary",8192,true); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\",\\"contextAuto\\":true}"}]',
     'positive: снятие числа не снимает галку'),
    ('route_ctx_empty_clears',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "  ";',
     'await (async () => { await rc.editRouteContext("h","a","primary",8192,false); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\"}"}]',
     'positive: пусто — это ЯВНОЕ «снять», и на провод уходит именно снятие'),
    ('route_ctx_typo_refused',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "8k";',
     'await (async () => { await rc.editRouteContext("h","a","primary",8192,false); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [], "toast": "Enter a number of tokens, or nothing to clear"}',
     'defect-history: опечатка молча СНИМАЛА настройку и рапортовала успехом — теперь отказ, и ничего не уходит'),
    ('route_ctx_zero_refused',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "0";',
     'await (async () => { await rc.editRouteContext("h","a","primary",8192,false); return calls(); })()',
     '[]',
     'boundary: ноль — не окно в ноль токенов и не «снять»; просят сказать яснее'),
    ('route_ctx_cancelled',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => null;',
     'await (async () => { await rc.editRouteContext("h","a","primary",8192,false); return calls(); })()',
     '[]',
     'negative: отменённый диалог не шлёт ничего'),
    # ── the "model, if larger" checkbox ──
    ('route_ctx_prefer_on',
     '',
     'await (async () => { await rc.setRouteContextPrefer("h","a","primary","8192",true); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\",\\"contextLength\\":\\"8192\\",\\"contextAuto\\":true}"}]',
     'positive: включение галки везёт с собой число — на сервере оба поля одно состояние'),
    ('route_ctx_prefer_off_keeps_number',
     '',
     'await (async () => { await rc.setRouteContextPrefer("h","a","primary","8192",false); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"primary\\",\\"contextLength\\":\\"8192\\"}"}]',
     'positive: выключение галки оставляет число, а галку не шлёт вовсе — отсутствие и есть «выключено»'),
    ('route_ctx_prefer_without_number',
     '',
     'await (async () => { await rc.setRouteContextPrefer("h","a","fallback","",true); return calls(); })()',
     '[{"path": "/api/topology/agent-route/context", "method": "POST", "body": "{\\"hostId\\":\\"h\\",\\"agentId\\":\\"a\\",\\"role\\":\\"fallback\\",\\"contextAuto\\":true}"}]',
     'boundary: числа нет — уходит одна галка, без contextLength'),
    ('route_ctx_prefer_server_refuses',
     'globalThis.__fetchReply["/api/topology/agent-route/context"] = { __status: 500, error: "nope" };',
     'await (async () => { await rc.setRouteContextPrefer("h","a","primary","8192",true); return toastText(); })()',
     '"nope"',
     'negative: отказ сервера доходит до оператора тостом'),
    ('port_helpers_are_gone',
     '',
     '["openPortPicker", "usedTopologyPorts", "nextTopologyCellPort", "findSlotEntry", "openRemoteFormForHost", "_trCellPort", "_expandedCellCfgs"].filter((n) => n in rc)',
     '[]',
     'defect-guard: выбора порта, обмена портами, исключений и скана больше нет (их маршруты у контроллера — 404), нет и «следующего '
     'свободного порта»: порт ячейке даёт её скаут при старте; ячейку знают по id, а не по hostId:port'),
    ('checked_llama_goes',
     '',
     'rc.cellConfigChecked({ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf" })',
     '{"config": {"RUNNER": "llama-server", "MODEL_FILE": "m/a.gguf"}, "refused": ""}',
     'cellConfigChecked: модель llama.cpp с файлом — без отказа, конфиг как есть'),
    ('checked_llama_no_model',
     '',
     'rc.cellConfigChecked({ RUNNER: "llama-server" }).refused',
     json.dumps(en("selectModel"), ensure_ascii=False),
     'negative: cellConfigChecked: модели нет — «выберите модель»'),
    ('checked_command',
     '',
     '[rc.cellConfigChecked({ RUNNER: "custom" }).refused, rc.cellConfigChecked({ CELL_KIND: "command", COMMAND: "run.sh" }).refused]',
     json.dumps([en("enterCommand"), ""], ensure_ascii=False),
     'cellConfigChecked: команда без команды — отказ; negative: ячейка-команда с командой идёт'),
    ('checked_vllm_takes_the_picked_model',
     'globalThis.__withVllm(); globalThis.__vllmIn = { RUNNER: "vllm", VLLM_MODEL: "" };',
     '(() => { const got = rc.cellConfigChecked(globalThis.__vllmIn, " Org/Model "); return [got.config.VLLM_MODEL, got.refused, globalThis.__vllmIn.VLLM_MODEL]; })()',
     '["Org/Model", "", ""]',
     'cellConfigChecked: vLLM без своей модели берёт выбранную в списке; negative: пришедший конфиг не тронут'),
    ('checked_vllm_keeps_its_own',
     'globalThis.__withVllm();',
     '[rc.cellConfigChecked({ RUNNER: "vllm", VLLM_MODEL: "own" }, "picked").config.VLLM_MODEL, rc.cellConfigChecked({ RUNNER: "vllm" }, "").refused]',
     json.dumps(["own", en("selectModel")], ensure_ascii=False),
     'cellConfigChecked: своя модель vLLM остаётся своей; negative: ни своей, ни выбранной — «выберите модель»'),
    ('checked_kv_needs_flash',
     'globalThis.__withLlama();',
     '[rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "q8_0" }).refused, rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "1", CACHE_TYPE_V: "q8_0" }).refused]',
     json.dumps([en("kvCacheNeedsFlash", type="q8_0"), ""], ensure_ascii=False),
     'cellConfigChecked: сжатый кэш V без flash attention — отказ словами с типом; negative: с flash attention идёт'),
    ('checked_draft_kv_needs_flash',
     'globalThis.__withLlama();',
     '[rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }).refused, rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "1", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }).refused, rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_K: "q8_0", SPEC_DRAFT_CACHE_TYPE_V: "f16" }).refused]',
     json.dumps([en("kvDraftCacheNeedsFlash", type="q8_0"), "", ""], ensure_ascii=False),
     'issue #202: сжатый V-кэш черновика без flash attention — отказ словами черновика; negative: с flash attention идёт, и сжатый K черновика не требует flash attention'),
    ('checked_kv_reads_a_build_by_role',
     'globalThis.__withLlama();',
     '[rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", roleWords: { "flash-attention": "0", "kv-cache": "q8_0", "draft-kv-cache": null } }).refused,'
     ' rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", roleWords: { "flash-attention": "0", "draft-kv-cache": "q4_0" } }).refused,'
     ' rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf", roleWords: { "kv-cache": "q8_0" } }).refused]',
     json.dumps([en("kvCacheNeedsFlash", type="q8_0"), en("kvDraftCacheNeedsFlash", type="q4_0"), ""], ensure_ascii=False),
     '#650: сборка на значениях получает тот же отказ по ролям, кэш черновика — свои слова; negative: flash-внимание без алиаса не '
     'сказано — отказа нет, как у пустого поля'),
    ('board_cell_by_its_id',
     'st.topology.nodes = [{ id: "h1", servers: [{ cellId: "c22001", port: null, tag: "a" }] }, { id: "h2", servers: [{ cellId: "c3f9a02b1", port: 22007, tag: "b" }] }];',
     '[rc.boardCell("c22001")?.tag ?? null, rc.boardCell("c3f9a02b1")?.tag ?? null]',
     '["a", "b"]',
     'positive: boardCell — строка ячейки на доске по её id, на любой машине; порт прогона у строки (у работающей) роли не играет'),
    ('board_cell_not_by_a_port',
     'st.topology.nodes = [{ id: "h1", servers: [{ cellId: "c3f9a02b1", port: 22001 }, { port: 22002 }] }];',
     '[rc.boardCell("c22001"), rc.boardCell("22001"), rc.boardCell("22002"), rc.boardCell(""), rc.boardCell(null), rc.boardCell("nope")]',
     '[null, null, null, null, null, null]',
     'negative: ячейку не находят по порту её прогона — ни «c<порт>», ни голым номером; строка без cellId — ничья; пустой и неизвестный id — '
     'null, а не первая попавшаяся строка'),
    ('board_cell_without_nodes',
     'st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });',
     'rc.boardCell("c22001")',
     'null',
     'negative: в ответе нет nodes — null без броска'),
    ('form_cell_is_the_kept_cell_the_form_holds',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013");',
     '(() => { const a = rc.formCell("tr-")?.cellId ?? null; const b = rc.formCell("te-"); rc.CELL_FORM.fill(rc.CellForm.newKey("h1")); return [a, b, rc.formCell("tr-")]; })()',
     '["c22013", null, null]',
     'formCell: строка доски той сохранённой ячейки, которую держит форма tr-; negative: у другой формы её нет, у новой ячейки (ещё без id) — тоже'),
    ('form_cell_skips_a_row_the_board_keeps_no_record_of',
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: false, clientId: "h1", cellId: "c22013", port: 22013, phase: "running" }] }] }); try { rc.fillCellForm("h1", "gpu0", [], "c22013"); } catch (e) {}',
     'rc.formCell("tr-")',
     'null',
     'negative: ячейка, о которой контроллер не хранит записи (сирота, isSlot=false), — не сохранённая ячейка формы'),
    ('csa_stop_wire_and_state',
     '',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"stop\\"}"}], "toast": "", "pending": "stop", "stopping": ["c22001"]}',
     'defect-history: cellServiceAction (2026-07-02): stop — на провод {cellId, action}; после ответа pending="stop" и _stoppingCells держат id ячейки, пока топология не скажет «отпустила» (CellStopHold, issue #87); тоста нет'),
    ('csh_holds_until_the_topology_says_stopped',
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", phase: "running" }] }] });'
     ' globalThis.__seen = []; globalThis.__n = 0;'
     ' rc.CELL_STOP_HOLD.refresh = async () => { globalThis.__n += 1; globalThis.__seen.push([globalThis.__n, [...rc._stoppingCells], rc._pendingCellActions.get("c22001") ?? null]);'
     ' if (globalThis.__n === 3) st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", phase: "stopped" }] }] }); };',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); for (let i = 0; i < 50 && rc._stoppingCells.size; i++) await Promise.resolve();'
     ' return { seen: globalThis.__seen, stopping: [...rc._stoppingCells], pending: rc._pendingCellActions.get("c22001") ?? null }; })()',
     '{"seen": [[1, ["c22001"], "stop"], [2, ["c22001"], "stop"], [3, ["c22001"], "stop"]], "stopping": [], "pending": null}',
     'issue #87: стоп держит слово доски «останавливается», пока топология говорит «running» (три чтения подряд), и отпускает его, как только она сказала «stopped»; negative: не по таймеру — раньше через 1.2 с слово снималось, и тумблер прыгал обратно на ~7 с'),
    ('csh_spinner_only_in_a_card_button',
     'globalThis.__asked = []; const q = document.querySelector; globalThis.__restoreQ = () => { document.querySelector = q; };'
     ' document.querySelector = (sel) => { globalThis.__asked.push(sel); return null; };',
     'await (async () => { try { await rc.cellServiceAction("c22001", "stop"); await rc.cellServiceAction("c22002", "start"); return globalThis.__asked; } finally { globalThis.__restoreQ(); } })()',
     '[".node-action-btn[data-node-cell-stop][data-cell-id=\\"c22001\\"]", ".node-action-btn[data-node-cell-launch][data-cell-id=\\"c22002\\"]"]',
     'issue #87: мгновенный спиннер пишется только в кнопку действия карточки; negative: не в тумблер с теми же атрибутами — на странице машины первым находился тумблер питания, и спиннер стирал его рычаг до следующей отрисовки'),
    ('csh_gives_up_after_its_wait',
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", phase: "running" }] }] });'
     ' globalThis.__n = 0; globalThis.__t = 0; rc.CELL_STOP_HOLD.now = () => globalThis.__t;'
     ' rc.CELL_STOP_HOLD.refresh = async () => { globalThis.__n += 1; }; rc.CELL_STOP_HOLD.pause = async (ms) => { globalThis.__t += ms; };',
     'await (async () => { const said = await rc.CELL_STOP_HOLD.until("c22001"); return { said, reads: globalThis.__n, waited: globalThis.__t, held: [...rc.CELL_STOP_HOLD.stops.keys()] }; })()',
     '{"said": false, "reads": 81, "waited": 120000, "held": []}',
     'negative: стоп, о котором скаут так и не сказал, не держит ячейку «останавливающейся» вечно: через 120 с (шаг плана 1.5 с, 81 чтение) слово отпускается — false; '
     'и запись о том, что она держала (issue #124), уходит с ним'),
    ('csh_let_go_phases',
     '',
     r'''await (async () => {
       const said = {};
       for (const phase of ["stopped", "error", "reserved", "", "running", "stopping", "warming", "starting", "broken"]) {
         let t = 0;
         const hold = new rc.CellStopHold({ refresh: async () => {}, phaseOf: () => phase, pause: async () => {}, now: () => (t += 200000) });
         said[phase || "gone"] = await hold.until("x");
       }
       return said;
     })()''',
     '{"stopped": true, "error": true, "reserved": true, "gone": true, "running": false, "stopping": false, "warming": false, "starting": false, "broken": false}',
     'ячейка отпустила память — остановлена, не запустилась, место без модели, пропала с доски (MachinePlanStart.letGo); negative: running, stopping, warming, starting, broken держат слово'),
    ('csh_a_failed_reading_is_asked_again',
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", phase: "running" }] }] });'
     ' globalThis.__n = 0; rc.CELL_STOP_HOLD.refresh = async () => { globalThis.__n += 1; if (globalThis.__n < 3) throw new Error("offline");'
     ' st.setTopology({ ...st.topology, nodes: [] }); };',
     'await (async () => ({ said: await rc.CELL_STOP_HOLD.until("c22001"), reads: globalThis.__n }))()',
     '{"said": true, "reads": 3}',
     'чтение топологии не удалось — оно ничего не говорит о ячейке, и спрашивается снова; ячейка пропала с доски — отпустила'),
    # Issue #124: "stopped" came ~4 s before the card let go of the cell's 31 GB, and the page said stopped and ready to start meanwhile. The hold
    # keeps what the cell held when its stop was asked, and lets go only when the topology says it let go AND its card says the memory is free.
    ('csh_holds_until_the_card_lets_go',
     'const at = (used, row) => st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", gpus: [{ index: 1, memoryTotalMiB: 32607, memoryUsedMiB: used }],'
     ' servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", ...row }] }] });'
     ' at(31900, { phase: "running", pid: 7, gpuMem: { 1: 31636 } }); globalThis.__seen = []; globalThis.__n = 0;'
     ' rc.CELL_STOP_HOLD.refresh = async () => { globalThis.__n += 1; const n = globalThis.__n;'
     '   if (n === 1) at(31948, { phase: "running", pid: 7, gpuMem: {} }); if (n === 2) at(31948, { phase: "stopped" }); if (n === 4) at(0, { phase: "stopped" });'
     '   const row = rc.CELL_STOP_HOLD.over(st.topology.nodes[0], { phase: (s) => s.phase }).servers[0];'
     '   globalThis.__seen.push([n, [...rc._stoppingCells], row.phase, row.gpuMem]); };',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); for (let i = 0; i < 80 && rc._stoppingCells.size; i++) await Promise.resolve();'
     ' return { seen: globalThis.__seen, stopping: [...rc._stoppingCells], pending: rc._pendingCellActions.get("c22001") ?? null, held: [...rc.CELL_STOP_HOLD.stops.keys()] }; })()',
     '{"seen": [[1, ["c22001"], "stopping", {"1": 31636}], [2, ["c22001"], "stopping", {"1": 31636}], [3, ["c22001"], "stopping", {"1": 31636}],'
     ' [4, ["c22001"], "stopping", {}]], "stopping": [], "pending": null, "held": []}',
     'issue #124: стоп держит слово доски, пока карта не освободила память: цифра ячейки ушла (~2 с) — её 30,9 ГБ взяты из того, что она держала, '
     'когда стоп попросили; топология сказала «stopped» (~4,5 с), а карта ещё полна — слово держится; карта свободна — отпущено, и запись ушла; '
     'negative: не по первому «stopped», как раньше, когда страница ~4 с говорила «остановлена» при полной карте'),
    ('csh_record_lives_with_the_stop',
     'st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", gpus: [{ index: 1, memoryTotalMiB: 32607, memoryUsedMiB: 31900 }],'
     ' servers: [{ isSlot: true, clientId: "h1", cellId: "c22001", phase: "running", pid: 7, gpuMem: { 1: 31636 } }] }] });',
     'await (async () => { const out = {}; const held = () => [...rc.CELL_STOP_HOLD.stops.keys()];'
     ' await rc.cellServiceAction("c22001", "stop"); out.asked = [held(), rc.CELL_STOP_HOLD.stops.get("c22001")?.cards ?? null]; rc.CELL_STOP_HOLD.stops.clear();'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, error: "busy" }; await rc.cellServiceAction("c22001", "stop"); out.refused = held();'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 500, error: "nope" }; await rc.cellServiceAction("c22001", "stop"); out.failed = held();'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true }; await rc.cellServiceAction("c22001", "start"); out.start = held();'
     ' return out; })()',
     '{"asked": [["c22001"], {"1": 31636}], "refused": [], "failed": [], "start": []}',
     'issue #124: что ячейка держит, взято до того, как стоп попросили (её цифры уходят из топологии раньше её памяти), — и запись живёт, пока стоп '
     'идёт; negative: отказанный стоп, стоп, не дошедший до машины (500), и старт записи не оставляют'),
    # Issue #652: an on-demand group starts the model again by itself after a Stop. The hold waited for «stopped and the memory free» alone, so
    # a run that began before the card let go kept the word for 120 s over a model that already answered.
    ('csh_another_run_ends_the_hold', STOP_OF,
     '''await (async () => { const run = globalThis.__run, stopOf = globalThis.__stopOf; return {
       letGoThenStarts: await stopOf([816, run(7, 100)], [816, run(7, 100)], [816, STOPPED], [816, run(8, 130, "starting")]),
       letGoThenRuns: await stopOf([816, run(7, 100)], [816, STOPPED], [816, run(8, 130)]),
       letGoThenCopies: await stopOf([816, run(7, 100)], [816, STOPPED], [816, run(null, 130, "downloading")]),
       letGoThenRunsUnnamed: await stopOf([816, run(7, 100)], [816, STOPPED], [816, { phase: "running" }]),
       anotherProcess: await stopOf([816, run(7, 100)], [816, run(8, 130, "warming")]),
       aStartWithNoProcess: await stopOf([816, run(7, 100)], [816, run(7, 100)], [816, run(null, 130, "resolving")]),
       samePidLater: await stopOf([816, run(7, 100)], [816, run(7, 190)]),
       anotherPidAtOnce: await stopOf([816, run(7, 100)], [816, run(8, 100, "warming")]) }; })()''',
     '{"letGoThenStarts": 3, "letGoThenRuns": 2, "letGoThenCopies": 2, "letGoThenRunsUnnamed": 2, "anotherProcess": 1, "aStartWithNoProcess": 2, "samePidLater": 1, "anotherPidAtOnce": 1}',
     'issue #652: ту же сборку запустили снова — слово «останавливается» уходит при первом же чтении, где доска говорит о другом запуске: после «остановлена» '
     'сборка снова запускается, работает или копирует модель, хотя карта ещё держит память прежнего процесса; или «остановлена» не попала в чтение, а процесс уже '
     'другой (pid, startedAt), или у запуска ещё нет процесса; negative: раньше слово держалось 120 с'),
    ('csh_the_run_asked_to_stop_keeps_the_hold', STOP_OF,
     '''await (async () => { const run = globalThis.__run, stopOf = globalThis.__stopOf; return {
       stillRunning: await stopOf([816, run(7, 100)], [816, run(7, 100)], [816, run(7, 100)], [816, run(7, 100)], [816, STOPPED], [0, STOPPED]),
       lateReport: await stopOf([816, run(7, 100)], [816, STOPPED], [816, run(7, 100)], [816, STOPPED], [0, STOPPED]),
       namesNoProcess: await stopOf([816, run(7, 100)], [816, { phase: "running", pid: 0, gpuMem: {} }], [816, STOPPED], [0, STOPPED]),
       forever: await stopOf([816, run(7, 100)]) }; })()''',
     '{"stillRunning": 5, "lateReport": 4, "namesNoProcess": 3, "forever": 81}',
     'issue #652, negative: пока доска говорит о том же процессе, слово держится: «running» ещё три чтения (#87), карта ещё полна после «остановлена» (#124), '
     'отчёт, снятый до остановки, пришёл после неё (#734), строка не называет процесс (#145); 120 с остаются границей — 81 чтение'),
    ('csh_a_stop_while_the_model_loads', STOP_OF,
     '''await (async () => { const run = globalThis.__run, stopOf = globalThis.__stopOf; return {
       sameProcessLoads: await stopOf([816, run(7, 100, "warming")], [816, run(7, 100, "warming")], [816, run(7, 100, "warming")], [816, STOPPED], [816, run(null, 150, "loading")]),
       sameCopy: await stopOf([0, run(null, 100, "downloading")], [0, run(null, 100, "downloading")], [0, run(null, 100, "loading")], [0, STOPPED]),
       nextCopy: await stopOf([0, run(null, 100, "downloading")], [0, run(null, 100, "downloading")], [0, run(null, 160, "downloading")]),
       itsOwnProcess: await stopOf([0, run(null, 100, "loading")], [0, run(null, 100, "loading")], [816, run(7, 103, "warming")],
                                   [816, run(7, 103, "warming"), true], [816, STOPPED], [0, STOPPED]),
       nextProcess: await stopOf([0, run(null, 100, "loading")], [0, run(null, 100, "loading")], [816, run(8, 140, "warming")], [816, run(8, 140)]) }; })()''',
     '{"sameProcessLoads": 4, "sameCopy": 3, "nextCopy": 2, "itsOwnProcess": 5, "nextProcess": 3}',
     'issue #652: «Стоп» во время загрузки. «loading» и «downloading» ещё говорит прежний запуск — слово держится; начался новый — уходит. У запуска не было процесса, '
     'а отчёт назвал процесс: он может быть этого же запуска (отчёт снят до остановки), поэтому решает следующий отчёт, а не первый'),
    ('csa_start_clears_pending',
     '',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); await boardRead(); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"start\\"}"}], "toast": "", "pending": null, "stopping": []}',
     'defect-history: cellServiceAction: start — pending снят первым чтением доски после ответа (#772), _stoppingCells пуст, тоста нет'),
    ('csa_start_whose_peak_may_not_fit_goes_and_warns',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true, peak: { state: "measured", checked: true, warn: true,'
     ' ram: { mib: 23040, at: 1797516300, needMiB: 24192, boundMiB: 23552, fit: "above" }, cards: null } };',
     'await (async () => { try { await rc.cellServiceAction("c22001", "start"); const said = toastText(); await boardRead();'
     ' return { warned: said.includes("RAM may run short") && said.includes("23.7\u00a0GiB") && said.includes("23.0\u00a0GiB") && said.includes("22.5\u00a0GiB, 17.12.2026 14:05"),'
     ' pending: rc._pendingCellActions.get("c22001") ?? null }; } finally { delete globalThis.__fetchReply["/api/topology/server-cell/action"]; } })()',
     '{"warned": true, "pending": null}',
     'issue #712, слово владельца 19.12.2026: старт, чей пик может не поместиться, идёт; ответ несёт предупреждение, и страница говорит его как предупреждение: '
     'нужно с запасом 23,7 против предела 23,0, пик 22,5 и дата; отказа нет — pending снимает чтение доски, как после любого старта'),
    ('csa_a_peak_that_fits_or_a_stop_says_nothing',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true, peak: { state: "measured", checked: true, warn: false,'
     ' ram: { mib: 20000, at: 1797516300, needMiB: 21024, boundMiB: 51814, fit: "fits" }, cards: null } };',
     'await (async () => { try { await rc.cellServiceAction("c22001", "start"); const fits = toastText();'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true, peak: { state: "measured", checked: true, warn: true,'
     ' ram: { mib: 23040, at: 1797516300, needMiB: 24192, boundMiB: 23552, fit: "above" }, cards: null } };'
     ' await rc.cellServiceAction("c22001", "stop"); return { fits, stop: toastText() }; } finally { delete globalThis.__fetchReply["/api/topology/server-cell/action"]; } })()',
     '{"fits": "", "stop": ""}',
     'negative: пик, который помещается, ничего не говорит; и стоп не предупреждает, даже если ответ несёт warn — предупреждение только у запуска (start, restart)'),
    ('csa_body_carries_no_port_nor_machine',
     '',
     'await (async () => { await rc.cellServiceAction("c22001", "restart"); await rc.cellServiceAction("c3f9a02b1", "enable"); return calls().map((c) => Object.keys(JSON.parse(c.body))); })()',
     '[["cellId", "action"], ["cellId", "action"]]',
     'negative: тело действия — только id ячейки и действие: ни port, ни hostId (контроллер знает машину ячейки, порт даёт скаут при старте)'),
    ('csa_boot_clears_pending',
     '',
     'await (async () => { await rc.cellServiceAction("c22001", "boot"); await boardRead(); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"boot\\"}"}], "toast": "", "pending": null, "stopping": []}',
     'positive: cellServiceAction: boot идёт по ветке start — pending снят первым чтением доски после ответа'),
    ('csa_confirmed_model',
     'globalThis.__withLlama();',
     r'''await (async () => {
       document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
       const results = {}, id = "c22001", file = "tulip-5b.gguf", other = "iris-7b.gguf";
       const board = model => st.setTopology({ ...st.topology, stateVersion: "read", nodes: [{ id: "h1", servers: model ? [
         { cellId: id, phase: "stopped", model, slotConfig: { RUNNER: "llama-server", MODEL_FILE: model } }] : [] }] });
       for (const when of ["same", "before", "during", "redrawn", "deleted", "runner", "refused", "offline", "unconfirmed", "cancel"]) {
         F({}); globalThis.__fetchCalls.length = 0;
         board(file);
         const events = [], dataset = { nodeCellLaunch: "h1", cellId: id, nodeCellRunner: "llama-server", nodeCellModel: file, nodeCellWord: file };
         let click, saved = when === "before" ? other : file;
         const btn = { dataset, addEventListener: (_, fn) => { click = fn; } };
         rc.bindServerSlotControls({ querySelectorAll: sel => sel === "[data-node-cell-launch]" ? [btn] : [] });
         globalThis.__stubReturns["dialogs.appConfirm"] = async text => {
           events.push(text);
           if (when === "during" || when === "redrawn") saved = other;
           if (when === "redrawn") { dataset.nodeCellWord = other; dataset.nodeCellModel = other; board(other); }
           if (when === "deleted") saved = null;
           return when !== "cancel";
         };
         globalThis.__stubReturns["topology-render.refreshTopology"] = async () => {
           if (calls().length) return;
           events.push("read");
           if (when === "offline") throw Error("offline");
           board(saved);
           if (when === "runner") rc.boardCell(id).slotConfig.RUNNER = "other";
           if (when === "refused") rc.boardCell(id).ownLine = { refusal: "noAdapter", modelField: "MODEL_FILE" };
           if (when === "unconfirmed") delete st.topology.stateVersion;
         };
         globalThis.__fetchReply["/api/topology/server-cell/action"] = ({body}) => {
           events.push([JSON.parse(body).action, JSON.parse(body).cellId, saved]);
           return { ok: true };
         };
         await click();
         for (let i = 0; i < 5; i++) await new Promise(resolve => setImmediate(resolve));
         results[when] = [events, calls().length, toastText()];
       }
       return results;
     })()''',
     json.dumps({when: [[en("dlgStartModel", model="tulip-5b.gguf")] + ([] if when == "cancel" else ["read"])
                        + ([["start", "c22001", "tulip-5b.gguf"]] if when == "same" else []),
                        int(when == "same"), "" if when in ("same", "cancel") else "⟦warn⟧ " + {
                            "offline": "offline", "unconfirmed": en("enginesMachinesUnread"), "refused": en("engineIdLineNoAdapter")
                        }.get(when, en("buildRecoveryChanged"))]
                 for when in ["same", "before", "during", "redrawn", "deleted", "runner", "refused", "offline", "unconfirmed", "cancel"]}, ensure_ascii=False),
     '#772: ordinary Power checks the model after confirmation, before any action, even if the button was repainted'),
    ('csa_confirmed_model_short',
     'globalThis.__withLlama();',
     r'''await (async () => {
       document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
       const id = "c22001", file = "tulip-5b.gguf", log = [];
       let click, saved = file, again = false;
       const btn = { dataset: { cellId: id, nodeCellRunner: "llama-server", nodeCellModel: file, nodeCellWord: file },
                     addEventListener: (_, fn) => { click = fn; } };
       rc.bindServerSlotControls({ querySelectorAll: sel => sel === "[data-node-cell-launch]" ? [btn] : [] });
       globalThis.__stubReturns["dialogs.appConfirm"] = async () => {
         if (again) saved = "iris-7b.gguf";
         log.push("confirm");
         return true;
       };
       globalThis.__stubReturns["topology-render.refreshTopology"] = async () => {
         log.push(saved);
         st.setTopology({ stateVersion: "current", nodes: [{ id: "h1", servers: [
           { cellId: id, phase: "stopped", slotConfig: { RUNNER: "llama-server", MODEL_FILE: saved } }] }] });
       };
       globalThis.__fetchReply["/api/topology/server-cell/action"] = ({body}) => {
         if (JSON.parse(body).force) { log.push("force"); return { ok: true }; }
         again = true;
         log.push("short");
         return { short: { model: file, needBytes: 45097156608, freeBytes: 1048576000, basis: "weights" } };
       };
       await click();
       return [log, calls().length, toastText()];
     })()''',
     json.dumps([["confirm", "tulip-5b.gguf", "short", "confirm", "iris-7b.gguf"], 1, "⟦warn⟧ " + en("buildRecoveryChanged")], ensure_ascii=False),
     '#772: when the controller asks to start anyway the second confirmation cannot authorize another model'),
    ('csa_library_model_starts_like_any',
     'globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return true; };'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true, bringing: { id: "mv-1" } };',
     r'''await (async () => {
       st.setTopology({ stateVersion: "current", nodes: [{ id: "h1", servers: [
         { cellId: "c22001", slotConfig: { RUNNER: "llama-server", MODEL_FILE: "one.gguf" } }] }] });
       const handlers = [];
       const btn = { dataset: { nodeCellLaunch: "h1", cellId: "c22001", nodeCellWord: "one.gguf", nodeCellRunner: "llama-server",
                                nodeCellLibrary: "NAS", nodeCellLibraryFiles: "model, mmproj" },
                     addEventListener: (ev, fn) => handlers.push(fn) };
       const root = { querySelectorAll: (sel) => (sel === "[data-node-cell-launch]" ? [btn] : []) };
       // The vram hover binds once per page, on the body's dataset.
       document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
       rc.bindServerSlotControls(root);
       await handlers[0]();
       for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r));
       return ({ asked: globalThis.__asked, body: calls().map((c) => c.body), toast: toastText(), choose: typeof rc.askWhereFrom }); })()''',
     json.dumps({"asked": [en("dlgStartCell", cell="c22001")],
                 "body": [json.dumps({"cellId": "c22001", "action": "start"}, separators=(",", ":"))],
                 "toast": "", "choose": "undefined"}, ensure_ascii=False),
     'negative: ▶ у ячейки с моделью в библиотеке — обычное подтверждение старта, без вопроса «с диска или из '
     'библиотеки» и без поля modelFrom на проводе: ответ читали только ячейки контроллера, скаут читает модель на '
     'месте; и ответ сервера «везу модель» больше ничего не говорит; без имени на кнопке ячейку называет её id, не порт'),
    ('csa_engine_cell_start_speaks_of_the_model',
     'globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return false; };'
     ' st.setState({ config: {}, runners: [{ id: "llama-server" }, { id: "custom" }, { id: "ollama", engineCell: true }], artifacts: [], models: [], paths: {} });',
     r'''await (async () => {
       const ask = async (runner, model) => {
         const handlers = [];
         const btn = { dataset: { nodeCellLaunch: "h1", cellId: "c3f9a02b1", nodeCellRunner: runner, nodeCellModel: model },
                       addEventListener: (ev, fn) => handlers.push(fn) };
         const root = { querySelectorAll: (sel) => (sel === "[data-node-cell-launch]" ? [btn] : []) };
         document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
         rc.bindServerSlotControls(root);
         await handlers[0]();
       };
       await ask("ollama", "qwen3:8b"); await ask("custom", "bash run.sh"); await ask("lmstudio", "m");
       return { asked: globalThis.__asked, calls: calls() }; })()''',
     json.dumps({"asked": [en("dlgStartModel", model="qwen3:8b"), en("dlgStartCommand", cell="bash run.sh"),
                           en("dlgStartCommand", cell="m")], "calls": []}, ensure_ascii=False),
     'positive: ▶ у ячейки в Ollama спрашивает о её модели — модель загрузится в память (движка); negative: у командной '
     'ячейки — о команде, названной так, как её показывает доска; раннер, которого реестр не называет ячейкой движка (lmstudio здесь), — тоже о команде; '
     'отказ в диалоге — ни одного запроса'),
    ('csa_start_names_the_last_load_error_once',
     'globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return true; };'
     ' st.setState({ config: {}, runners: [{ id: "llama-server" }], artifacts: [], models: [], paths: {} });',
     r'''await (async () => {
       const word = "openbmb/MiniCPM-o-4_5/F16/model.gguf";
       st.setTopology({ stateVersion: "current", nodes: [{ id: "h1", servers: [
         { cellId: "c22001", slotConfig: { RUNNER: "llama-server", MODEL_FILE: word } }] }] });
       const press = async (dataset) => {
         dataset.nodeCellWord = word;
         const handlers = [];
         const btn = { dataset, addEventListener: (ev, fn) => handlers.push(fn) };
         const root = { querySelectorAll: (q) => (q === "[data-node-cell-launch]" ? [btn] : []) };
         document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
         rc.bindServerSlotControls(root);
         await handlers[0]();
       };
       const warn = "Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16).";
       await press({ nodeCellLaunch: "h1", cellId: "c22001", nodeCellRunner: "llama-server", nodeCellModel: "openbmb/MiniCPM-o-4_5 · F16", nodeCellWarn: warn });
       await press({ nodeCellLaunch: "h1", cellId: "c22001", nodeCellRunner: "llama-server", nodeCellModel: "openbmb/MiniCPM-o-4_5 · F16" });
       return { asked: globalThis.__asked, starts: calls().length }; })()''',
     json.dumps({"asked": ["Last time this file did not load: wrong number of tensors (llama.cpp b9947, 11/16). "
                           + en("dlgStartModel", model="openbmb/MiniCPM-o-4_5 · F16"),
                           en("dlgStartModel", model="openbmb/MiniCPM-o-4_5 · F16")], "starts": 2}, ensure_ascii=False),
     'issue #155: ⟦active⟧ ячейки, файл которой в прошлый раз не загрузился с её движком, спрашивает один раз — сначала ошибка (data-node-cell-warn), '
     'потом сам вопрос старта, — и после «да» запускает; negative: без ошибки вопрос старта как был'),
    ('csa_line_switch_names_its_model',
     'globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return false; };',
     r'''await (async () => {
       const press = async (sel, dataset) => {
         const handlers = [];
         // A folded line's switch: its dataset is the card's, and no card is around it — no closest().
         const btn = { dataset, addEventListener: (ev, fn) => handlers.push(fn) };
         const root = { querySelectorAll: (q) => (q === sel ? [btn] : []) };
         document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
         rc.bindServerSlotControls(root);
         await handlers[0]();
       };
       await press("[data-node-cell-launch]", { nodeCellLaunch: "h1", cellId: "c22001", nodeCellRunner: "llama-server", nodeCellModel: "Qwen3-Embedding-0.6B" });
       await press("[data-node-cell-stop]", { nodeCellStop: "h1", cellId: "c22001", nodeCellModel: "Qwen3-Embedding-0.6B" });
       await press("[data-node-cell-stop]", { nodeCellStop: "h1", cellId: "c3f9a02b1" });
       return { asked: globalThis.__asked, calls: calls() }; })()''',
     json.dumps({"asked": [en("dlgStartModel", model="Qwen3-Embedding-0.6B"),
                           en("dlgStopModel", model="Qwen3-Embedding-0.6B"),
                           en("dlgStopCell", cell="c3f9a02b1")], "calls": []}, ensure_ascii=False),
     'defect-history: тумблер свёрнутой строки спрашивал «Start the server on :22001?» без имени модели — искал её в '
     'карточке через closest("article"), а вокруг строки карточки нет; теперь имя едет в атрибутах ▶/⏹ (живая проверка '
     '2026-09-26); negative: у кнопки без имени — вопрос о ячейке по её id, ни в одном вопросе нет порта; отказ — ни одного запроса'),
    ('csa_engine_start_short_asks_then_forces',
     'globalThis.__asked = [];'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__asked.push({ msg, opts }); return true; };'
     ' let n = 0; globalThis.__fetchReply["/api/topology/server-cell/action"] = () => (++n === 1'
     ' ? { ok: false, hostId: "h1", cellId: "c22041", action: "start", short: { model: "big:70b", needBytes: 45097156608, freeBytes: 1048576000, basis: "weights" } }'
     ' : { ok: true, hostId: "h1", cellId: "c22041", action: "start" });',
     'await (async () => { await rc.cellServiceAction("c22041", "start"); return { bodies: calls().map((c) => c.body), asked: globalThis.__asked, pending: rc._pendingCellActions.get("c22041") ?? null, toast: toastText() }; })()',
     json.dumps({"bodies": ['{"cellId":"c22041","action":"start"}',
                            '{"cellId":"c22041","action":"start","force":true}'],
                 "asked": [{"msg": en("cellEngineShort", model="big:70b", need="≥ 42.0 GB", free="1000 MB"),
                            "opts": {"confirmLabel": en("cellStartAnyway"), "scene": "start"}}],
                 "pending": None, "toast": ""}, ensure_ascii=False),
     'positive: ячейка в движке не влезет — контроллер не стартует её, а спрашивает: вопрос с числами («≥» — только '
     'файл, не меньше) и без порта, согласие — тот же старт с force; тоста «не удалось» нет, метка «запускается» снята'),
    ('csa_engine_start_short_declined',
     'globalThis.__asked = [];'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async (msg) => { globalThis.__asked.push(msg); return false; };'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, short: { model: "google/gemma-4-e4b", needBytes: 7000000000, freeBytes: 4294967296, basis: "engine" } };',
     'await (async () => { await rc.cellServiceAction("c22041", "start"); return { n: calls().length, asked: globalThis.__asked, pending: rc._pendingCellActions.get("c22041") ?? null, toast: toastText() }; })()',
     json.dumps({"n": 1, "asked": [en("cellEngineShort", model="google/gemma-4-e4b", need="≈ 6.5 GB", free="4.0 GB")],
                 "pending": None, "toast": ""}, ensure_ascii=False),
     'negative: «нет» — второго старта нет, метка снята, тоста нет; boundary: оценка не по одному файлу — «≈», а не «≥»'),
    ('csa_no_cell_sends_nothing',
     '',
     'await (async () => { const said = await rc.cellServiceAction("", "start"); return { said, calls: calls(), toast: toastText(), pending: [...rc._pendingCellActions.keys()], stopping: [...rc._stoppingCells] }; })()',
     json.dumps({"said": False, "calls": [], "toast": "⟦warn⟧ " + en("cellActionFailed"), "pending": [], "stopping": []}, ensure_ascii=False),
     'negative: кнопка без id ячейки (доска нарисована не так) — ничего не уходит, ни одной метки «идёт», и оператор слышит, что ничего не '
     'сделано; раньше нечисловой порт уходил на провод как port:null'),
    ('csa_reply_busy_hint',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, error: "slot already in progress" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"start\\"}"}], "toast": "⟦warn⟧ slot already in progress — this host runs one server slot at a time — wait for the current start to finish", "pending": null, "stopping": []}',
     'defect-history: cellServiceAction: ответ ok:false с «already/in progress» → тост с ошибкой И подсказкой cellSlotBusyHint'),
    ('csa_reply_busy_case_insensitive',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, error: "Already Running here" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return toastText(); })()',
     '"⟦warn⟧ Already Running here — this host runs one server slot at a time — wait for the current start to finish"',
     'boundary: cellServiceAction: регэксп busy нечувствителен к регистру («Already Running») → подсказка добавлена'),
    ('csa_says_how_it_went',
     '',
     r'''await (async () => {
       const asked = async (reply, boom) => {
         globalThis.__fetchReply["/api/topology/server-cell/action"] = reply;
         return rc.cellServiceAction("c22001", "start");
       };
       const out = { done: await asked({ ok: true }), refused: await asked({ ok: false, error: "boom" }) };
       globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: true };
       out.stop = await rc.cellServiceAction("c22001", "stop");
       return out;
     })()''',
     '{"done": true, "refused": false, "stop": true}',
     'defect-history (1.3.695, стенд): cellServiceAction говорит, как прошло: true — ячейку попросили, false — отказ, причина уже сказана; без этого план запуска считал отказ успехом'),
    ('csa_says_how_it_went_declined_short',
     'globalThis.__stubReturns["dialogs.appConfirm"] = async () => false;'
     ' globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, short: { model: "m", needBytes: 1, freeBytes: 0, basis: "weights" } };',
     'await rc.cellServiceAction("c22001", "start")',
     'false',
     'negative: оператор не стал запускать ячейку движка, которой не хватает места: это тоже «не запущено»'),
    ('csa_says_how_it_went_failed_request',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 502, error: "unreachable" };',
     'await rc.cellServiceAction("c22001", "start")',
     'false',
     'negative: запрос не прошёл (502, сеть): причина сказана тостом, ответ — false, а не молчаливый успех'),
    ('csa_reply_plain_error',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, error: "boom" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"start\\"}"}], "toast": "⟦warn⟧ boom", "pending": null, "stopping": []}',
     'negative: cellServiceAction: ответ ok:false «boom» → тост «⚠️ boom» без подсказки busy'),
    ('csa_stop_scout_refusal',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = {ok:false,result:{ok:false,result:{ok:false,error:"port in use"}}};',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); return toastText(); })()',
     '"⟦warn⟧ port in use"', "#772: stopping shows the scout’s refusal inside the controller’s reply"),
    ('csa_reply_result_error_precedence',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, result: { error: "nested" }, error: "outer" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return toastText(); })()',
     '"⟦warn⟧ nested"',
     'positive: cellServiceAction: result.error имеет приоритет над error верхнего уровня'),
    ('csa_reply_false_no_text',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return toastText(); })()',
     '"⟦warn⟧ the action failed"',
     'boundary: cellServiceAction: ok:false без текста → t("cellActionFailed")'),
    ('csa_reply_ok_missing_no_toast',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { result: "whatever" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return toastText(); })()',
     '""',
     'negative: cellServiceAction: ответ без поля ok (не === false) → тоста нет'),
    ('csa_stop_reply_error_keeps_pending',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { ok: false, error: "boom" };',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"stop\\"}"}], "toast": "⟦warn⟧ boom", "pending": null, "stopping": []}',
     'issue #87: агент отверг stop (ok:false) — ничего не останавливается, и слово «останавливается» снято сразу, тост «⚠️ boom»; negative: раньше pending/_stoppingCells висели до таймера 1200 мс при занятых кнопках'),
    ('csa_throw_500_start',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 500, error: "nope" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"start\\"}"}], "toast": "⟦warn⟧ nope", "pending": null, "stopping": []}',
     'issue #167: cellServiceAction: api бросил (500 «nope») → catch: тост словами отказа — «⚠️ nope», а не «Error: nope» '
     '(plumbing в тосте оператора), pending и stopping очищены'),
    ('csa_throw_500_stop',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 500, error: "nope" };',
     'await (async () => { await rc.cellServiceAction("c22001", "stop"); return ({ calls: calls(), toast: toastText(), pending: rc._pendingCellActions.get("c22001") ?? null, stopping: [...rc._stoppingCells] }); })()',
     '{"calls": [{"path": "/api/topology/server-cell/action", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\",\\"action\\":\\"stop\\"}"}], "toast": "⟦warn⟧ nope", "pending": null, "stopping": []}',
     'negative: cellServiceAction: stop при 500 → catch снимает _stoppingCells и pending немедленно (без таймера), и тост словами отказа'),
    ('csa_refusal_named_by_a_key_is_said_in_the_readers_language',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 400, error: "MiniCPM/o/AWQ loads with its own Python code, '
     'which the engine runs only when the assembly trusts it", key: "startCodeRefused", params: { field: "TRUST_REMOTE_CODE", '
     'model: "MiniCPM/o/AWQ" } };',
     'await (async () => { ' + IN_RUSSIAN.replace("{BODY}", '(await rc.cellServiceAction("c22001", "start"), toastText())') + ' })()',
     json.dumps("⟦warn⟧ " + ru("startCodeRefused", model="MiniCPM/o/AWQ", field="TRUST_REMOTE_CODE"), ensure_ascii=False),
     'issue #167, the owner: «отказ контроллера приходит тостом по-английски» — ответ называет ключ и его params (rules::AppError::said), '
     'и тост говорит эти слова языка читателя, с моделью и полем из params; английский остаётся в ответе, его читают лог и curl'),
    ('csa_refusal_of_a_key_the_page_lacks_shows_the_sentence',
     'globalThis.__fetchReply["/api/topology/server-cell/action"] = { __status: 400, error: "some other refusal", key: "noSuchKeyAnywhere" };',
     'await (async () => { await rc.cellServiceAction("c22001", "start"); return toastText(); })()',
     '"⟦warn⟧ some other refusal"',
     'negative: отказ, ключ которого нет в таблицах, — как был: тост говорит ту фразу, которой его сказали (иначе оператору было бы пусто '
     'вместо причины), и тот же ответ без ключа вовсе'),
    ('dss_pool_answer', '',
     'await (async () => { await rc.deleteServerSlot("c22001", {poolChoices:[{output:"mm:iris",action:"later"}]}); return JSON.parse(calls()[0].body); })()',
     '{"cellId":"c22001","poolChoices":[{"output":"mm:iris","action":"later"}]}',
     'Deleting the assembly sends the answer about the pools in the very same request.'),
    ('dss_success',
     '',
     'await (async () => { await rc.deleteServerSlot("c22001"); return { calls: calls(), toast: toastText(), deleting: [...rc._deletingSlots] }; })()',
     '{"calls": [{"path": "/api/topology/server-slot/delete", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\"}"}], "toast": "", "deleting": []}',
     'positive: deleteServerSlot: на провод {cellId} — без hostId и порта; после успеха _deletingSlots пуст, тоста нет'),
    ('dss_says_why_the_model_may_still_run',
     '',
     'await (async () => { const i = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href); const shown = [];'
     ' for (const lang of ["ar","de","es","ru","zh","en"]) { await i.setLang(lang);'
     ' for (const key of ["cellDeletedSilent", "cellDeletedOffBoard", "cellDeletedRefused"]) {'
     ' globalThis.__fetchReply["/api/topology/server-slot/delete"] = { ok: true, removed: true, stop: { ok: false, error: "c1 is deleted, and box unreachable", key, params: { name: "Night box" } } };'
     ' await rc.deleteServerSlot("c22001"); shown.push(toastText()); } } return { shown, deleting: [...rc._deletingSlots] }; })()',
     json.dumps({"shown": [_table(code)[key].replace("{name}", "Night box") for code in ("ar", "de", "es", "ru", "zh", "en")
                           for key in ("cellDeletedSilent", "cellDeletedOffBoard", "cellDeletedRefused")], "deleting": []}, ensure_ascii=False),
     'issue #772: сборка удалена, а машина молчит, снята с доски или не подтвердила остановку: страница говорит это на языке читателя, без английской причины'),
    ('dss_a_stopped_model_is_no_news',
     'globalThis.__fetchReply["/api/topology/server-slot/delete"] = { ok: true, removed: true, stop: { ok: true } };',
     'await (async () => { await rc.deleteServerSlot("c22001"); return toastText(); })()',
     '""',
     'negative: машина подтвердила остановку: сказать нечего'),
    ('dss_deleting_set_before_wire',
     'globalThis.__snap = null; globalThis.__stubReturns["topology-render.renderTopology"] = () => { if (globalThis.__snap === null) globalThis.__snap = [...rc._deletingSlots]; };',
     'await (async () => { await rc.deleteServerSlot("c22001"); return globalThis.__snap; })()',
     '["c22001"]',
     'positive: deleteServerSlot: id ячейки лежит в _deletingSlots уже на первом renderTopology — до запроса'),
    ('dss_error_500',
     'globalThis.__fetchReply["/api/topology/server-slot/delete"] = { __status: 500, error: "nope" };',
     'await (async () => { await rc.deleteServerSlot("c22001"); return { calls: calls(), toast: toastText(), deleting: [...rc._deletingSlots] }; })()',
     '{"calls": [{"path": "/api/topology/server-slot/delete", "method": "POST", "body": "{\\"cellId\\":\\"c22001\\"}"}], "toast": "nope", "deleting": []}',
     'при 500 метка снята, а тост говорит слова отказа — «nope», без английского «Error:» перед ними (#787)'),
    ('dss_no_cell_sends_nothing',
     '',
     'await (async () => { await rc.deleteServerSlot(""); return { calls: calls(), deleting: [...rc._deletingSlots] }; })()',
     '{"calls": [], "deleting": []}',
     'negative: без id ячейки удалять нечего — ни запроса, ни метки'),
    ('bind_delete_names_the_cell_and_sends_its_id',
     'globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return true; };',
     r'''await (async () => {
       const press = async (dataset) => {
         const handlers = [];
         const btn = { dataset, addEventListener: (ev, fn) => handlers.push(fn) };
         const root = { querySelectorAll: (q) => (q === "[data-node-slot-del]" ? [btn] : []) };
         document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
         rc.bindServerSlotControls(root);
         handlers[0]();
         for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r));
       };
       await press({ nodeSlotDel: "c22001", cellId: "c22001", nodeCellModel: "Qwen3-8B" });
       await press({ nodeSlotDel: "c3f9a02b1", cellId: "c3f9a02b1" });
       return { asked: globalThis.__asked, sent: calls().map((c) => [c.path, c.body]) }; })()''',
     json.dumps({"asked": [en("dlgDeleteCell", cell="Qwen3-8B"), en("dlgDeleteCell", cell="c3f9a02b1")],
                 "sent": [["/api/pools/replacements", '{"cellIds":["c22001"]}'],
                          ["/api/topology/server-slot/delete", '{"cellId":"c22001"}'],
                          ["/api/pools/replacements", '{"cellIds":["c3f9a02b1"]}'],
                          ["/api/topology/server-slot/delete", '{"cellId":"c3f9a02b1"}']]}, ensure_ascii=False),
     '✕ спрашивает о ячейке так, как её называет доска (имя едет с кнопкой), а без имени — её id; negative: ни порта в вопросе, ни порта на проводе'),
    ('bind_boot_sends_the_cell_and_its_switch',
     '',
     r'''await (async () => {
       const handlers = [];
       const btn = { dataset: { nodeCellBoot: "h1", cellId: "c22001", nodeCellBootAction: "enable" }, addEventListener: (ev, fn) => handlers.push(fn) };
       const root = { querySelectorAll: (q) => (q === "[data-node-cell-boot]" ? [btn] : []) };
       document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
       rc.bindServerSlotControls(root);
       await handlers[0]();
       return calls().map((c) => c.body); })()''',
     json.dumps(['{"cellId":"c22001","action":"enable"}']),
     'автозапуск: ↥ шлёт id ячейки со своей кнопки и своё действие; negative: без порта и без машины'),
     ('bind_configure_goes_to_the_machine_settings_not_the_dialog',
      KEPT_CELLS + ' globalThis.__jumped = []; globalThis.location.assign = (u) => { globalThis.__jumped.push(u); };',
      r'''await (async () => {
        const handlers = [];
        const btn = { dataset: { nodeCellStart: "h1", cellId: "c3f9a02b1", nodeRole: "host" }, addEventListener: (ev, fn) => handlers.push(fn) };
        const root = { querySelectorAll: (q) => (q === "[data-node-cell-start]" ? [btn] : []) };
        document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
        rc.bindServerSlotControls(root);
        handlers[0]();
        for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r));
        return { jumped: globalThis.__jumped, holds: rc.CELL_FORM.holds("c3f9a02b1"),
          host: rc.CELL_FORM.hostId(), asked: calls() }; })()''',
      '{"jumped": ["/machine?host=h1&cell=c3f9a02b1&tab=settings"], "holds": false, "host": "", "asked": []}',
      'issue #195: ⚙ ведёт на страницу машины, на узел «Настройки» этой сборки (машина и ячейка — с кнопки); '
      'negative: никакой экран не позван — форма не заполнена, редактор не переехал, за формой на провод никто не ходил'),
    ('cell_editor_is_one_node_moved_between_hosts',
     '',
     r'''await (async () => {
       const seen = [];
       rc.CELL_FORM.on("moved", (to, left) => seen.push([to, left]));
       F({ cellEditor: { id: "cellEditor" }, "cws-engine-a": { id: "cws-engine-a" }, "cws-engine-b": { id: "cws-engine-b" } });
       const fields = globalThis.__fields;
       const m1 = rc.CELL_FORM.mount("cws-engine-a");
       const m2 = rc.CELL_FORM.mount("cws-engine-b");
       const m3 = rc.CELL_FORM.mount("cws-engine-b");
       return { moved: seen, again: m3, host: rc.CELL_FORM.hostId(),
         a: fields["cws-engine-a"].children.map((n) => n.id), b: fields["cws-engine-b"].children.map((n) => n.id) }; })()''',
     '{"moved": [["cws-engine-a", ""], ["cws-engine-b", "cws-engine-a"]], "again": true, "host": "cws-engine-b",'
     ' "a": [], "b": ["cellEditor"]}',
     'шов #196/#197: редактор — один узел, и mount его переставляет, не копируя (у прежнего хозяина детей нет,'
     ' у нового — он один); «moved» несёт, откуда и куда узел ушёл; negative: повторный mount туда же не двигает'
     ' узел вторично и не рождает лишнего события'),
    ('dtca_yes_named',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; }; st.topology.clients = [{ id: "c1", agents: [{ id: "a1", name: "Scout" }] }];',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { calls: calls(), toast: toastText(), confirm: globalThis.__msg }; })()',
     '{"calls": [{"path": "/api/topology/client/agent/delete", "method": "POST", "body": "{\\"clientId\\":\\"c1\\",\\"agentId\\":\\"a1\\"}"}], "toast": "Removed Scout", "confirm": {"msg": "Delete agent “Scout” from the list?", "opts": {"title": "Delete agent", "confirmLabel": "Delete"}}}',
     'positive: deleteTopologyClientAgent: диалог с именем агента «Scout» и своим заголовком (раньше — общий «Confirm service action?»), на провод {clientId, agentId}; обещания «вернётся с heartbeat» больше нет — вернуть его некому'),
    ('dtca_ports_named',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; }; st.topology.clients = [{ id: "c1", agents: [{ id: "a1", name: "Scout" }, { id: "a2", name: "Other" }] }]; st.topology.assignments = { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "skynet:proxy:23001" }, { role: "fallback", proxyId: "skynet:proxy:23002" }] }, { agentId: "a2", routes: [{ role: "primary", proxyId: "skynet:proxy:23009" }] }] } }; globalThis.__fetchReply["/api/topology/client/agent/delete"] = { ok: true, freedPorts: [23001] };',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { toast: toastText(), confirm: globalThis.__msg.msg }; })()',
     '{"toast": "Removed Scout; freed ports: :23001", "confirm": "Delete agent “Scout” from the list?\\n\\nIts ports :23001 :23002 stay free: bind them to another agent, or delete them with Edit in Routing."}',
     'positive: у агента есть порты — диалог называет его порты (оба, по порядку ролей, без чужого :23009), говорит, что они останутся, и где их удалить (✎ в Маршрутизации — «окна порта» для порта без клиента не было); тост — какие порты больше никто не держит'),
    ('dtca_one_port_in_the_singular',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return false; }; st.topology.clients = [{ id: "c1", agents: [{ id: "a1", name: "Scout" }] }]; st.topology.assignments = { c1: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "skynet:proxy:23001" }] }] } };',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { calls: calls(), confirm: globalThis.__msg.msg }; })()',
     '{"calls": [], "confirm": "Delete agent “Scout” from the list?\\n\\nIts port :23001 stays free: bind it to another agent, or delete it with Edit in Routing."}',
     'один порт — в единственном числе (было «Its ports :23001»); negative: «отмена» — запроса нет'),
    ('dtca_ports_other_agent_only',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return false; }; st.topology.clients = [{ id: "c1", agents: [{ id: "a1", name: "Scout" }] }]; st.topology.assignments = { c1: { assignments: [{ agentId: "a2", routes: [{ role: "primary", proxyId: "skynet:proxy:23009" }] }] }, c2: { assignments: [{ agentId: "a1", routes: [{ role: "primary", proxyId: "skynet:proxy:23011" }] }] } };',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { calls: calls(), confirm: globalThis.__msg.msg, ports: rc.savedAgentPorts("c1", "a1"), missing: rc.savedAgentPorts("nope", "a1") }; })()',
     '{"calls": [], "confirm": "Delete agent “Scout” from the list?", "ports": [], "missing": []}',
     'negative: порты чужого агента и агента с тем же id у другого клиента — не его; нет записи — нет портов, диалог короткий'),
    ('dtca_yes_unknown_uses_id',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; }; st.topology.clients = [{ id: "c1" }];',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a7"); return { calls: calls(), confirm: globalThis.__msg.msg }; })()',
     '{"calls": [{"path": "/api/topology/client/agent/delete", "method": "POST", "body": "{\\"clientId\\":\\"c1\\",\\"agentId\\":\\"a7\\"}"}], "confirm": "Delete agent “a7” from the list?"}',
     'boundary: deleteTopologyClientAgent: агент не найден → в диалоге его id'),
    ('dtca_no',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return false; };',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [], "toast": ""}',
     'negative: deleteTopologyClientAgent: отказ → ничего'),
    ('dtca_500',
     'globalThis.__fetchReply["/api/topology/client/agent/delete"] = { __status: 500, error: "nope" };',
     'await (async () => { await rc.deleteTopologyClientAgent("c1", "a1"); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [{"path": "/api/topology/client/agent/delete", "method": "POST", "body": "{\\"clientId\\":\\"c1\\",\\"agentId\\":\\"a1\\"}"}], "toast": "nope"}',
     'negative: deleteTopologyClientAgent: 500 → тост словами отказа — «nope»'),
    ('rsif_empty_false',
     '',
     'rc.remoteStartupInFlight()',
     'false',
     'negative: remoteStartupInFlight: ничего не стартует → false'),
    ('rsif_server_startup_phases',
     '',
     '["resolving", "downloading", "loading", "running", "stopped", "error"].map((ph) => { st.topology.nodes = [{ id: "h1", servers: [{ cellId: "c1", phase: "stopped" }, { cellId: "c2", phase: ph }] }]; return ph + "=" + rc.remoteStartupInFlight(); })',
     '["resolving=true", "downloading=true", "loading=true", "running=false", "stopped=false", "error=false"]',
     'boundary: remoteStartupInFlight: ячейка машины в resolving/downloading/loading → true; running/stopped/error → false'),
    ('rsif_server_not_remote_false',
     'st.topology.nodes = [{ id: "h1", servers: [{ cellId: "c1", phase: "running" }] }]; st.topology.server = { llamaServers: [{ isRemote: true, phase: "downloading" }] };',
     'rc.remoteStartupInFlight()',
     'false',
     'negative (issue #85): ячейки читаются на своих машинах — копия в server.llamaServers, которой больше нет в ответе, не считается'),
    ('rename_agent_wire',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "  Hotel  ";',
     'await (async () => { await rc.renameTopologyAgent("box-a", "ag1", "old"); return calls(); })()',
     '[{"path": "/api/topology/client/agent-alias", "method": "POST", "body": "{\\"hostId\\":\\"box-a\\",\\"agentId\\":\\"ag1\\",\\"name\\":\\"Hotel\\"}"}]',
     'positive: переименование агента — псевдоним обрезается и уходит с hostId и agentId'),
    ('rename_agent_cancelled',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => null;',
     'await (async () => { await rc.renameTopologyAgent("box-a", "ag1", "old"); return calls(); })()',
     '[]',
     'negative: отменённый диалог не шлёт ничего'),
    ('rename_agent_blank_clears',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "   ";',
     'await (async () => { await rc.renameTopologyAgent("box-a", "ag1", "old"); return JSON.parse(calls()[0].body).name; })()',
     '""',
     'as-is: пробелы — это СНЯТИЕ псевдонима, а не отмена (в отличие от имени нового клиента входа, где пробелы = отмена: consumers.js); расхождение зафиксировано'),
    ('route_model_lock_carries_the_name',
     '',
     'await (async () => { await rc.setRouteModelLock("h1", "ag1", "primary", "  gpt-5.4-mini  ", false); return calls(); })()',
     '[{"path": "/api/topology/agent-route/model", "method": "POST", "body": "{\\"hostId\\":\\"h1\\",\\"agentId\\":\\"ag1\\",\\"role\\":\\"primary\\",\\"modelName\\":\\"gpt-5.4-mini\\"}"}]',
     'positive: замок несёт имя с собой — иначе закрытие замка стёрло бы имя оператора; auto=false НЕ шлёт modelNameAuto'),
    ('route_model_lock_auto_adds_flag',
     '',
     'await (async () => { await rc.setRouteModelLock("h1", "ag1", "primary", "x", true); return JSON.parse(calls()[0].body).modelNameAuto; })()',
     'true',
     'negative: auto=true — поле появляется; пара к предыдущему пину'),
    ('route_model_empty_clears',
     'globalThis.__stubReturns["dialogs.appPrompt"] = async () => "   ";',
     'await (async () => { await rc.editRouteModel("h1", "ag1", "primary", "old", false); return JSON.parse(calls()[0].body).modelName; })()',
     '""',
     'positive: пустое имя — это ОЧИСТКА (порт снова зовётся именем апстрима), а не отмена'),
    ('nvidia_sources_skip_a_controller_that_cannot_read_its_gpu',
     '',
     '(() => { const host = (id, state, gpus) => ({ id, name: id.toUpperCase(), state, gpus }); const top = { hosts: [host("box-a", "online", [{ name: "RTX" }]), host("box-b", "offline", [{ name: "RTX" }]), host("box-c", "online", [])] };'
     ' const ids = (mon) => rc.nvidiaSmiSources(top, mon, () => "me").map((s) => s.id);'
     ' return [ids({ latest: { gpu: { ok: false, error: "no scout" } } }), ids({ latest: { gpu: { ok: true } } }), ids(null), rc.nvidiaSmiSources({ hosts: [] }, { latest: { gpu: { ok: false } } }, () => "me")]; })()',
     '[["box-a"],["local","box-a"],["local","box-a"],[]]',
     'контроллер, который не читает свою карту (в контейнере без скаута своей машины), — не источник; источников нет — пусто, и ящик nvidia-smi на краю доски прячется (был над карточкой пула NAS); negative: показаний ещё нет — контроллер в списке, как раньше; машины без карты и молчащие не в списке'),
    ('nvidia_source_kept_when_still_listed',
     '',
     'rc.surviving_nvidiaSmiSource([{ id: "local" }, { id: "c1" }, { id: "c2" }], "c2")',
     '"c2"',
     'positive: выбранный источник на месте — остаётся выбранным'),
    ('nvidia_source_resets_when_its_client_vanishes',
     '',
     'rc.surviving_nvidiaSmiSource([{ id: "local" }, { id: "c1" }], "c2")',
     '"local"',
     'negative: выбранный клиент исчез — источник возвращается на контроллер, иначе опрос уходит на ушедший хост'),
    ('nvidia_source_resets_with_one_source_left',
     '',
     'rc.surviving_nvidiaSmiSource([{ id: "local" }], "c1")',
     '"local"',
     'boundary: остался ОДИН источник — правило всё равно срабатывает; раньше починка стояла ПОСЛЕ раннего возврата, и ровно этот случай её миновал: опрос навсегда уходил на исчезнувший хост, а кнопки, чтобы вернуться, уже не рисовались'),
    ('nvidia_source_empty_list_is_local',
     '',
     '[rc.surviving_nvidiaSmiSource([], "c1"), rc.surviving_nvidiaSmiSource(null, "c1")]',
     '["local","local"]',
     'boundary: пустой и отсутствующий список — контроллер, а не падение'),
    ('host_record_by_id',
     'st.topology.hosts = [{ id: "h1", name: "Box A" }]; st.topology.clients = [{ id: "h1", name: "Client name" }, { id: "c9", name: "C9" }];',
     '[rc.topologyHost("h1").name, rc.topologyHost("c9"), rc.topologyHost("")]',
     '["Box A", null, null]',
     'positive: машину ищут в topology.hosts; клиент с тем же или своим id — не машина, и его нет — null, а не пустой объект'),
    ('host_record_without_hosts',
     'st.setTopology({ proxies: [], clients: [{ id: "h1", name: "C" }], routers: [], assignments: {}, nodes: [] });',
     'rc.topologyHost("h1")',
     'null',
     'negative: в ответе нет раздела hosts — ни одной машины, а не падение и не подстановка клиента'),
    ('disconnect_live_scout',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirmTyped"] = async (msg, phrase, opts) => { globalThis.__msg = { msg, phrase, opts }; return true; };'
     ' st.topology.hosts = [{ id: "h2", name: "Box B", state: "online", lastSeen: Math.round(Date.now() / 1000) - 20 }];'
     ' globalThis.__fetchReply["/api/topology/scout/disconnect"] = { ok: true, hostId: "h2", unpaired: true };',
     'await (async () => { await rc.disconnectScout("h2"); return { calls: calls(), toast: toastText(), confirm: globalThis.__msg }; })()',
     json.dumps({"calls": [{"path": "/api/topology/scout/disconnect", "method": "POST", "body": "{\"hostId\":\"h2\"}"}],
                 "toast": en("scoutDisconnected", name="Box B"),
                 "confirm": {"msg": en("dlgDisconnectScout", name="Box B"), "phrase": "Box B",
                             "opts": {"confirmLabel": en("nodeDisconnectScout"), "detail": "Box B"}}}, ensure_ascii=False),
     'positive: скаут отвечает — диалог «отключить» просит ВПИСАТЬ имя машины (не только нажать), на провод только {hostId}; тост — скаут отключён'),
    ('disconnect_silent_scout_forgets',
     'globalThis.__msg = null; globalThis.__phrase = null; globalThis.__stubReturns["dialogs.appConfirmTyped"] = async (msg, phrase) => { globalThis.__msg = msg; globalThis.__phrase = phrase; return true; };'
     ' st.topology.hosts = [{ id: "h2", name: "Box B", state: "stale", lastSeen: Math.round(Date.now() / 1000) - 600 }];'
     ' globalThis.__fetchReply["/api/topology/scout/disconnect"] = { ok: true, hostId: "h2", unpaired: false };',
     'await (async () => { await rc.disconnectScout("h2"); return { toast: toastText(), msg: globalThis.__msg, phrase: globalThis.__phrase }; })()',
     json.dumps({"toast": en("scoutForgottenSilent", name="Box B"),
                 "msg": en("dlgForgetSilentScout", name="Box B", ago=en("nodeScoutLastReport", ago="10m")),
                 "phrase": "Box B"},
                ensure_ascii=False),
     'positive: скаут молчит — диалог говорит «забыть» и сколько он молчит и тоже просит вписать имя машины, а тост — что забыта, скаут не ответил'),
    ('other_machine_in_the_page_language',
     'globalThis.__fetchReply["/api/engines/start"] = { __status: 502, error: "raw controller error",'
     ' key: "driverOtherMachine", params: {host:"Studio",other:"Lab"} };',
     'await (async () => { const i = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href); const shown = [];'
     ' for (const lang of ["ar","de","es","ru","zh","en"]) { await i.setLang(lang);'
     ' await rc.serveEngine("h2", "lmstudio", "LM Studio", "Studio", "start"); shown.push(toastText()); } return shown; })()',
     json.dumps([_table(code)["driverOtherMachine"].replace("{host}", "Studio").replace("{other}", "Lab")
                 for code in ("ar", "de", "es", "ru", "zh", "en")], ensure_ascii=False),
     'отказ при пуске через err.message называет обе машины на языке страницы'),
    ('disconnect_another_scout_keeps_its_controller',
     'globalThis.__stubReturns["dialogs.appConfirmTyped"] = async () => true;'
     ' st.topology.hosts = [{ id: "h2", name: "Studio", state: "online" }];'
     ' globalThis.__fetchReply["/api/topology/scout/disconnect"] = { ok: true, hostId: "h2", unpaired: false, otherMachine: "Lab" };',
     'await (async () => { await rc.disconnectScout("h2"); return toastText(); })()',
     json.dumps(en("scoutForgottenOther", name="Studio", other="Lab")),
     'убрана только запись, другая машина осталась привязана'),
    ('disconnect_declined',
     'globalThis.__stubReturns["dialogs.appConfirmTyped"] = async () => false; st.topology.hosts = [{ id: "h2", name: "Box B", state: "online" }];',
     'await (async () => { await rc.disconnectScout("h2"); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [], "toast": ""}',
     'negative: отказ в подтверждении — ничего не уходит'),
    ('disconnect_refused_by_the_scout',
     'st.topology.hosts = [{ id: "h2", name: "Box B", state: "online" }];'
     ' globalThis.__fetchReply["/api/topology/scout/disconnect"] = { __status: 502, error: "the scout of h2 refused to let go: fleet token required" };',
     'await (async () => { await rc.disconnectScout("h2"); return toastText(); })()',
     '"the scout of h2 refused to let go: fleet token required"',
     'negative: скаут отказал — отказ доходит до оператора, тоста «отключён» нет'),
    ('disconnect_unknown_host_names_its_id',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirmTyped"] = async (msg, phrase) => { globalThis.__msg = [msg, phrase]; return false; };',
     'await (async () => { await rc.disconnectScout("h9"); return globalThis.__msg; })()',
     json.dumps([en("dlgDisconnectScout", name="h9"), "h9"], ensure_ascii=False),
     'boundary: записи нет — диалог называет id и просит вписать его; «молчит» он сказать не может, и не говорит'),
    ('smi_sources_name_the_controller_machine_once',
     'F({ nvidiaSmiSources: { innerHTML: "", querySelectorAll: () => [] } });'
     ' st.topology.server = { name: "Ctl-Display", ip: "10.0.0.5", hostname: "ctl-host" };'
     ' st.topology.nodes = [{ id: "h0", name: "box-ctl", ip: "10.0.0.5", controllerMachine: true }, { id: "h1", name: "Box A", ip: "10.0.0.9" }];'
     ' st.topology.hosts = [{ id: "h0", name: "box-ctl", state: "online", gpus: [{ name: "NVIDIA GeForce RTX 5090" }] },'
     ' { id: "h1", name: "Box A", state: "online", gpus: [{ name: "NVIDIA GeForce RTX 3090" }] }];',
     '(rc.renderNvidiaSmiSourceButtons(), [...globalThis.__fields.nvidiaSmiSources.innerHTML.matchAll(/data-smi-source="([^"]*)"[^>]*>\\s*([^<]*?)\\s*</g)].map((x) => [x[1], x[2]]))',
     '[["local", "box-ctl"], ["h1", "Box A · RTX 3090"]]',
     'positive: машина контроллера названа, как на доске (её узел); negative: не старым отображаемым именем «Ctl-Display», и её скаут не второй кнопкой — та же машина'),
    ('smi_sources_are_answering_hosts_with_a_gpu',
     'F({ nvidiaSmiSources: { innerHTML: "", querySelectorAll: () => [] } });'
     ' st.topology.server = { name: "Ctl" };'
     ' st.topology.hosts = [{ id: "h1", name: "Box A", state: "online", gpus: [{ name: "NVIDIA GeForce RTX 3090" }] },'
     ' { id: "h2", name: "Box B", state: "stale", gpus: [{ name: "RTX" }] }, { id: "h3", name: "Box C", state: "online", gpus: [] }];'
     ' st.topology.clients = [{ id: "c1", name: "Client", state: "online", gpus: [{ name: "RTX" }] }];',
     '(rc.renderNvidiaSmiSourceButtons(), [...globalThis.__fields.nvidiaSmiSources.innerHTML.matchAll(/data-smi-source="([^"]*)"/g)].map((x) => x[1]))',
     '["local", "h1"]',
     'positive: источники nvidia-smi — контроллер и машины, чей скаут отвечает и видит карту; молчащая, безкарточная и строка клиента — нет'),
    # ── an engine's model next to the cells: unload and delete (step 3) ──
    # Loading left the board on 2026-09-26 (the operator's choice B): a model
    # is reached through a cell in its engine, which loads it when it starts.
    ('engine_unload_confirmed_like_a_stop',
     'globalThis.__msg = null; globalThis.__asked = 0;'
     ' globalThis.__stubReturns["dialogs.appPrompt"] = async () => { globalThis.__asked += 1; return "4096"; };'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; };',
     'await (async () => { await rc.actOnEngineModel("box-a", "lmstudio", "LM Studio", "qwen/qwen3-0.6b", "unload"); return { calls: calls(), confirm: globalThis.__msg, asked: globalThis.__asked }; })()',
     json.dumps({"calls": [{"path": "/api/engines/unload", "method": "POST",
                            "body": "{\"hostId\":\"box-a\",\"kind\":\"lmstudio\",\"model\":\"qwen/qwen3-0.6b\"}"}],
                 "confirm": {"msg": en("nodeEngineUnloadConfirm", model="qwen/qwen3-0.6b", engine="LM Studio"),
                             "opts": {"confirmLabel": en("nodeEngineUnload"), "scene": "stop"}},
                 "asked": 0}, ensure_ascii=False),
     'positive: выгрузка подтверждается, как остановка ячейки, и называет движок; окно не спрашивается'),
    ('engine_unload_declined',
     'globalThis.__stubReturns["dialogs.appConfirm"] = async () => false;',
     'await (async () => { await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen3:8b", "unload"); return { calls: calls(), toast: toastText() }; })()',
     '{"calls": [], "toast": ""}',
     'negative: отказ в подтверждении — ничего не уходит'),
    ('engine_load_is_not_the_boards',
     'globalThis.__asked = [];'
     ' for (const d of ["appConfirm", "appConfirmChoice", "appPrompt"]) globalThis.__stubReturns["dialogs." + d] = async () => { globalThis.__asked.push(d); return true; };',
     'await (async () => { for (const op of ["load", "pull", "", undefined]) await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen3:8b", op); return { calls: calls(), toast: toastText(), asked: globalThis.__asked }; })()',
     '{"calls": [], "toast": "", "asked": []}',
     'negative: загрузки с доски нет — модель доходит до дела через ячейку в своём движке; «load» и любое другое '
     'действие не спрашивают и не шлют ничего'),
    ('engine_act_takes_the_board_it_answers_with',
     'globalThis.__fetchReply["/api/engines/unload"] = { ok: true, topology: { proxies: [], clients: [], routers: [], assignments: {},'
     ' nodes: [{ id: "box-a", engines: [{ kind: "ollama", models: [{ name: "qwen3:8b", action: { op: "unload", since: 7 } }] }] }] } };',
     'await (async () => { await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen3:8b", "unload"); return st.topology.nodes[0].engines[0].models[0].action; })()',
     '{"op": "unload", "since": 7}',
     'positive: доска из ответа — сразу в состояние: модель «выгружается» до следующего опроса'),
    ('engine_button_carries_its_line',
     'globalThis.__msgs = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg) => { globalThis.__msgs.push(msg); return true; };',
     'await (async () => { const b = (act, machine) => ({ dataset: { engineHost: "box-a", engineKind: "lmstudio", engineLabel: "LM Studio", engineModel: "qwen/qwen3-0.6b", engineAct: act, ...(machine === undefined ? {} : { engineMachine: machine }) } });'
     ' await rc.actOnEngineButton(b("unload")); await rc.actOnEngineButton(b("delete", "Box A")); await rc.actOnEngineButton(b("delete")); await rc.actOnEngineButton(b("load"));'
     ' return { msgs: globalThis.__msgs, sent: calls().map((c) => [c.path, c.body]) }; })()',
     json.dumps({"msgs": [en("nodeEngineUnloadConfirm", model="qwen/qwen3-0.6b", engine="LM Studio"),
                          en("nodeEngineDeleteConfirm", model="qwen/qwen3-0.6b", engine="LM Studio", machine="Box A"),
                          en("nodeEngineDeleteConfirm", model="qwen/qwen3-0.6b", engine="LM Studio", machine="box-a")],
                 "sent": [["/api/engines/unload", "{\"hostId\":\"box-a\",\"kind\":\"lmstudio\",\"model\":\"qwen/qwen3-0.6b\"}"],
                          ["/api/engines/delete", "{\"hostId\":\"box-a\",\"kind\":\"lmstudio\",\"model\":\"qwen/qwen3-0.6b\"}"],
                          ["/api/engines/delete", "{\"hostId\":\"box-a\",\"kind\":\"lmstudio\",\"model\":\"qwen/qwen3-0.6b\"}"]]},
                ensure_ascii=False),
     'кнопка строки несёт машину, движок, модель и действие; окно удаления называет машину её именем, а без имени — её '
     'id; «load» с кнопки не шлёт ничего'),
    ('engine_server_stop_confirmed',
     'globalThis.__msg = null;'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; };'
     ' globalThis.__fetchReply["/api/engines/stop"] = { ok: true, topology: { proxies: [], clients: [], routers: [], assignments: {}, nodes: [{ id: "box-a", engines: [{ kind: "ollama", serverAction: { op: "stop", since: 3 } }] }] } };',
     'await (async () => { await rc.serveEngine("box-a", "ollama", "Ollama", "Box A", "stop"); return { calls: calls(), confirm: globalThis.__msg, mark: st.topology.nodes[0].engines[0].serverAction }; })()',
     json.dumps({"calls": [{"path": "/api/engines/stop", "method": "POST", "body": "{\"hostId\":\"box-a\",\"kind\":\"ollama\"}"}],
                 "confirm": {"msg": en("nodeEngineStopConfirm", engine="Ollama", machine="Box A"),
                             "opts": {"confirmLabel": en("nodeEngineStop"), "scene": "stop"}},
                 "mark": {"op": "stop", "since": 3}}, ensure_ascii=False),
     'positive: остановка сервера — с вопросом, как остановка ячейки (называет движок и машину); доска из ответа — сразу'),
    ('engine_server_stop_declined',
     'globalThis.__stubReturns["dialogs.appConfirm"] = async () => false;',
     'await (async () => { await rc.serveEngine("box-a", "ollama", "Ollama", "Box A", "stop"); return calls(); })()',
     '[]',
     'negative: «нет» — ничего не уходит'),
    ('engine_server_start_asks_nothing',
     'globalThis.__asked = 0; globalThis.__stubReturns["dialogs.appConfirm"] = async () => { globalThis.__asked += 1; return false; };',
     'await (async () => { await rc.serveEngineButton({ dataset: { engineHost: "box-a", engineKind: "lmstudio", engineLabel: "LM Studio", engineMachine: "Box A", engineServe: "start" } }); return { calls: calls(), asked: globalThis.__asked }; })()',
     json.dumps({"calls": [{"path": "/api/engines/start", "method": "POST", "body": "{\"hostId\":\"box-a\",\"kind\":\"lmstudio\"}"}],
                 "asked": 0}),
     'пуск — без вопроса (память берёт только загрузка модели); кнопка несёт машину, движок и действие'),
    ('engine_server_refusal_in_its_words',
     'globalThis.__fetchReply["/api/engines/start"] = { __status: 502, error: "box-a: LM Studio on port 1234 cannot start from here" };',
     'await (async () => { await rc.serveEngine("box-a", "lmstudio", "LM Studio", "Box A", "start"); return toastText(); })()',
     json.dumps("box-a: LM Studio on port 1234 cannot start from here"),
     'negative: отказ — словами отказавшего'),
    ('engine_no_download_from_the_board',
     '',
     '[typeof rc.pullEngineModel, typeof rc.pullEngineButton]',
     '["undefined","undefined"]',
     "defect-guard: окна «скачать модель в Ollama / LM Studio» нет — скачивания через караван нет (оператор, 2026-09-27)"),
    ('engine_delete_confirmed_as_danger',
     'globalThis.__msg = null;'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async (msg, opts) => { globalThis.__msg = { msg, opts }; return true; };',
     'await (async () => { await rc.actOnEngineButton({ dataset: { engineHost: "box-a", engineKind: "ollama", engineLabel: "Ollama", engineModel: "qwen2.5:0.5b", engineAct: "delete", engineMachine: "Box A" } }); return { calls: calls(), confirm: globalThis.__msg }; })()',
     json.dumps({"calls": [{"path": "/api/engines/delete", "method": "POST", "body": "{\"hostId\":\"box-a\",\"kind\":\"ollama\",\"model\":\"qwen2.5:0.5b\"}"}],
                 "confirm": {"msg": en("nodeEngineDeleteConfirm", model="qwen2.5:0.5b", engine="Ollama", machine="Box A"),
                             "opts": {"confirmLabel": en("nodeEngineDelete")}}}, ensure_ascii=False),
     'positive: удалить модель — только через окно (вид «опасно», без «stop»), называет модель, движок и машину'),
    ('engine_delete_declined',
     'globalThis.__stubReturns["dialogs.appConfirm"] = async () => false;',
     'await (async () => { await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen2.5:0.5b", "delete", "Box A"); return calls(); })()',
     '[]',
     'negative: «нет» — ничего не удалено'),
    ('engine_delete_without_a_name_says_the_id',
     'globalThis.__msg = null; globalThis.__stubReturns["dialogs.appConfirm"] = async (msg) => { globalThis.__msg = msg; return false; };',
     'await (async () => { await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen2.5:0.5b", "delete"); return globalThis.__msg; })()',
     json.dumps(en("nodeEngineDeleteConfirm", model="qwen2.5:0.5b", engine="Ollama", machine="box-a"), ensure_ascii=False),
     'boundary: у машины нет имени — окно называет её id, а не пустое место'),
    ('engine_act_refusal_in_its_words',
     'globalThis.__fetchReply["/api/engines/unload"] = { __status: 409, error: "qwen3:8b is not loaded" };',
     'await (async () => { await rc.actOnEngineModel("box-a", "ollama", "Ollama", "qwen3:8b", "unload"); return { toast: toastText(), nodes: st.topology.nodes.length }; })()',
     '{"toast": "qwen3:8b is not loaded", "nodes": 0}',
     'negative: отказ — словами отказавшего, доска не тронута'),
    # ── a cell in an engine from the "+" on its model's line (2026-09-26, the operator's choice B) ──
    ('erc_plus_asks_nothing',
     ERC_SETUP + ' globalThis.__fetchReply["/api/topology/server-slot/add"] = { ok: true, slot: { id: "c3f9a02b1", hostId: "h1" }, cell: { id: "c3f9a02b1", hostId: "h1" } };',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen2.5:0.5b"); return ' + ERC_RESULT + '; })()',
     json.dumps({"calls": rsc_add({"hostId": "h1", "engine": "ollama", "model": "qwen2.5:0.5b"}), "toast": "", "asked": [],
                 "reserving": [], "fresh": ["c3f9a02b1"], "snap": [["h1", {"startedAt": 1700000100000}]]}),
     'positive: «+» у модели не спрашивает ничего — строка уже назвала движок и модель; на провод {hostId, engine, '
     'model}; спиннер машины, пока ячейка не на доске; вспышка новой ячейки — по id из ответа контроллера'),
    ('erc_plus_takes_no_port',
     ERC_SETUP + ' st.topology.nodes = [{ id: "h1", servers: [{ cellId: "c22001", port: 22001 }] }]; st.topology.proxies = [{ port: 22002 }];',
     'await (async () => { await rc.reserveEngineCell("h1", "lmstudio", "google/gemma-4-e4b"); return { body: JSON.parse(calls()[0].body), snap: globalThis.__snap }; })()',
     json.dumps({"body": {"hostId": "h1", "engine": "lmstudio", "model": "google/gemma-4-e4b"}, "snap": [["h1", {"startedAt": 1700000100000}]]}),
     'negative: резерв не берёт порта — ни в запросе, ни в метке машины: порт ячейке даёт её скаут при старте (раньше — «следующий свободный по флоту», мимо ячейки 22001 и прокси 22002)'),
    ('erc_one_reserve_at_a_time',
     ERC_SETUP + ' rc._reservingCells.set("h1", { startedAt: 1 });',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen2.5:0.5b"); return ' + ERC_RESULT + '; })()',
     json.dumps({"calls": [], "toast": "", "asked": [], "reserving": [["h1", {"startedAt": 1}]], "fresh": [],
                 "snap": None}),
     'negative: машина уже делает ячейку — второй «+» не делает вторую: ни запроса, ни рендера, прежний спиннер не тронут'),
    ('erc_other_machine_does_not_block',
     ERC_SETUP + ' rc._reservingCells.set("h2", { startedAt: 1 });',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen2.5:0.5b"); return calls().length; })()',
     '1',
     'boundary: резерв на другой машине этой не мешает'),
    ('erc_missing_parts_send_nothing',
     ERC_SETUP,
     'await (async () => { await rc.reserveEngineCell("", "ollama", "m"); await rc.reserveEngineCell("h1", "", "m"); await rc.reserveEngineCell("h1", "ollama", ""); return ' + ERC_RESULT + '; })()',
     json.dumps({"calls": [], "toast": "", "asked": [], "reserving": [], "fresh": [], "snap": None}),
     'negative: без машины, движка или модели — ничего: ячейка в движке резервируется только с моделью'),
    ('erc_refusal_in_its_words',
     ERC_SETUP + ' globalThis.__fetchReply["/api/topology/server-slot/add"] = { __status: 409, error: "Ollama has no model qwen9 on this machine" };',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen9"); return ' + ERC_RESULT + '; })()',
     json.dumps({"calls": rsc_add({"hostId": "h1", "engine": "ollama", "model": "qwen9"}),
                 "toast": "Ollama has no model qwen9 on this machine", "asked": [], "reserving": [], "fresh": [],
                 "snap": [["h1", {"startedAt": 1700000100000}]]}),
     'negative: отказ контроллера (engine_cells.py) — его словами; спиннер снят, вспышки нет'),
    # What a reserve does with the controller's answer (postReserve — the one way
    # in since the Reserve-cell stub left in 1.3.393).
    ('erc_reply_names_the_cell_by_its_id',
     ERC_SETUP + ' globalThis.__fetchReply["/api/topology/server-slot/add"] = { ok: true, cell: { id: "c0a1b2c3d", hostId: "h1" } };',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen2.5:0.5b"); return [...rc._newReservedCells]; })()',
     '["c0a1b2c3d"]',
     'positive: вспыхивает ячейка по id, который ей дал контроллер (cell.id ответа)'),
    ('erc_reply_without_a_cell_flashes_nothing',
     ERC_SETUP + ' globalThis.__fetchReply["/api/topology/server-slot/add"] = { ok: true, slot: { hostId: "h1", port: 22008 } };',
     'await (async () => { await rc.reserveEngineCell("h1", "ollama", "qwen2.5:0.5b"); return { fresh: [...rc._newReservedCells], reserving: [...rc._reservingCells.entries()] }; })()',
     '{"fresh": [], "reserving": []}',
     'negative: ответ без cell.id — вспыхивать нечему: ключ не выдумывается ни из машины и порта (так было: «h1:22001»), ни из порта ответа'),
    ('erc_button_carries_its_line',
     ERC_SETUP,
     'await (async () => { await rc.reserveEngineButton({ dataset: { engineReserve: "h1", engineKind: "lmstudio", engineModel: "google/gemma-4-e4b" } }); return calls(); })()',
     json.dumps(rsc_add({"hostId": "h1", "engine": "lmstudio", "model": "google/gemma-4-e4b"})),
     'positive: кнопка «+» несёт машину, движок и модель — так, как их пишет shelfLineHtml'),
    # ── Apply without a model: said first, nothing asked, nothing sent ──
    ('apply_without_model_says_so_first',
     'let asked = 0; globalThis.__stubReturns["dialogs.appConfirm"] = async () => { asked += 1; return true; };'
     ' globalThis.__asked = () => asked; F({ "tr-MODEL_FILE": { value: "" } });',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), globalThis.__asked(), calls()]; })()',
     json.dumps([en("selectModel"), 0, []], ensure_ascii=False),
     'модель не выбрана (поле модели пустое) — сразу «выберите модель», без вопроса «применить?» и без '
     'запроса (раньше сначала спрашивалось, потом отказывалось)'),
    # ── vLLM without a path: a model picked in the list is not a path on THIS machine ──
    ('apply_vllm_with_a_pick_and_no_path_names_the_pick',
     'globalThis.__withVllm(); st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "" }, "tr-MODEL_FILE": { value: "Omni-AWQ/org/AWQ" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls().map((c) => [c.path, JSON.parse(c.body).config.VLLM_MODEL])]; })()',
     json.dumps([en("saved"), [["/api/topology/server-cell/save-config", "Omni-AWQ/org/AWQ"]]]),
     'defect-history (2026-10-17, 2026-11-03): выбор в списке — это место среди моделей контроллера, на любой машине: путь на самой машине больше не нужен, и Apply не просит его вписать'),
    ('apply_vllm_with_nothing_picked_still_says_select_a_model',
     'globalThis.__withVllm(); F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "" }, "tr-MODEL_FILE": { value: "  " } });',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls()]; })()',
     json.dumps([en("selectModel"), []], ensure_ascii=False),
     'negative: ни выбора, ни пути — по-прежнему «выберите модель»'),
    ('apply_vllm_with_a_typed_path_goes_on',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "/mnt/lib/Omni-AWQ" }, "tr-MODEL_FILE": { value: "Omni-AWQ/org/AWQ" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls().map((c) => c.path)]; })()',
     json.dumps([en("saved"), ["/api/topology/server-cell/save-config"]]),
     'negative: путь вписан — запрос уходит как раньше, выбор в списке ему не мешает'),
    # ── Flash attention and the V cache: the pair llama.cpp stops at is never offered, and never sent ──
    ('new_cell_opens_with_flash_attention_on',
     'F({ "tr-ENABLE_FLASH_ATTN": { checked: false }, "tr-CACHE_TYPE_V": { value: "" }, "tr-CACHE_TYPE_K": { value: "" } }); ' + OPEN_FORM,
     '[globalThis.__fields["tr-ENABLE_FLASH_ATTN"].checked, globalThis.__fields["tr-CACHE_TYPE_K"].value, globalThis.__fields["tr-CACHE_TYPE_V"].value]',
     '[true, "q8_0", "q8_0"]',
     'defect-history (2026-10-14): форма новой ячейки открывалась с кэшем q8_0 и ВЫКЛЮЧЕННЫМ flash attention — '
     'llama.cpp с такой парой не запускается («quantized V cache requires flash_attn…»), ячейка упала 4 раза; теперь он включён'),
    ('new_cell_keeps_the_machines_own_flash_attention',
     'st.setState({ ...st.state, config: { ENABLE_FLASH_ATTN: "0" } }); F({ "tr-ENABLE_FLASH_ATTN": { checked: true } }); ' + OPEN_FORM,
     'globalThis.__fields["tr-ENABLE_FLASH_ATTN"].checked',
     'false',
     'negative: что сказано в настройках машины («0»), остаётся как сказано — умолчание «включён» стоит только там, где сказать было нечего'),
    # ── The window: left empty, it asks for the one the model was trained for ──
    ('new_cell_opens_with_an_empty_window',
     'F({ "tr-CTX_SIZE": { value: "4096" } }); ' + OPEN_FORM,
     'globalThis.__fields["tr-CTX_SIZE"].value',
     '""',
     'defect-history (2026-10-26): новая ячейка открывалась с окном 4096, которого никто не вводил (у контроллера на NAS своего '
     'CTX_SIZE нет), — и у пяти ячеек llama.cpp осталось 4096; теперь поле пустое: старт попросит окно обучения модели'),
    ('new_cell_keeps_the_machines_own_window',
     'st.setState({ ...st.state, config: { CTX_SIZE: "32768" } }); F({ "tr-CTX_SIZE": { value: "" } }); ' + OPEN_FORM,
     'globalThis.__fields["tr-CTX_SIZE"].value',
     '"32768"',
     'negative: окно, сказанное в настройках машины, остаётся как сказано'),
    ('cell_form_says_its_window_field_and_the_models_most',
     'st.setState({ ...st.state, runners: [{ id: "llama-server", modelField: "MODEL_FILE" }, { id: "vllm", roleFields: { context: ["MAX_MODEL_LEN"] }, modelField: "VLLM_MODEL" }],'
     ' models: [{ path: "m/a.gguf", ggufMeta: { contextLength: 131072 } }, { path: "Qwen/Qwen3-8B/BF16", contextLength: 40960 }] });'
     ' F({ "tr-RUNNER": { value: "" }, "tr-MODEL_FILE": { value: "m/a.gguf" }, "tr-VLLM_MODEL": { value: "Qwen/Qwen3-8B/BF16" } });',
     '(() => { const f = rc.CELL_FORM; const a = [f.windowField(), f.modelWindow()]; globalThis.__fields["tr-RUNNER"].value = "vllm";'
     ' const b = [f.windowField(), f.modelWindow()]; globalThis.__fields["tr-VLLM_MODEL"].value = "elsewhere/x"; return [...a, ...b, f.modelWindow()]; })()',
     '["CTX_SIZE",131072,"MAX_MODEL_LEN",40960,0]',
     'форма ячейки говорит окну ячейки поле окна своего раннера и максимум его модели — из заголовка GGUF или конфига '
     'чекпойнта; negative: модели нет в библиотеке — 0, а не выдуманное'),
    # ── Jinja: llama.cpp's own default, and the builder says OFF out loud ──
    ('new_cell_opens_with_jinja_on',
     'F({ "tr-ENABLE_JINJA": { checked: false } }); ' + OPEN_FORM,
     'globalThis.__fields["tr-ENABLE_JINJA"].checked',
     'true',
     'defect-history (2026-10-26): новая ячейка открывалась с выключенным Jinja, сборщик писал --no-jinja, и ячейка gemma-4 из '
     'мастера ответила на первый вопрос 500 «this custom template is not supported, try using --jinja»; теперь включён'),
    ('new_cell_keeps_the_machines_own_jinja',
     'st.setState({ ...st.state, config: { ENABLE_JINJA: "0" } }); F({ "tr-ENABLE_JINJA": { checked: true } }); ' + OPEN_FORM,
     'globalThis.__fields["tr-ENABLE_JINJA"].checked',
     'false',
     'negative: что сказано в настройках машины («0»), остаётся как сказано — «включён» стоит только там, где сказать было нечего'),
    ('apply_refuses_quantized_v_cache_without_flash_attention',
     'globalThis.__withLlama(); let asked = 0; globalThis.__stubReturns["dialogs.appConfirm"] = async () => { asked += 1; return true; };'
     ' globalThis.__asked = () => asked;'
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-ENABLE_FLASH_ATTN": { checked: false }, "tr-CACHE_TYPE_V": { value: "q8_0" } });',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), globalThis.__asked(), calls()]; })()',
     json.dumps([en("kvCacheNeedsFlash", type="q8_0"), 0, []], ensure_ascii=False),
     'сжатый кэш V при выключенном flash attention — отказ сразу, словами с типом и выходом, без вопроса «применить?» и без запроса '
     '(раньше ячейка падала 4 раза, а карточка показывала последнюю строку лога)'),
    ('apply_with_flash_attention_on_goes_on',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-ENABLE_FLASH_ATTN": { checked: true }, "tr-CACHE_TYPE_V": { value: "q8_0" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls().map((c) => c.path)]; })()',
     json.dumps([en("saved"), ["/api/topology/server-cell/save-config"]]),
     'negative: та же пара с включённым flash attention уходит как раньше'),
    ('apply_with_f16_v_cache_and_flash_attention_off_goes_on',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-ENABLE_FLASH_ATTN": { checked: false }, "tr-CACHE_TYPE_V": { value: "f16" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls().map((c) => c.path)]; })()',
     json.dumps([en("saved"), ["/api/topology/server-cell/save-config"]]),
     'negative: flash attention выключен, но кэш V из чисел (f16) — сохраняется: отказ только для сжатого'),
    # ── A cell's Apply only SAVES: a running cell keeps its old settings until it restarts, and the toast says so ──
    ('apply_during_the_start_request',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-MODEL_FILE": {value:"Iris.gguf"} });'
     ' const slot=rc.boardCell("c22013");Object.assign(slot,{phase:"stopped",pid:null});SettingsRun.follow();',
     'await (async()=>{ const result=[];try {rc._pendingCellActions.set("c22013","start");await rc.submitRemoteLlamaStart();'
     ' const read=()=>result.push(SettingsRun.line("c22013"));read();SettingsRun.follow();read();rc._pendingCellActions.delete("c22013");'
     ' slot.phase="warming";SettingsRun.follow();read();slot.phase="running";slot.pid=12;SettingsRun.follow();read();'
     ' slot.pid=18;SettingsRun.follow();read();return result; }finally{rc._pendingCellActions.delete("c22013")} })()',
     json.dumps(["savedAfterRestart"]*4+[""]),
     "#772: a save after Start but before the first report waits for the next launch"),
    ('apply_while_a_restart_ends_the_old_process',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-MODEL_FILE": {value:"Iris.gguf"} });'
     ' const slot=rc.boardCell("c22013"),OLD={phase:"running",pid:11},read=(row)=>{Object.assign(slot,row);SettingsRun.follow();return SettingsRun.line("c22013")};read(OLD);',
     'await (async()=>{ const result=[];try {rc._pendingCellActions.set("c22013","restart");result.push(read(OLD));await rc.submitRemoteLlamaStart();'
     ' for (const row of [OLD,{phase:"stopping"},{phase:"stopped",pid:null},{phase:"loading"}]) result.push(read(row));rc._pendingCellActions.delete("c22013");'
     ' for (const pid of [12,12,13]) result.push(read({phase:"running",pid}));return result; }finally{rc._pendingCellActions.delete("c22013")} })()',
     json.dumps([""] + ["savedAfterRestart"] * 6 + [""]),
     "#787: a save made while a restart ends the old process waits for the launch after the next one: the line outlives that process, and goes with the one after it; negative: no line before the save"),
    ('apply_of_a_stopped_cell_says_saved',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }],'
     ' nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013", port: null, phase: "stopped" }] }] });'
     ' try { rc.fillCellForm("h1", "gpu0", [], "c22013"); } catch (e) {}'
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), SettingsRun.line("c22013"), calls().map((c) => c.path)]; })()',
     json.dumps(["", "saved", ["/api/topology/server-cell/save-config"]]),
     'positive: Apply остановленной ячейки только сохраняет — «Saved.» в полосе настроек, а не сообщением сбоку (#752), один запрос save-config; '
     'запуска нет, и закрывать нечего: экран ушёл (issue #195)'),
    # ── A caller that asked the question already (confirmed): Apply does not ask it again (1.3.638) ──
    ('apply_confirmed_by_its_caller_asks_nothing',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }],'
     ' nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013", port: null, phase: "stopped" }] }] });'
     ' try { rc.fillCellForm("h1", "gpu0", [], "c22013"); } catch (e) {}'
     ' globalThis.__asked = []; globalThis.__stubReturns["dialogs.appConfirm"] = async (text) => { globalThis.__asked.push(text); return false; };'
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { const asked = await rc.submitRemoteLlamaStart(); const before = [asked, globalThis.__asked.length, calls().length];'
     ' const sure = await rc.submitRemoteLlamaStart({ confirmed: true }); return [before, sure, globalThis.__asked.length, calls().map((c) => c.path)]; })()',
     json.dumps([[False, 1, 0], True, 1, ["/api/topology/server-cell/save-config"]]),
     'negative: Apply спрашивает, и «нет» не сохраняет ничего; positive: вызов, уже спросивший сам (confirmed), не спрашивает второй раз и сохраняет'),
    ('apply_over_a_running_process_leaves_the_word_to_the_settings_bar',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }],'
     ' nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013", port: 22013, phase: "running", pid: 41, startedAt: 1000,'
     ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/model.gguf" }, gpuMem: { "0": 18350, "1": 24364 } }] }] }); SettingsRun.follow();'
     ' try { rc.fillCellForm("h1", "gpu0", [], "c22013"); } catch (e) {}'
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-THREADS": { value: "8" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), SettingsRun.line("c22013"), calls().map((c) => c.path)]; })()',
     json.dumps(["", "savedAfterRestart", ["/api/topology/server-cell/save-config"]]),
     'defect-history (2026-10-17, #652): Apply работающей ячейки уходил на «Saved.», будто изменение вступило в силу, потом говорил о прежних настройках '
     'сообщением на 3,2 с. Теперь о них говорит строка в полосе настроек, пока работает тот же процесс (слово владельца 22.12.2026), и второго сообщения '
     'другими словами нет'),
    ('apply_of_a_cell_that_runs_nothing_yet_says_saved',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }],'
     ' nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013", port: 22013, phase: "starting", gpuMem: {} },'
     ' { isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: 22014, phase: "running", gpuMem: { "0": 100 } }] }] });'
     ' try { rc.fillCellForm("h1", "gpu0", [], "c22013"); } catch (e) {}'
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), SettingsRun.line("c22013"), SettingsRun.line("c3f9a02b1")]; })()',
     json.dumps(["", "saved", ""]),
     'negative: другая ячейка той же машины работает, а эта ещё нет — «Saved.»: вопрос о ЭТОЙ ячейке (по её id), не о машине; у соседней нет ни слова: '
     'её никто не сохранял'),
    # ── The compute target follows the fields that decide the cards: a vLLM cell's TENSOR_PARALLEL and ENV pin ──
    # The form's `change` listener is bound once, when the form first opens; it reads the fields by id when it fires.
    ('change_of_tensor_parallel_redraws_the_cards_tile',
     'globalThis.__withVllm(); const form = { addEventListener: (ev, fn) => { if (ev === "change") (globalThis.__trListeners ||= {}).form ||= fn; } };'
     ' const box = { innerHTML: "", querySelectorAll: () => [], querySelector: () => null }; globalThis.__box = box;'
     ' const two = [{ index: 0, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576, memoryFreeMiB: 24000, memoryUsedMiB: 576 },'
     ' { index: 1, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607, memoryFreeMiB: 32000, memoryUsedMiB: 607 }];'
     ' F({ llamaRemoteEditForm: form, "tr-computeTarget": box, "tr-RUNNER": { value: "vllm" }, "tr-TENSOR_PARALLEL": { value: "1" }, "tr-ENV": { value: "" } });'
     ' try { rc.fillCellForm("h1", "gpu0", two, ""); } catch (e) {}'   # the machine's cards: memory.js reads them from THIS module instance
     ' try { (await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href + "?tp-tile")).fillCellForm("h1", "gpu0", two, ""); } catch (e) {}'
     ' globalThis.__fields = { ...globalThis.__fields, "tr-computeTarget": box, "tr-RUNNER": { value: "vllm" }, "tr-TENSOR_PARALLEL": { value: "1" }, "tr-ENV": { value: "" } };',
     '(() => { const main = () => (globalThis.__box.innerHTML.match(/data-compute="gpu"[^>]*>[\\s\\S]*?compute-card-main">([^<]*)</) || [])[1] ?? null;'
     ' const fire = (id, value) => { globalThis.__fields["tr-" + id] = { value }; globalThis.__box.innerHTML = ""; globalThis.__trListeners.form({ target: { id: "tr-" + id } }); return main(); };'
     ' return [fire("TENSOR_PARALLEL", "2"), fire("TENSOR_PARALLEL", "1"), fire("ENV", "CUDA_VISIBLE_DEVICES=1"), fire("CTX_SIZE", "4096")]; })()',
     json.dumps(["2/2 · 55.8 GB", "1/2 · 24.0 GB", "1/2 · 31.8 GB", None]),
     'defect-history (2026-10-17): у vLLM плитка GPU называла одну карту, что бы ни стояло в TENSOR_PARALLEL; теперь перерисовывается при смене TENSOR_PARALLEL и ENV (пин карты) — '
     'и только при них: negative: чужое поле (CTX_SIZE) плитку не трогает; доля карты — по строке vLLM из реестра (#417)'),
    ('apply_for_another_runner_ignores_the_llama_fields',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "org/m" }, "tr-ENABLE_FLASH_ATTN": { checked: false }, "tr-CACHE_TYPE_V": { value: "q8_0" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.submitRemoteLlamaStart(); return [toastText(), calls().map((c) => c.path)]; })()',
     json.dumps([en("saved"), ["/api/topology/server-cell/save-config"]]),
     'negative: у vLLM поля формы llama.cpp скрыты и ничего не значат — «сжатый кэш V без flash attention» его сохранение не останавливает'),
    # ── Speculation switched on: the type the draft is for, as a model pick writes it ──
    # The switch is bound once, when the form opens first; its handler reads the
    # fields by id when it fires, so the pin keeps the handler it caught.
    ('spec_switch_names_the_draft_type',
     'const sw = { checked: false, closest: () => null,'
     ' addEventListener: (ev, fn) => { if (ev === "change") (globalThis.__trListeners ||= {}).spec ||= fn; } };'
     ' globalThis.__sw = sw; F({ "tr-SPEC_ENABLED": sw });'
     ' try { (await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href + "?spec-switch")).fillCellForm("h1", "gpu0", [], ""); } catch (e) {}',
     '(() => { const sw = globalThis.__sw; const fire = (draft, advice) => {'
     ' globalThis.__withLlama(); st.setState({ ...st.state, models: [{ path: "m/model.gguf", advice }] });'
     ' F({ "tr-SPEC_ENABLED": sw, "tr-SPEC_TYPE": { value: "stale" }, "tr-SPEC_DRAFT_MODEL_FILE": { value: draft }, "tr-MODEL_FILE": { value: "m/model.gguf" } });'
     ' sw.checked = true; globalThis.__trListeners.spec({ target: sw }); const on = globalThis.__fields["tr-SPEC_TYPE"].value;'
     ' sw.checked = false; globalThis.__trListeners.spec({ target: sw }); return [on, globalThis.__fields["tr-SPEC_TYPE"].value]; };'
     ' return [fire("m/dflash-x.gguf", [["--spec-type", "draft-mtp"]]), fire("g/mtp/head.gguf", []), fire("", [["--spec-type", "draft-eagle3"]]), fire("", [])]; })()',
     json.dumps([["draft-dflash", "none"], ["draft-mtp", "none"], ["draft-mtp", "none"], ["draft-mtp", "none"]]),
     'включённая спекуляция пишет тип черновика, как выбор модели, в поле роли draft-type: DFlash остаётся DFlash (раньше — тип '
     'семейства draft-mtp поверх него), голова из папки mtp/ — draft-mtp; без файла — draft-mtp: совет модели --spec-type '
     'переключатель не пишет, он идёт в алиас по флагу (#651); выключенная — none, слово сборщика для «нет» (2026-11-07; было пусто)'),
    # Switched off, the start loads no draft: the builder's rule (cell-plan.js CellDraft) over the form as the switch left it.
    # Until 2026-11-07 off wrote an empty type and kept the file, and the builder launches a file with no type by its own.
    ('spec_switch_off_loads_no_draft',
     'const sw = { type: "checkbox", checked: true, closest: () => null,'
     ' addEventListener: (ev, fn) => { if (ev === "change") (globalThis.__trListeners ||= {}).spec ||= fn; } };'
     ' F({ "tr-SPEC_ENABLED": sw });'
     ' try { (await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href + "?spec-switch")).fillCellForm("h1", "gpu0", [], ""); } catch (e) {}'
     ' globalThis.__P = await import(pathToFileURL(process.env.JS_ROOT + "/cell-plan.js").href);'
     ' globalThis.__FM = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);',
     '(() => { const P = globalThis.__P; const file = "Qwen3.8-27B-GGUF/unsloth/default/mtp-Qwen3.8-27B-Q4_0.gguf";'
     ' globalThis.__withLlama(); st.setState({ ...st.state, models: [{ path: "m/model.gguf" }] });'
     ' const sw = { type: "checkbox", checked: true, closest: () => null,'
     '   dispatchEvent: (ev) => { if (ev.type === "change") globalThis.__trListeners.spec({ target: sw }); } };'
     ' F({ "tr-SPEC_ENABLED": sw, "tr-SPEC_TYPE": { value: "draft-mtp" }, "tr-SPEC_DRAFT_MODEL_FILE": { value: file }, "tr-MODEL_FILE": { value: "m/model.gguf" } });'
     ' const f = () => globalThis.__fields; const rule = () => P.CellDraft.start(P.CellFields.ofConfig({ SPEC_TYPE: f()["tr-SPEC_TYPE"].value,'
     '   SPEC_DRAFT_MODEL_FILE: f()["tr-SPEC_DRAFT_MODEL_FILE"].value }));'
     ' sw.checked = false; globalThis.__trListeners.spec({ target: sw }); const off = rule();'
     # What the form's Apply sends (readConfigForm): the config the controller saves and builds the start's command from.
     ' const sent = globalThis.__FM.readConfigForm("tr-");'
     ' const offWords = [f()["tr-SPEC_TYPE"].value, f()["tr-SPEC_DRAFT_MODEL_FILE"].value === file, off.loads, off.spec,'
     '   sent.SPEC_TYPE, sent.SPEC_DRAFT_MODEL_FILE === file];'
     ' sw.checked = true; globalThis.__trListeners.spec({ target: sw }); const on = rule();'
     ' const onWords = [f()["tr-SPEC_TYPE"].value, on.loads, on.spec];'
     # The tab's write goes through CellForm.set, which fires the switch's own change.
     ' rc.CELL_FORM.set("SPEC_ENABLED", "0"); const wiz = [sw.checked, f()["tr-SPEC_TYPE"].value, rule().loads];'
     ' rc.CELL_FORM.set("SPEC_ENABLED", "1"); wiz.push(f()["tr-SPEC_TYPE"].value, rule().loads);'
     ' return [offWords, onWords, wiz, P.CellDraft.OFF]; })()',
     json.dumps([["none", True, False, None, "none", True], ["draft-mtp", True, "draft-mtp"], [False, "none", False, "draft-mtp", True], "none"]),
     'positive (дефект 2026-11-07): выключенная спекуляция пишет none, файл черновика остаётся в поле, а старт по правилу сборщика его '
     'не грузит и типа не говорит; включённая снова — тип самого файла, файл грузится; так же — запись вкладки '
     '(CellForm.set); negative: «выключено» больше не пустой тип, при котором сборщик грузил названный файл'),
    # Issue #122: an empty value written into the form is no value. A set taken from an assembly carried "" for switches the engine
    # decided; CellForm.set wrote each as an unticked box and fired its change, which marks an optional toggle stated, and the config read
    # back "0" for every one — Power on the set started another assembly, with thinking, the prompt cache and mmap off.
    ('cell_form_set_of_no_value_states_nothing',
     ' globalThis.__FM = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);',
     '(() => { const seen = []; const box = (id, checked) => ({ type: "checkbox", checked, closest: () => null,'
     '   dispatchEvent: (ev) => { seen.push([id, ev.type]); if (ev.type === "change" && cst.optionalToggleFields.includes(id)) cst.dirtyOptionalToggles.add(id); return true; } });'
     ' F({ "tr-ENABLE_THINKING": box("ENABLE_THINKING", false), "tr-CPU_STRICT": box("CPU_STRICT", true), "tr-ENABLE_MLOCK": box("ENABLE_MLOCK", true),'
     '     "tr-CACHE_PROMPT": box("CACHE_PROMPT", true) });'
     ' cst.dirtyOptionalToggles.clear(); cst.dirtyOptionalToggles.add("ENABLE_THINKING"); cst.dirtyOptionalToggles.add("CPU_STRICT");'
     ' const f = () => globalThis.__fields;'
     ' const wrote = [rc.CELL_FORM.set("ENABLE_THINKING", ""), rc.CELL_FORM.set("CPU_STRICT", " "), rc.CELL_FORM.set("ENABLE_MLOCK", ""), rc.CELL_FORM.set("CACHE_PROMPT", "0")];'
     ' const read = globalThis.__FM.readConfigForm("tr-");'
     ' const out = { wrote, boxes: [f()["tr-ENABLE_THINKING"].checked, f()["tr-CPU_STRICT"].checked, f()["tr-ENABLE_MLOCK"].checked, f()["tr-CACHE_PROMPT"].checked],'
     '   marked: [...cst.dirtyOptionalToggles].sort(), seen, read: [read.ENABLE_THINKING ?? null, read.CPU_STRICT ?? null, read.ENABLE_MLOCK, read.CACHE_PROMPT] };'
     ' cst.dirtyOptionalToggles.clear(); return out; })()',
     json.dumps({"wrote": [True, True, True, True], "boxes": [True, False, True, False], "marked": ["CACHE_PROMPT"],
                 "seen": [["ENABLE_THINKING", "input"], ["CPU_STRICT", "input"], ["CACHE_PROMPT", "input"], ["CACHE_PROMPT", "change"]],
                 "read": [None, None, "1", "0"]}),
     'issue #122: пустое значение в форму — не значение: необязательный тумблер снят с пометки, нарисован умолчанием (размышление вкл, cpu-strict выкл), '
     'перерисован без change и читается без ключа (с #667 — ключа нет, не ""): решает движок; тумблер, который форма говорит сама (ENABLE_MLOCK), остаётся как форма решила, событий нет; '
     'negative: «0» — значение: тумблер выключен, помечен через change и читается "0"'),
    # Note 18165: the build settings' trial asks the save's basis on the config «Взять» leaves. The form says that config before the pick
    # (CellForm.readAs) by the fields the runner's choice writes (llama-edit.js runnerChoiceWrites): what it says is what `read` gives after
    # the pick; a choice whose fields it cannot say before — a package's start mounts its own, a choice of Strata fills its model's helpers —
    # it does not say. The pin gives the form back its engine ID: pins run in both orders.
    ('cell_form_says_before_a_pick_the_config_the_pick_leaves',
     ' const rows = JSON.parse((await import("node:fs")).readFileSync(process.env.JS_ROOT + "/../../contract/controller.json", "utf8")).runners;'
     # An engine added by link starts by its own line: its fields are the package's (#398), not the form's.
     ' const byLink = { id: "linked-x", start: { fields: ["LINKED_LEVEL"] } };'
     ' st.setState({ ...st.state, runners: [...rows.filter((row) => ["llama-server", "prism", "vllm", "strata", "whisper"].includes(row.id)), byLink] });',
     '(() => { const f = rc.CELL_FORM; const kept = { ...f.engine }; const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);'
     ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-CTX_SIZE": { value: "8192" },'
     '     "tr-CACHE_TYPE_K": { value: "q8_0" }, "tr-VLLM_MODEL": { value: "org/m" }, "tr-MAX_MODEL_LEN": { value: "4096" },'
     '     "tr-WHISPER_MODEL": { value: "small" } });'
     ' const own = same(f.readAs("llama-server"), f.read());'
     ' const toPrism = f.readAs("prism"); f.pick("E9", "prism"); const prism = [toPrism?.RUNNER, toPrism?.CTX_SIZE, same(toPrism, f.read())];'
     ' const toVllm = f.readAs("vllm"); f.pick("E2", "vllm"); const vllm = [toVllm?.RUNNER, toVllm?.MAX_MODEL_LEN, same(toVllm, f.read())];'
     ' const toWhisper = f.readAs("whisper"); f.pick("E7", "whisper"); const whisper = [globalThis.__fields["tr-MODEL_FILE"].value, toWhisper?.MODEL_FILE, same(toWhisper, f.read())];'
     ' f.pick("E1", "llama-server");'
     ' const unsaid = [f.readAs("linked-x"), f.readAs("strata"), f.readAs("")];'
     ' f.engine = kept; return { own, prism, vllm, whisper, unsaid }; })()',
     json.dumps({"own": True, "prism": ["prism", "8192", True], "vllm": ["vllm", "4096", True],
                 "whisper": ["faster-whisper-small/Systran/default", "", True], "unsaid": [None, None, None]}),
     'заметка 18165: форма до выбора раннера говорит конфиг, который оставит выбор (CellForm.readAs): свой раннер — свой конфиг; '
     'PrismML, vLLM и Whisper — тот же конфиг, что форма читает после pick, у Whisper и общий выбор модели, нацеленный его таблицей; '
     'negative: движок по ссылке со своей строкой ставит при выборе свои поля, выбор Strata заполняет помощников модели — такой конфиг '
     'до выбора не сказать, и форма его не говорит'),
    ('cell_form_says_which_fields_can_say_no_value', '',
     '(() => { const box = (checked) => ({ type: "checkbox", checked, closest: () => null, dispatchEvent: () => true });'
     ' F({ "tr-ENABLE_MLOCK": box(true), "tr-ENABLE_FLASH_ATTN": box(true), "tr-CACHE_PROMPT": box(true), "tr-CTX_SIZE": { value: "8192" } });'
     ' return ["ENABLE_MLOCK", "ENABLE_FLASH_ATTN", "CACHE_PROMPT", "CTX_SIZE", "NOPE"].map((field) => rc.CELL_FORM.unsettable(field)); })()',
     json.dumps([False, True, True, True, False]),
     '#650: «не задано» вкладка «Настройки» предлагает только там, где форма может его записать: необязательный тумблер и поле ввода — да; '
     'тумблер, который форма говорит сама (ENABLE_MLOCK), читается «1» или «0» при любой записи — нет; negative: поля, которого у формы нет, — нет. '
     '#667: flash attention — необязательный тумблер, как jinja, пакетная обработка, веб-интерфейс и вынос проектора: «не задано» ему можно записать'),
    # ── A start that is already under way: a notice that names the machine, not an error ──
    # The form's own fields are set after it opens: opening it needs the whole page.
    ('new_cell_save_makes_it_and_holds_its_id',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;'
     ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { ok: true, hostId: "h1", cellId: "c3f9a02b1" };',
     'await (async () => { const f = rc.CELL_FORM; const before = [f.holds(rc.CellForm.newKey("h1")), f.cellId()];'
     ' const first = await f.save({ confirmed: true }); const after = [f.holds("c3f9a02b1"), f.holds(rc.CellForm.newKey("h1")), f.cellId(), [...rc._newReservedCells]];'
     ' const second = await f.save({ confirmed: true });'
     ' const sent = calls().map((c) => { const b = JSON.parse(c.body); return [c.path, b.cellId ?? null, b.hostId ?? null, "port" in b, "PORT" in b.config]; });'
     ' return { before, first, after, second, sent, toast: toastText() }; })()',
     json.dumps({"before": [True, ""], "first": True, "after": [True, False, "c3f9a02b1", ["c3f9a02b1"]], "second": True,
                 "sent": [["/api/topology/server-cell/save-config", None, "h1", False, False],
                          ["/api/topology/server-cell/save-config", "c3f9a02b1", None, False, False]], "toast": en("saved")}),
     'новая ячейка (ещё не сделана): Apply сохраняет её по машине — без cellId и без порта, — контроллер делает ячейку и называет её '
     'id; форма держит её с этих пор по id, и второй Apply сохраняет ту же ячейку, а не делает вторую; вспышка — по id; negative: в конфиге нет PORT'),
    ('new_cell_save_refused_stays_new',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
     ' F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;'
     ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { __status: 500, error: "disk full" };',
     'await (async () => { const f = rc.CELL_FORM; const said = await f.save({ confirmed: true }); return [said, f.cellId(), f.holds(rc.CellForm.newKey("h1")), [...rc._newReservedCells], toastText()]; })()',
     json.dumps([False, "", True, [], "disk full"]),
     'negative: отказ контроллера — ячейка не сделана: форма держит её как новую, id не выдуман, вспышки нет, отказ сказан'),
    ('save_kept_but_not_on_the_machine',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-MODEL_FILE": { value: "m/model.gguf" } });'
     ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = {ok:true,autostart:{ok:false,error:"no reply"}};',
     'await (async () => [await rc.CELL_FORM.save({ confirmed: true }), toastText()])()',
     json.dumps([True, "⟦warn⟧ Saved. The machine did not confirm the new autostart settings. no reply"]),
     "#772: a save stays successful but warns when the machine did not confirm the autostart update"),
    ('apply_sends_no_port_even_with_a_port_input_on_the_page',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-PORT": { value: "22013" }, "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { await rc.CELL_FORM.save({ confirmed: true }); const b = JSON.parse(calls()[0].body); return [calls()[0].path, Object.keys(b).sort(), b.cellId, "PORT" in b.config]; })()',
     json.dumps(["/api/topology/server-cell/save-config", ["cacheModels", "cellId", "config"], "c22013", False]),
     'negative: сохранённая ячейка уходит по id — {cellId, config, cacheModels}, без hostId и port, а в конфиге нет PORT, даже если на странице осталось поле порта'),
    # ── The form's title: which cell it sets up, not which engine ──
    ('title_existing_cell', '', 'rc.cellFormTitle("h1 · gpu0", "Qwen3-8B", true)',
     json.dumps(en("remoteCellTitle", cell="Qwen3-8B", host="h1 · gpu0"), ensure_ascii=False),
     'defect-history: форма настроенной ячейки называет её саму — по модели, как доска, — и машину; было «Add llama server» у любой '
     'ячейки, у настроенной Strata тоже (живая проверка 2026-10-13); порта в заголовке нет'),
    ('title_new_cell', '', 'rc.cellFormTitle("h1", "", false)',
     json.dumps(en("remoteNewCellTitle", host="h1")),
     'новая ячейка («＋ Add model»): «настройки новой ячейки» — без порта, которого у неё нет'),
    ('title_unconfigured_is_a_new_cells', '', '[rc.cellFormTitle("h1", "c22011", false), rc.cellFormTitle("h1", "", true)]',
     json.dumps([en("remoteNewCellTitle", host="h1")] * 2),
     'negative: сохранённая, но не настроенная ячейка (резерв) — заголовок новой, её id не показывается; без имени — тоже, а не пустые кавычки'),
    ('title_names_every_card', '',
     '[rc.cellFormMachine("h1", [{ name: "NVIDIA GeForce RTX 3090" }, { name: "NVIDIA GeForce RTX 5090" }], "NVIDIA GeForce RTX 3090"),'
     ' rc.cellFormMachine("h1", [{ name: "NVIDIA GeForce RTX 5090" }, { name: "NVIDIA GeForce RTX 5090" }], ""),'
     ' rc.cellFormMachine("h1", [{ name: "NVIDIA GeForce RTX 5090" }], ""), rc.cellFormMachine("h1", [], "gpu0"), rc.cellFormMachine("h1", null, "")]',
     '["h1 · RTX 3090 + RTX 5090","h1 · 2 × RTX 5090","h1 · NVIDIA GeForce RTX 5090","h1 · gpu0","h1"]',
     'defect-history (2026-10-17): форма машины с 3090 и 5090 называла её «NVIDIA GeForce RTX 3090» — именем первой карты; теперь называет обе: '
     '«RTX 3090 + RTX 5090», две одинаковые — «2 × …»; negative: машина с одной картой — её имя, как было; карт нет — имя из запроса, а нет и его — одно имя машины'),
    ('title_on_open_names_both_cards',
     'globalThis.__title = () => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [] }] });'
     ' F({ llamaRemoteEditTitle: { textContent: "" } });'
     ' try { rc.fillCellForm("h1", "NVIDIA GeForce RTX 3090", [{ index: 0, name: "NVIDIA GeForce RTX 3090" }, { index: 1, name: "NVIDIA GeForce RTX 5090" }], ""); } catch (e) {}'
     ' const v = globalThis.__fields.llamaRemoteEditTitle.textContent; try { rc.fillCellForm("h1", "gpu0", [], ""); } catch (e) {} return v; };',
     '__title()',
     json.dumps(en("remoteNewCellTitle", host="h1 · RTX 3090 + RTX 5090")),
     'форма открывается с заголовком, который называет обе карты машины, а не карту из первого аргумента'),
    ('title_on_open',
     'globalThis.__title = (slot, id) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: slot ? [slot] : [] }] });'
     ' F({ llamaRemoteEditTitle: { textContent: "" } });'
     ' try { rc.fillCellForm("h1", "gpu0", [], id); } catch (e) {}'
     ' const v = globalThis.__fields.llamaRemoteEditTitle.textContent; try { rc.fillCellForm("h1", "gpu0", [], ""); } catch (e) {} return v; };',
     '[__title({ isSlot: true, clientId: "h1", cellId: "c22009", port: 22009, phase: "running", model: "Qwen3-8B", slotConfig: { RUNNER: "strata", MODEL_FILE: "m.gguf" } }, "c22009"),'
     ' __title({ isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: null, model: "", slotConfig: { RUNNER: "custom", COMMAND: "run.sh" } }, "c3f9a02b1"),'
     ' __title(null, "")]',
     json.dumps([en("remoteCellTitle", cell="Qwen3-8B", host="h1 · gpu0"), en("remoteCellTitle", cell="c3f9a02b1", host="h1 · gpu0"),
                 en("remoteNewCellTitle", host="h1 · gpu0")], ensure_ascii=False),
     'форма открывается с заголовком своей ячейки: у настроенной — её модель, у ячейки без модели в имени — её id; у новой — «настройки новой '
     'ячейки»; negative: порт работающей ячейки (22009) в заголовок не попадает'),
    # ── the model-cache panel: its words are the page's, the status line is not the note ──
    ('purge_result_is_said_in_the_pages_words_on_the_status_line',
     CACHE_PANEL + OPEN_FORM + ' globalThis.__fetchReply["/api/topology/client-llama/purge-cache"] = { ok: true, result: { removed: 3, freedBytes: 12340000000 } };',
     'await (async () => { await rc.purgeRemoteModelCache(); return { status: __panel.status.innerHTML, note: __panel.note.textContent, toast: toastText(), '
     'sent: calls().filter((c) => c.path.includes("purge-cache")).map((c) => c.body) }; })()',
     json.dumps({"status": PURGED, "note": "kept", "toast": PURGED, "sent": ['{"hostId":"h1"}']}, ensure_ascii=False),
     'positive: after a purge the status line (not the note) says the result in the page\'s words — no «file(s)» and «GB freed» written in the code'),
    ('purge_window_and_answer_name_what_stays',
     purge_pin({"keep": 1, "keepsLastCopies": True}, {"removed": 2, "freedBytes": 8_000_000_000, "kept": STAYED})
     + ' globalThis.__fetchReply["/api/topology/client-llama/list-cache?hostId=h1"] = { ok: true, models: [{ path: "a/c.gguf", sizeBytes: 4000000000 }, { path: "b/d.gguf", sizeBytes: 2500000000 }] };',
     'await (async () => { await rc.purgeRemoteModelCache(); return { asked: globalThis.__asked, status: __panel.status.innerHTML, toast: toastText(), '
     'list: ["c.gguf", "d.gguf", "6.50"].map((said) => __panel.list.innerHTML.includes(said)), marked: [...rc.CELL_FORM.cachedModels], purging: rc.CELL_FORM.purging }; })()',
     json.dumps({"asked": [en("topologyPurgeCacheConfirm", host="h1", last=en("modelLastCopiesStay"))],
                 "status": "⟦done⟧ " + en("topologyPurgeCacheDone") + ": " + en("topologyPurgeCacheResult", n=2, gb="8.00") + ". "
                 + en("modelCopiesStayed", why=en("modelCopiesNone", models="c-Q4 (4.00\u00a0GB)") + " " + en("modelCopiesUnknown", models="d-Q4 (2.50\u00a0GB)")),
                 "toast": "⟦done⟧ " + en("topologyPurgeCacheDone") + ": " + en("topologyPurgeCacheResult", n=2, gb="8.00") + ". "
                 + en("modelCopiesStayed", why=en("modelCopiesNone", models="c-Q4 (4.00\u00a0GB)") + " " + en("modelCopiesUnknown", models="d-Q4 (2.50\u00a0GB)")),
                 "list": [True, True, True], "marked": ["a/c.gguf", "b/d.gguf"], "purging": False}, ensure_ascii=False),
     'positive: the window says what becomes of the copies the library lacks; the answer names them by the reason; the list is read again and holds them — it was drawn '
     'as empty whatever stayed'),
    ('purge_window_over_a_scout_of_before_promises_nothing',
     purge_pin({"keep": 1}, {"removed": 3, "freedBytes": 12_340_000_000}),
     'await (async () => { await rc.purgeRemoteModelCache(); return { asked: globalThis.__asked, status: __panel.status.innerHTML, empty: __panel.list.innerHTML.includes(' + json.dumps(en("cacheEmpty")) + ') }; })()',
     json.dumps({"asked": [en("topologyPurgeCacheConfirm", host="h1", last=en("modelLastCopiesGo"))], "status": PURGED, "empty": True}, ensure_ascii=False),
     'negative: a scout that does not say that it keeps the last copies — the window says that it deletes them too; and the list is empty because the scout said so'),
    ('purge_answer_that_comes_late_is_not_written_over_another_machine',
     purge_pin({"keep": 1, "keepsLastCopies": True}, {"removed": 1, "freedBytes": 1_000_000_000, "kept": STAYED})
     + ' const answer = globalThis.__fetchReply["/api/topology/client-llama/purge-cache"];'
     ' globalThis.__fetchReply["/api/topology/client-llama/purge-cache"] = () => { rc.CELL_FORM.held.hostId = "h2"; __panel.status.innerHTML = "of h2"; __panel.list.innerHTML = "list of h2"; return answer; };',
     'await (async () => { await rc.purgeRemoteModelCache(); return { status: __panel.status.innerHTML, list: __panel.list.innerHTML, said: toastText().includes("c-Q4"), purging: rc.CELL_FORM.purging, '
     'lists: calls().filter((c) => c.path.includes("list-cache") && c.path.endsWith("h2")).length }; })()',
     json.dumps({"status": "of h2", "list": "list of h2", "said": True, "purging": False, "lists": 0}, ensure_ascii=False),
     'negative: the library is asked first, and by the answer the form may hold a cell of another machine — its panel is left alone, the toast says it'),
    ('a_list_the_scout_did_not_give_is_no_empty_cache',
     purge_pin({"keep": 1, "keepsLastCopies": True}, {"removed": 0, "freedBytes": 0, "kept": STAYED})
     + ' globalThis.__fetchReply["/api/topology/client-llama/list-cache?hostId=h1"] = { ok: false, hostId: "h1", error: "h1 unreachable", models: [] };',
     'await (async () => { await rc.purgeRemoteModelCache(); return __panel.list.innerHTML; })()',
     json.dumps(""),
     'negative: the scout could not say what it holds — the panel is left empty, and does not say that the cache is'),
    ('cached_models_of_another_machine_are_not_drawn',
     CACHE_PANEL + 'globalThis.__fetchReply["/api/topology/client-llama/list-cache?hostId=h1"] = () => { rc.CELL_FORM.held.hostId = "h2"; __panel.list.innerHTML = "list of h2"; '
     'return { ok: true, models: [{ path: "a/x.gguf", sizeBytes: 1000000000 }] }; }; ' + OPEN_FORM,
     'await (async () => { const { setTimeout: wait } = await import("node:timers/promises"); await wait(60); return [__panel.list.innerHTML, rc.CELL_FORM.cachedModels.size]; })()',
     json.dumps(["list of h2", 0]),
     'negative: the list of a machine the form has left is neither drawn nor marked in the form that holds another'),
    ('purge_status_is_cleared_when_the_form_opens',
     CACHE_PANEL + '__panel.status.textContent = "an earlier purge"; ' + OPEN_FORM,
     '__panel.status.textContent',
     json.dumps(""),
     'positive: the result of an earlier purge belongs to the host it ran on: the form that opens next does not show it'),
    ('cache_total_line_is_said_in_the_pages_words',
     CACHE_PANEL + 'globalThis.__fetchReply["/api/topology/client-llama/list-cache?hostId=h1"] = { ok: true, models: [{ path: "a/x.gguf", sizeBytes: 1000000000 }, { path: "b/y.gguf", sizeBytes: 2500000000 }] }; ' + OPEN_FORM,
     'await (async () => { const { setTimeout: wait } = await import("node:timers/promises"); await wait(60); return __panel.list.innerHTML.includes(' + json.dumps(en("cacheTotal", n=2, gb="3.50")) + '); })()',
     json.dumps(True),
     'positive: the cache list\'s total line is the page\'s own words with the count and the size filled in'),
    ('purge_result_is_said_in_russian_on_a_russian_page',
     CACHE_PANEL + OPEN_FORM + ' globalThis.__fetchReply["/api/topology/client-llama/purge-cache"] = { ok: true, result: { removed: 3, freedBytes: 12340000000 } };',
     'await (async () => { ' + IN_RUSSIAN.replace("{BODY}", '(await rc.purgeRemoteModelCache(), { status: __panel.status.innerHTML, toast: toastText() })') + ' })()',
     json.dumps({"status": PURGED_RU, "toast": PURGED_RU}, ensure_ascii=False),
     'positive: on a Russian page the result of a purge is said in Russian — the words of the result are a key of the table, '
     'not English written in the code'),
    ('purge_refusal_has_no_english_error_prefix',
     CACHE_PANEL + OPEN_FORM + ' globalThis.__fetchReply["/api/topology/client-llama/purge-cache"] = '
     '{ __status: 409, key: "modelFolderKeepsCopies", params: { none: "c-Q4" }, error: "the folder stays" };',
     'await (async () => { ' + IN_RUSSIAN.replace("{BODY}", '(await rc.purgeRemoteModelCache(), [__panel.status.innerHTML, toastText()])') + ' })()',
     json.dumps(["⟦warn⟧ " + REFUSED_RU, REFUSED_RU], ensure_ascii=False),
     'both lines show the translated refusal and the model name without the JavaScript error type'),
    ('cache_total_line_is_said_in_russian_on_a_russian_page',
     CACHE_PANEL + 'globalThis.__fetchReply["/api/topology/client-llama/list-cache?hostId=h1"] = { ok: true, models: [{ path: "a/x.gguf", sizeBytes: 1000000000 }, { path: "b/y.gguf", sizeBytes: 2500000000 }] }; ',
     'await (async () => { ' + IN_RUSSIAN.replace("{BODY}", '(' + OPEN_FORM.replace("try {", "(() => { try {").replace("catch (e) {}", "catch (e) {} })()") + ', await (await import("node:timers/promises")).setTimeout(60), __panel.list.innerHTML.includes(' + json.dumps(ru("cacheTotal", n=2, gb="3.50"), ensure_ascii=False) + '))') + ' })()',
     json.dumps(True),
     'positive: on a Russian page the total under the list of cached files is said in Russian'),
    # The 🌐 of a cell that serves its own page (cell-page.js, 1.3.613) is a link: the browser follows it in this tab.
    # ── The cell form for the cell window (cell-settings.js): one form, heard when filled, saved and closed ──
    ('cellform_holds_the_cell_it_was_filled_for',
     KEPT_CELLS,
     '(() => { const f = rc.CELL_FORM; const filled = f.fill("c22013"); const a = [filled, f.holds("c22013"), f.holds("c3f9a02b1"), f.holds("h1"), f.holds(""), f.key()];'
     ' f.fill(rc.CellForm.newKey("h1")); const b = [f.holds(rc.CellForm.newKey("h1")), f.holds("c22013"), f.cellId()];'
     ' const stray = f.fill("c-gone"); return [...a, ...b, stray, f.key()]; })()',
     json.dumps([True, True, False, False, False, "c22013", True, False, "", False, "new:h1"]),
     "the form holds the cell it was filled for, by its id; a cell not made yet is held under its machine's new key; negative: "
     "another cell, the machine's id and an empty key are not held, and a key of no cell the board shows fills nothing — the form keeps what it held"),
    # What the machine reported is the FORM's state, not the module's: memory.js and form.js read the cards and the RAM of the
    # cell it holds now. Before (2026-11-19) they were module variables, so a figure of one cell could outlive the form that
    # read it and be answered for another — the defect the object was made for (patterns №5).
    ('cellform_holds_the_machine_of_the_cell_it_was_filled_for',
     'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21",'
     ' gpus: [{ index: 0, name: "Card A", memoryTotalMiB: 24576, memoryFreeMiB: 24000, memoryUsedMiB: 576 },'
     ' { index: 1, name: "Card B", memoryTotalMiB: 32768, memoryFreeMiB: 32000, memoryUsedMiB: 768 }], cpu: { ram: { totalGb: 64, usedGb: 8 } } },'
     ' { id: "h2", name: "box-b", ip: "192.0.2.22", gpus: [] }],'
     ' nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013", port: null, phase: "stopped", slotConfig: {} },'
     ' { isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: null, phase: "stopped", slotConfig: {} }] }] });'
     ' F({ cellEditor: { dataset: {}, querySelector: () => null } });',
     'await (async () => { const mm = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);'
     ' const f = rc.CELL_FORM; f.fill("c22013");'
     ' const a = [rc.formMachine("tr-"), mm.computeTargetGpus("tr-").length, mm.computeTargetRamGb("tr-")];'
     ' f.fill(rc.CellForm.newKey("h2"));'
     ' const b = [rc.formMachine("tr-"), mm.computeTargetGpus("tr-").length, mm.computeTargetRamGb("tr-"), mm.computeTargetCpu("tr-")];'
     ' return [a, b, f.held.gpus.length, f.held.cpu]; })()',
     json.dumps([["h1", 2, 56], ["h2", 0, 0, {}], 0, {}]),
     "the cards and the RAM the form's readers answer with are those of the machine of the cell it was filled for: h1 says two cards and 64 GB "
     "less 8 used, and once the form is filled for a cell of h2, which reported nothing, it answers none and 0 — nothing of h1 is left in it"),
    # The editor is one node and several hosts (#196: the seam the cell window's Settings tab will use in
    # #197). A copy of it would be two live editors of one cell — two sets of `tr-` ids, and `wired` wires
    # only the first it meets — so a host takes the node from the host before it, and the node comes with
    # the listeners it was given.
    ('cellform_mount_holds_the_editor_in_one_host_at_a_time',
     'const host = (id) => ({ id, child: null, appendChild(n) { if (this.child === n) return;'
     ' const old = n.parentElement; if (old && old.child === n) old.child = null; this.child = n; n.parentElement = this;'
     " n.moves = (n.moves || 0) + 1; } });"
     ' const node = { id: "cellEditor", parentElement: null };'
     ' F({ cellEditor: node, cellEditorHome: host("cellEditorHome"), "cell-settings-host": host("cell-settings-host") });',
     '(() => { const f = rc.CELL_FORM; const refused = [f.mount("no-such-host"), f.hostId()];'
     ' f.mount("cellEditorHome"); const once = [f.hostId(), node.moves, node.parentElement.id];'
     ' f.mount("cellEditorHome"); const twice = [f.hostId(), node.moves];'
     ' f.mount("cell-settings-host"); const away = [f.hostId(), node.moves, node.parentElement.id, globalThis.__fields["cellEditorHome"].child];'
     ' return [refused, once, twice, away]; })()',
     json.dumps([[False, ""], ["cellEditorHome", 1, "cellEditorHome"], ["cellEditorHome", 1],
                 ["cell-settings-host", 2, "cell-settings-host", None]]),
     "the host that asks gets the editor node, and the host it leaves is left empty; negative: a host there is no host of is "
     "refused with nothing moved and no host named, and the same host asked twice does not move the node a second time"),
    ('cellform_filling_shows_no_screen_of_its_own',
     KEPT_CELLS + ' const node = { id: "cellEditor", parentElement: null, dataset: {}, querySelector: () => null };'
     ' const tab = { id: "cws-engine-c22013", appendChild(n) { this.child = n; n.parentElement = this; } };'
     ' F({ ...globalThis.__fields, cellEditor: node, "cws-engine-c22013": tab });',
     '(() => { const f = rc.CELL_FORM; f.fill("c22013"); const filled = [f.hostId(), node.parentElement];'
     ' f.mount("cws-engine-c22013"); return [filled, f.hostId(), tab.child === node]; })()',
     json.dumps([["", None], "cws-engine-c22013", True]),
     "issue #195: заполнение не зовёт ни одного экрана — узел редактора остаётся где стоял, хост не назван; "
     "вкладка ставит его себе сама (mount), и он встаёт в неё"),
    ('cellform_filled_heard',
     KEPT_CELLS,
     '(() => { const heard = []; rc.CELL_FORM.on("filled", (...a) => heard.push(a.length)); rc.CELL_FORM.fill("c22013");'
     ' rc.CELL_FORM.fill("c22013"); return heard; })()',
     json.dumps([0, 0]),
     "every filling is heard, with nothing carried — the tab refills its readings from it; a second filling of the same cell is heard too"),
    ('cellform_saved_heard_with_the_config_sent',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { const heard = []; rc.CELL_FORM.on("saved", ({ config }, id) => heard.push(["PORT" in config, config.MODEL_FILE, id]));'
     ' const ok = await rc.CELL_FORM.save(); return [ok, heard, calls().map((c) => c.path)]; })()',
     json.dumps([True, [[False, "m/model.gguf", "c22013"]], ["/api/topology/server-cell/save-config"]]),
     "the tab's Apply is the form's own save: it saves, answers true, and the save is heard with the record sent — which carries no PORT — and the build it was sent for"),
    ('cellform_save_refused_or_declined_is_false',
     KEPT_CELLS + ' rc.CELL_FORM.fill("c22013"); F({ "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { const heard = []; rc.CELL_FORM.on("saved", () => heard.push(1));'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async () => false; const declined = await rc.CELL_FORM.save();'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async () => true; globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { __status: 500, error: "disk full" };'
     ' const failed = await rc.CELL_FORM.save(); return [declined, failed, heard.length, calls().length]; })()',
     json.dumps([False, False, 0, 1]),
     "negative: a declined question and a failed save answer false and are not heard as saved — the tab keeps its edits"),
    ('cellform_set_writes_as_typing_would',
     'const ev = []; const rec = (o) => ({ ...o, dispatchEvent: (e) => { ev.push([e.type, e.bubbles]); return true; } });'
     ' F({ "tr-CTX_SIZE": rec({ value: "4096" }), "tr-MMAP": rec({ type: "checkbox", checked: false }) }); globalThis.__ev = ev;',
     '[rc.CELL_FORM.set("CTX_SIZE", 8192), globalThis.__fields["tr-CTX_SIZE"].value, rc.CELL_FORM.set("MMAP", "1"), globalThis.__fields["tr-MMAP"].checked,'
     ' rc.CELL_FORM.set("MMAP", "0"), globalThis.__fields["tr-MMAP"].checked, rc.CELL_FORM.set("NOPE", "1"), globalThis.__ev]',
     json.dumps([True, "8192", True, True, True, False, False, [["input", True], ["change", True], ["input", True], ["change", True], ["input", True], ["change", True]]]),
     "a write is the form's own: the value (a box by \"1\"/\"0\"), then input and change that bubble — the form's listeners redraw "
     "what reads it and mark an optional toggle as stated; negative: a field the form has not is not written"),
    ('cellform_checked_locked_settle',
     'F({ "tr-MMAP": { type: "checkbox", checked: true }, "tr-HEALTH_PATH": { value: "", disabled: true }, "tr-CTX_SIZE": { value: "1" },'
     ' "tr-EXTRA_ARGS": { value: "--ctx-size 8192" } }); globalThis.__fetchCalls.length = 0;',
     'await (async () => { const f = rc.CELL_FORM; const a = [f.checked("MMAP"), f.checked("NOPE"), f.locked("HEALTH_PATH"), f.locked("CTX_SIZE"), f.locked("PORT"), f.locked("NOPE")];'
     ' await f.settle("CTX_SIZE"); const before = calls().length; await f.settle("EXTRA_ARGS"); return [...a, before, calls().map((c) => c.path)]; })()',
     json.dumps([True, False, True, False, False, False, 0, ["/api/parse-extra-args"]]),
     "the box as the form draws it, a field switched off is locked; leaving EXTRA_ARGS asks the controller which flags have fields of their own, "
     "as leaving it in the editor does; negative: leaving another field asks nothing, and the form has no port to lock — a cell's port is its scout's"),
    ('cellform_place_map_none_for_another_runner',
     'F({ "tr-RUNNER": { value: "vllm" } });',
     '(() => { const box = { innerHTML: "old map" }; return [rc.CELL_FORM.placeMap(box), box.innerHTML, rc.CELL_FORM.placeMap(null)]; })()',
     json.dumps([False, "", False]),
     "negative: a cell of another runner has no map — false, and the box is emptied (memory.js mountPlacementMap, the form's own rule); no box — false"),
    ('cellform_events_are_the_forms_own',
     '',
     'rc.CellForm.EVENTS',
     json.dumps(["filled", "saved", "moved", "answered"]),
     "issue #195, #750: события формы — заполнена, сохранена, редактор переехал, на вопрос о сохранении ответили; «диалог закрыт» ушло вместе с диалогом, "
     "и слушателя его не родится (on зовёт только то, что форма говорит)"),
    ('page_link_click_stays_with_the_link',
     '',
     r'''await (async () => {
       const handlers = [];
       const a = { dataset: { cellPage: "c22021" }, addEventListener: (ev, fn) => handlers.push([ev, fn]) };
       const root = { querySelectorAll: (q) => (q === "[data-cell-page]" ? [a] : []) };
       document.body ||= {}; document.body.dataset ||= { vramHoverBound: "1" };
       rc.bindServerSlotControls(root);
       const ev = { stopped: 0, prevented: 0, stopPropagation() { this.stopped += 1; }, preventDefault() { this.prevented += 1; } };
       handlers.forEach(([name, fn]) => { if (name === "click") fn(ev); });
       return { bound: handlers.map(([name]) => name), stopped: ev.stopped, prevented: ev.prevented, calls: calls().length }; })()''',
     json.dumps({"bound": ["click"], "stopped": 1, "prevented": 0, "calls": 0}),
     "the card's ⟦page⟧ is the browser's to follow: the card under it hears nothing of the click; negative: the link is not "
     "held back (no preventDefault) and nothing is asked of the controller"),
    ('cell_button_selector_quotes_the_id',
     'globalThis.__css = globalThis.CSS; delete globalThis.CSS;',
     '(() => { try { return [rc.CellButton.selector("data-node-cell-stop", "c22001"), rc.CellButton.selector("data-node-cell-launch", \'c"x\')]; } finally { if (globalThis.__css) globalThis.CSS = globalThis.__css; } })()',
     json.dumps(['[data-node-cell-stop][data-cell-id="c22001"]', '[data-node-cell-launch][data-cell-id="c\\"x"]']),
     'кнопку ячейки находят по её data-cell-id (мгновенная метка «идёт» на нажатой кнопке); boundary: кавычка в id экранируется и без CSS.escape'),
]


# Issue #377 (the live board, v2.1.140): the command aside's two panels that say what the cell has SAVED — «Current command» and the history of its
# commands — are read from the board's row of the cell, and were drawn only when a field was typed in. «Apply» at 14:14; at 14:26 the block still said
# `--resident-budget-gib auto` while the controller served 30, and a reload showed 30. The board's every reading now tells the form to follow it
# (CellForm.followBoard, called by refreshTopology: scripts/test_js_topology_render.py holds the call). The form holds the cell as fill() leaves it,
# by its id; the two panels are fakes that log every write, because "written only when it changed" is part of what is pinned.
def _aside(held=True):
    return (
        'const log = { line: [], history: [] };'
        ' const line = { dataset: {}, text: "—", get textContent() { return this.text; }, set textContent(v) { log.line.push(String(v)); this.text = String(v); } };'
        ' const hist = { dataset: {}, html: "", get innerHTML() { return this.html; }, set innerHTML(v) { log.history.push(String(v)); this.html = String(v); },'
        ' querySelectorAll: () => [] };'
        ' F({ cellEditor: { dataset: {}, querySelector: () => null }, "tr-cmdCurrent": line, "tr-cmdHistory": hist });'
        ' const board = (saved, history = []) => st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1",'
        ' cellId: "c22013", port: null, phase: "stopped", model: "model", slotConfig: { RUNNER: "custom", COMMAND: "bash run.sh" },'
        ' savedCommand: saved, commandHistory: history }] }] });'
        + (' rc.CELL_FORM.held.cellId = "c22013"; rc.CELL_FORM.held.hostId = "h1";' if held else ''))


PINS += [
    ('aside_current_command_follows_the_board_row',
     _aside(),
     '(() => { const f = rc.CELL_FORM; board("bash run.sh --resident-budget-gib auto"); const opened = [f.followBoard(), line.textContent];'
     ' board("bash run.sh --resident-budget-gib 30"); return [...opened, f.followBoard(), line.textContent]; })()',
     json.dumps([True, "bash run.sh --resident-budget-gib auto", True, "bash run.sh --resident-budget-gib 30"]),
     "defect-history #377: «Current command» after an Apply — the board's next reading brings the controller's new line, and the aside shows it "
     "without a reload (it kept `--resident-budget-gib auto` for 12 minutes after the controller served 30)"),
    ('aside_current_command_is_written_only_when_it_changed',
     _aside(),
     '(() => { const f = rc.CELL_FORM; board("bash run.sh a"); f.followBoard(); const first = log.line.length; f.followBoard(); f.followBoard();'
     ' const same = log.line.length - first; board("bash run.sh b"); f.followBoard(); return [first, same, log.line.length - first]; })()',
     json.dumps([1, 0, 1]),
     "negative: a reading comes every 1.5–5 s, and a line written again at each one takes the selection of a command being copied: a line that "
     "did not change is not written; one that did is written once"),
    ('aside_history_follows_the_board_row',
     _aside(),
     '(() => { const f = rc.CELL_FORM; board("bash run.sh a", []); f.followBoard(); const empty = [hist.html.includes("cmd-history-empty"), log.history.length];'
     ' board("bash run.sh a", [{ command: "bash run.sh --old", shown: "bash run.sh --old", ts: 1700000000 }]); f.followBoard(); const kept = log.history.length;'
     ' f.followBoard(); f.followBoard(); return [empty, hist.html.includes("bash run.sh --old"), hist.html.includes(\'data-cmd-revert="0"\'),'
     ' kept, log.history.length]; })()',
     json.dumps([[True, 1], True, True, 2, 2]),
     "the history follows the row too — the command an Apply replaced is in it, with its ⟦undo⟧ button, at the next reading; negative: a history that "
     "did not change is not written again (the button under the pointer is not taken away)"),
    ('aside_follows_nothing_while_the_form_holds_no_cell',
     _aside(held=False),
     '(() => { board("bash run.sh a"); return [rc.CELL_FORM.followBoard(), log.line.length, log.history.length, line.textContent]; })()',
     json.dumps([False, 0, 0, "—"]),
     "negative: a form that holds no kept cell has no row to follow — nothing is drawn, and the markup's own dash stays"),
    ('aside_keeps_what_it_says_when_the_board_shows_no_row_of_the_cell',
     _aside(),
     '(() => { const f = rc.CELL_FORM; board("bash run.sh a"); f.followBoard();'
     ' st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [] }] });'
     ' return [f.followBoard(), line.textContent, log.line.length]; })()',
     json.dumps([False, "bash run.sh a", 1]),
     "absence named: a row the board does not show is not a command that was never saved — the aside keeps its last line and does not say "
     "«not saved yet»"),
]


# Issue #667: a kept build's form opens on what the build saved and nothing else. It opened on the defaults of a NEW build with the saved config laid over
# them, so a field the build kept nothing of stood with the default's word, and the Apply — which writes every field the form shows — saved it:
# --gpu-layers 999, --flash-attn on, --batch-size 1024 and a web UI switched on, none of them ever chosen. The form below is the real one, opened by the
# real `fillCellForm` and saved by the real `submitRemoteLlamaStart`; only the page's elements are made up (every `tr-` field is an element that holds what
# it is given). A press of a switch is a real `change` event on the element, taken by the listener the page binds to that switch: the four the form draws
# (`renderField`) and the projector's own (`CELL_FORM.bindOffload`) — a press marked by the test itself hid a switch whose listener marks nothing (the review's
# I1 on !1155). An optional switch the build does not state is not written at all (CellConfig.of): the engine decides.
KEPT_FORM = r"""
globalThis.__kept = async (saved, { press = [], set = [], models = [{ kind: "model", path: "m/a.gguf" }], ctx = "", pick = false, reopen = false, run = {}, story = null, onto = [] } = {}) => {
  globalThis.__withLlama();
  // A fork of llama.cpp added by link: its server has the projector on a card where a build says nothing of it, and its row says so (#758).
  st.setState({ ...st.state, runners: [...st.state.runners, { ...globalThis.__llamaRow, id: "linked-fork", optionalOn: ["OFFLOAD_MMPROJ"] }] });
  const modelsWere = st.state.models; st.setState({ ...st.state, models });
  const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);
  const made = {}; let nth = 0; let wrap;
  const box = () => ({ classList: { add() {}, remove() {}, toggle() {}, contains: () => true }, style: { removeProperty() {}, setProperty() {} }, dataset: {}, children: [],
    querySelector: () => wrap, querySelectorAll: () => [], cloneNode: () => wrap, innerHTML: "", textContent: "" });
  wrap = new Proxy(box(), { get: (t, k) => (k in t || typeof k === "symbol" || k === "then") ? t[k] : (() => undefined) });
  const parent = { insertBefore() {}, appendChild() {}, removeChild() {}, children: [], querySelector: () => null, querySelectorAll: () => [], classList: { add() {}, remove() {}, toggle() {}, contains: () => false }, style: {}, dataset: {} };
  // The lists of the model's files, as a browser keeps a <select>: it holds a word only while it has an option for it, its options taken away take the word
  // with them, and an option put into a list that holds none is chosen (issue #750: a list that kept its word whatever it offered hid a projector that came back).
  const list = () => ({ tagName: "SELECT", options: [], get value() { return this.options.find((one) => one.selected)?.value ?? ""; },
    set value(word) { const held = this.options.find((one) => one.value === String(word)); for (const one of this.options) one.selected = one === held; },
    get innerHTML() { return ""; }, set innerHTML(html) { this.options.length = 0; },
    appendChild(one) { if (one.selected) this.value = null; else if (!this.value && !this.options.some((other) => other.selected)) one.selected = true; this.options.push(one); return one; } });
  const LISTS = ["tr-MODEL_FILE", "tr-MMPROJ_FILE", "tr-SPEC_DRAFT_MODEL_FILE"];
  const fake = (id) => made[id] ??= new Proxy(Object.defineProperties({ id, value: "", checked: false, type: cst.toggleFields.includes(String(id).slice(3)) ? "checkbox" : "text", hidden: false, disabled: false,
    style: { removeProperty() {}, setProperty() {} }, dataset: {}, textContent: "", innerHTML: "", options: [], children: [],
    classList: { add() {}, remove() {}, toggle() {}, contains: () => false }, closest: () => null,
    // What the page binds to an element is kept, and a `change` sent to the element reaches it, as a browser does.
    listeners: {}, addEventListener(type, on) { (this.listeners[type] ??= []).push(on); },
    dispatchEvent(ev) { for (const on of this.listeners[ev.type] || []) on({ type: ev.type, target: this, currentTarget: this }); return true; },
    // A field the form draws (renderField) is the `tr-` element its markup names by id.
    querySelector(sel) { const m = sel === "input" ? /id="([^"]+)"/.exec(this.innerHTML || "") : null; return m ? fake(m[1]) : null; }, querySelectorAll: () => [],
    cloneNode: () => fake("__clone" + (nth++)), getAttribute: () => null, hasAttribute: () => false, matches: () => false,
    getBoundingClientRect: () => ({ top: 0, left: 0, width: 0, height: 0, right: 0, bottom: 0 }),
    get parentNode() { return parent; }, get parentElement() { return parent; }, get nextSibling() { return null; }, get previousElementSibling() { return wrap; }, get isConnected() { return true; } }, LISTS.includes(id) ? Object.getOwnPropertyDescriptors(list()) : {}),
    { get: (t, k) => (k in t || typeof k === "symbol" || k === "then") ? t[k] : (() => undefined), set: (t, k, v) => { t[k] = v; return true; } });
  const named = (k) => typeof k === "string" && (k.startsWith("tr-") || k === "cellEditor" || k === "llamaRemoteEditForm" || k === "toast");
  globalThis.__fields = new Proxy({}, { get: (t, k) => (named(k) ? fake(k) : undefined), has: (t, k) => named(k),
    getOwnPropertyDescriptor: (t, k) => (named(k) ? { value: fake(k), enumerable: true, configurable: true } : undefined) });
  const made2 = globalThis.document.createElement; let wired = false;
  globalThis.document.createElement = () => fake("__made" + (nth++));
  try {
    st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [{ id: "h1", role: "host", servers: saved ? [{ isSlot: true, clientId: "h1", cellId: "c22031",
      port: null, phase: "stopped", model: "a", slotConfig: saved, ...run }] : [] }] });
    wired = rc.CELL_FORM.wired; rc.CELL_FORM.wired = true;
    // The listeners the page binds to its switches when it is drawn: the form's own for the ones it draws, the projector's for the one the page holds.
    for (const field of cst.toggleFields.filter((one) => one !== "OFFLOAD_MMPROJ")) fm.renderField(field, "tr-");
    rc.CELL_FORM.bindOffload();
    if (story) return await story(fake);
    rc.fillCellForm("h1", "gpu0", [], saved ? "c22031" : "");
    const shown = (field) => (cst.toggleFields.includes(field) ? fake("tr-" + field).checked : fake("tr-" + field).value);
    const screen = Object.fromEntries(["PARALLEL", "N_GPU_LAYERS", "CACHE_TYPE_K", "BATCH_SIZE", "ENABLE_FLASH_ATTN", "ENABLE_JINJA", "ENABLE_WEBUI"].map((f) => [f, shown(f)]));
    fake("tr-MODEL_FILE").value = "m/a.gguf";
    // The operator picks a model again: what the pick suggests is written (the form's own rule for a pick, as the MODEL_FILE listener calls it).
    if (pick) fm.maybeAutofillModelHelpersPfx("tr-", { aliasFollow: true });
    // A press is what a person does: the box turns, and the page hears a `change` of it.
    for (const field of press) { const el = fake("tr-" + field); el.checked = !el.checked; el.dispatchEvent(new Event("change", { bubbles: true })); }
    for (const [field, value] of set) rc.CELL_FORM.set(field, value);
    if (ctx) fake("tr-CTX_SIZE").value = ctx;
    // Another engine picked for the build: the form is put on it, and the box is read after each.
    const boxes = [];
    for (const runner of onto) { fake("tr-RUNNER").value = runner; (await import(pathToFileURL(process.env.JS_ROOT + "/llama-edit.js").href)).applyCellKindUI("tr-"); boxes.push(fake("tr-OFFLOAD_MMPROJ").checked); }
    // Opening a new build asks the helper with no explicit pick behind it.
    if (reopen) fm.maybeAutofillModelHelpersPfx("tr-");
    const offload = fake("tr-OFFLOAD_MMPROJ").checked;
    await rc.submitRemoteLlamaStart({ confirmed: true });
    const call = globalThis.__fetchCalls.find((c) => c.path.endsWith("/save-config"));
    return { screen, offload, boxes, config: call ? JSON.parse(call.body).config : null };
  } finally {
    // What the opening and the save started on their own — the plan's asks, the board's reading, the command preview's 160 ms wait — ends here,
    // not in the next pin's calls.
    // (The page's timers are unref'd here, so the wait is made of setImmediate turns: a timer alone would not keep the pin alive.)
    for (const from = performance.now(); performance.now() - from < 260;) await new Promise((resolve) => setImmediate(resolve));
    for (let i = 0; i < 40; i++) await new Promise((resolve) => setImmediate(resolve));
    globalThis.document.createElement = made2; rc.CELL_FORM.wired = wired; cst.dirtyOptionalToggles.clear();
    st.setState({ ...st.state, models: modelsWere });
  }
};
globalThis.__sent = (kept, fields) => fields.map((field) => kept.config?.[field] ?? null);
globalThis.__keys = (kept, fields) => fields.filter((field) => Object.hasOwn(kept.config || {}, field));
"""
# Issue #652: the whole way of a save over a running process, with nothing of it made up but the page's elements and the controller: the form filled and read
# as the page does it, the tab's own Apply and Discard, the save, the toast, and the readings of the board. The assembly is one of the launch: its record names
# three fields, and the first save writes every field of the form. `ENABLE_MLOCK` is sent and not kept, as on the stand. A step says what the bar's slot
# reads, how many buttons are in it, and the toast that came in it.
SAVED_OVER = KEPT_FORM + r"""
const { CellSettings } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href);
globalThis.__savedOver = (hands, build = {}) => __kept({ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", CTX_SIZE: "4096" }, { run: { phase: "running", pid: 41, startedAt: 1000, ...build }, story: async (fake) => {
  const slot = { innerHTML: "", dataset: { cellWindowFoot: "c22031", running: "1" }, querySelector: (one) => (slot.innerHTML.includes(one.slice(1, -1)) ? {} : null) };
  const doc = { querySelector: (one) => (one.startsWith("[data-cell-window-foot") && !one.endsWith("> *") ? slot : null), querySelectorAll: () => [], getElementById: () => null, addEventListener() {} };
  const tab = new CellSettings({ aliases: { data: null, read: async () => { throw new Error("none"); } }, catalog: { data: {}, read: async () => ({}) }, line: async () => null });
  tab.bind(doc, { form: rc.CELL_FORM, confirm: async () => true });
  const seen = [];
  const say = () => {
    const toast = fake("toast");
    seen.push([slot.innerHTML.replace(/<button.*?<\/button>/g, "").replace(/<[^>]*>/g, ""), (slot.innerHTML.match(/<button/g) || []).length, toast.innerHTML || toast.textContent]);
    Object.assign(toast, { innerHTML: "", textContent: "" });
  };
  // As the page does it (refreshTopology): a reading older than what the page holds is not heard.
  const land = (number, row) => { if (st.TOPOLOGY_READINGS.land(number, { ...st.topology, nodes: [{ id: "h1", role: "host", servers: [row] }] })) tab.followBoard(doc); };
  const row = () => st.topology.nodes[0].servers[0];
  let kept = {};
  const reads = (run = {}) => land(st.TOPOLOGY_READINGS.setOut(), { ...row(), ...kept, ...run });
  const threads = (value) => { rc.CELL_FORM.set("THREADS", value); tab.sync(doc); };
  let applying = false;
  const apply = async () => {
    applying = true;
    await tab.apply(doc);
    const { config: { ENABLE_MLOCK, ...slotConfig }, values: slotValues, engineId } = JSON.parse(globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).pop().body);
    kept = { slotConfig, ...(slotValues && { slotValues }), ...(engineId && { engineId }) };
  };
  // An action pressed by hand (#772): its answer, and each reading of the board the page asks for after it or after a save, come when the story says. The
  // reading an «Apply» begins with lands at once.
  const wire = globalThis.fetch;
  const press = (action) => {
    const readings = [];
    let answered;
    const gate = new Promise((go) => { answered = go; });
    globalThis.__stubReturns["topology-render.refreshTopology"] = () => new Promise((done, failed) => {
      const number = st.TOPOLOGY_READINGS.setOut();
      if (applying) done(land(number, row())); else readings.push({ number, done, failed });
    });
    globalThis.fetch = async (path, asked) => {
      if (String(path).endsWith("/save-config")) applying = false;
      if (String(path).endsWith("/server-cell/action")) await gate;
      return wire(path, asked);
    };
    const said = rc.cellServiceAction("c22031", action);
    return { pending: () => rc._pendingCellActions.get("c22031") ?? null, answer: () => { answered(); return said; },
      lands: (nth, run = {}) => { land(readings[nth].number, { ...row(), ...kept, ...run }); readings[nth].done(); return boardRead(); },
      fails: (nth) => { readings[nth].failed(new Error("no answer")); return boardRead(); } };
  };
  reads();
  await tab.open("c22031", doc);
  try { await hands({ tab, doc, say, seen, reads, land, row, threads, apply, press }); } finally { globalThis.fetch = wire; }
  return seen;
} });
"""
# What the board says of that assembly before its start, while the model loads and once it runs (#772); the story begins with the first.
STANDS = (' const STOPPED = { phase: "stopped", pid: null, startedAt: null }, LOADING = { phase: "loading", pid: null, startedAt: 4990 }, RUNS = { phase: "running", pid: 50, startedAt: 5000 };'
          ' reads(STOPPED);')
FIELDS_OF_A_NEW_BUILD = ["PARALLEL", "N_GPU_LAYERS", "CACHE_TYPE_K", "CACHE_TYPE_V", "BATCH_SIZE", "UBATCH_SIZE", "ENABLE_JINJA", "ENABLE_FLASH_ATTN", "ENABLE_WEBUI"]
KEPT = '{ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", CTX_SIZE: "4096" }'
OPTIONAL_SWITCHES = ["ENABLE_JINJA", "ENABLE_FLASH_ATTN", "ENABLE_CONT_BATCHING", "ENABLE_WEBUI", "OFFLOAD_MMPROJ"]
PROJECTOR = '{ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", MMPROJ_FILE: "m/mm.gguf"'
PROJECTOR_OF_FORK = PROJECTOR.replace("llama-server", "linked-fork")
SUGGESTS = '[{ kind: "model", path: "m/a.gguf", suggestedMmproj: "m/mm.gguf" }]'

PINS += [
    ('settings_saved_over_a_running_process_say_so_until_it_ends', SAVED_OVER,
     'await __savedOver(async ({ tab, doc, say, reads, threads, apply }) => { say(); threads("8"); say(); await apply(); say(); reads(); reads(); say();'
     ' threads("6"); say(); tab.discard(); say(); reads({ pid: 42, startedAt: 2000 }); say(); })',
     json.dumps([["", 0, ""], [en("cwDirtyText", fields="THREADS") + " " + en("cwDirtyRunning"), 2, ""], [en("savedAfterRestart"), 0, ""], [en("savedAfterRestart"), 0, ""],
                 [en("cwDirtyText", fields="THREADS") + " " + en("cwDirtyRunning"), 2, ""], [en("savedAfterRestart"), 0, ""], ["", 0, ""]]),
     "#652: the number changed and applied over a running process: the bar's place says «Saved. Takes effect after the model restarts.», with no button and no toast; the next "
     "readings of the board keep it; changed again, the bar with its buttons; «Discard», the line again; another process, no line"),
    ('settings_brought_back_to_the_process_wait_for_nothing', SAVED_OVER,
     'await __savedOver(async ({ say, reads, threads, apply, row }) => { const first = Object.keys(row().slotConfig).length; threads("8"); await apply(); say(); reads(); threads(""); await apply(); say(); reads(); say();'
     ' if (Object.keys(row().slotConfig).length !== first + 1) throw new Error("the record was to come back in other words"); threads("8"); await apply(); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""], [en("saved"), 0, ""], [en("saved"), 0, ""], [en("savedAfterRestart"), 0, ""]]),
     "#652: the value the process runs brought back and applied: not a word of a restart — nothing is left to change —, but «Saved.» in the bar's place (#752) with no toast, "
     "though the record of the board now names the field it was typed into, empty, and did not name it when the process began (#750: and no other field of the form)"),
    ('settings_saved_while_the_model_stands_say_saved_in_a_toast', SAVED_OVER,
     'await __savedOver(async ({ say, reads, threads, apply }) => { reads({ phase: "stopped", pid: null, startedAt: null }); threads("8"); await apply(); say(); reads(); say();'
     ' reads({ phase: "running", pid: 50, startedAt: 5000 }); say(); })',
     json.dumps([[en("saved"), 0, ""], [en("saved"), 0, ""], ["", 0, ""]]),
     "#652, #752: applied while the model stands: «Saved.» in the bar's place, with no toast and not a word of a restart; once the model is started, no line: it runs on it"),
    ('settings_saved_while_the_model_loads_wait_for_its_restart', SAVED_OVER,
     'await __savedOver(async ({ say, reads, threads, apply }) => { reads({ phase: "stopped", pid: null, startedAt: null }); reads({ phase: "loading", pid: null, startedAt: 4990 }); threads("8"); await apply();'
     ' say(); reads(); reads({ phase: "running", pid: 50, startedAt: 5000 }); say(); threads(""); await apply(); say(); reads(); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""], [en("savedAfterRestart"), 0, ""], [en("saved"), 0, ""], [en("saved"), 0, ""]]),
     "#652: applied while the model loads: its start had read the settings of before, so the bar's place names the restart, with no toast, then and once the model runs; "
     "the value it was started with brought back: «Saved.» there, and not a word of a restart (#752)"),
    ('a_late_reading_of_the_old_settings_does_not_blink_the_line', SAVED_OVER,
     'await __savedOver(async ({ say, reads, land, row, threads, apply }) => { const late = st.TOPOLOGY_READINGS.setOut(), before = row(); threads("8"); await apply(); land(late, before); say(); reads(); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""], [en("savedAfterRestart"), 0, ""]]),
     "#652: a reading of the board that set out before the save and lands after it says the settings of before: the line stays"),
    ('settings_applied_right_after_start_wait_for_a_restart_when_the_start_is_answered_first', SAVED_OVER,
     'await __savedOver(async ({ say, reads, threads, apply, press }) => {' + STANDS + ' const start = press("start"); threads("8"); await apply(); say(); await start.answer(); await start.lands(0, STOPPED); say();'
     ' await start.lands(1, LOADING); say(); reads(RUNS); say(); threads(""); await apply(); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""]] * 4 + [[en("saved"), 0, ""]]),
     "#772: Start and at once «Apply»: the start is answered while a reading of the board that left before it is on its way, and that one says that nothing runs: the line of the restart stays "
     "through it, the load and the process, which runs the settings of the press; those brought back wait for nothing"),
    ('settings_applied_right_after_start_wait_for_a_restart_when_the_older_reading_lands_first', SAVED_OVER,
     'await __savedOver(async ({ say, reads, threads, apply, press }) => {' + STANDS + ' const start = press("start"); threads("8"); await apply(); say(); await start.lands(0, STOPPED); say(); await start.answer(); say();'
     ' await start.lands(1, LOADING); say(); reads(RUNS); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""]] * 5),
     "#772: the other order: the older reading lands before the start is answered"),
    ('a_start_is_pending_until_a_reading_that_left_after_its_answer', SAVED_OVER,
     'await __savedOver(async ({ seen, reads, threads, apply, press }) => {' + STANDS + ' const start = press("start"), marks = [start.pending()]; threads("8"); await apply(); await start.answer(); marks.push(start.pending());'
     ' await start.lands(0, STOPPED); marks.push(start.pending()); await start.lands(1, LOADING); marks.push(start.pending());'
     ' const other = press("restart"); await other.answer(); marks.push(other.pending()); await other.fails(0); marks.push(other.pending());'
     ' const last = press("start"); await last.answer(); rc._pendingCellActions.set("c22031", "stop"); await last.lands(0); marks.push(last.pending()); seen.splice(0, seen.length, marks); })',
     json.dumps([["start", "start", "start", None, "restart", None, "stop"]]),
     "#772: neither the answer nor an older reading takes the mark of a start away: the first reading that left after the answer does, and so does one that never comes; the mark of a stop "
     "pressed meanwhile stays"),
    ('settings_saved_are_told_of_the_build_they_were_saved_for', SAVED_OVER,
     'await __savedOver(async ({ say, threads, apply }) => { threads("8"); globalThis.__fetchReply["/api/topology/server-cell/save-config"] = () => { rc.CELL_FORM.held.cellId = "c9"; return { ok: true }; };'
     ' await apply(); say(); })',
     json.dumps([[en("savedAfterRestart"), 0, ""]]),
     "#652: the form was filled for another build before the controller answered: the line is of the build that was saved, and no «Saved.» of the other one"),
    ('kept_build_saves_none_of_a_new_build_s_defaults', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({KEPT}); return [__sent(k, {json.dumps(FIELDS_OF_A_NEW_BUILD)}), k.config.CTX_SIZE]; }})()',
     json.dumps([[""] * 6 + [None] * 3, "4096"]),
     "#667: the Apply of a kept build nobody touched writes nothing for a field the build keeps nothing of: no gpu layers, no cache type, no batch, no slots "
     "(empty), and no key at all for jinja, flash attention or web UI — the engine decides; the field it kept stays"),
    ('kept_build_untouched_writes_no_key_of_an_optional_switch', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({KEPT}, {{ models: [{{ path: "m/a.gguf", suggestedMmproj: "m/mm.gguf" }}] }}); return __keys(k, {json.dumps(OPTIONAL_SWITCHES)}); }})()',
     json.dumps([]),
     "#667, note 19102 (the review's I3): a build that states none of the five optional switches is saved with none of their keys — not «» for each, and not the projector's "
     "box ticked by the model's suggestion; the save replaces the cell's config as sent (server_cells.rs save_held), so no old word stays under a missing key"),
    ('kept_build_form_shows_a_field_it_keeps_nothing_of_empty', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({KEPT}); return k.screen; }})()',
     json.dumps({"PARALLEL": "", "N_GPU_LAYERS": "", "CACHE_TYPE_K": "", "BATCH_SIZE": "", "ENABLE_FLASH_ATTN": False, "ENABLE_JINJA": False, "ENABLE_WEBUI": False}),
     "#667: the screen says the same as the line: a field the build keeps nothing of is empty and a switch it does not state stands off — not «999», «q8_0», «1024» "
     "and a ticked flash attention that the build never chose; a switch stated «0» and one not stated look alike (the screen has two states, the config three)"),
    ('kept_build_web_ui_not_stated_stays_not_stated', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({KEPT}); return [k.screen.ENABLE_WEBUI, k.config.ENABLE_WEBUI ?? null]; }})()',
     json.dumps([False, None]),
     "#667, note 18477: a build with no ENABLE_WEBUI showed the web UI on while its line said --no-webui, and the Apply switched it on; now the screen shows it off "
     "as the line does and the Apply states nothing"),
    ('kept_build_states_a_switch_it_names_as_the_screen_shows_it', KEPT_FORM,
     'await (async () => { const k = await __kept({ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "1", ENABLE_JINJA: "0", ENABLE_WEBUI: "1" });'
     ' return [k.screen.ENABLE_FLASH_ATTN, k.screen.ENABLE_JINJA, k.screen.ENABLE_WEBUI, __sent(k, ["ENABLE_FLASH_ATTN", "ENABLE_JINJA", "ENABLE_WEBUI"])]; })()',
     json.dumps([True, False, True, ["1", "0", "1"]]),
     "#667: the three states are kept: a switch the build states «1» or «0» is written so, with no press — «0» is not dropped to «the engine decides»"),
    ('kept_build_unticked_switch_is_written_off_not_dropped', KEPT_FORM,
     'await (async () => { const k = await __kept({ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", ENABLE_FLASH_ATTN: "1" }, { press: ["ENABLE_FLASH_ATTN"] });'
     ' return __sent(k, ["ENABLE_FLASH_ATTN"]); })()',
     json.dumps(["0"]),
     "#667: the operator takes the tick off a switch the build states «1»: «0» is written (--flash-attn off), not a dropped key (the engine's choice)"),
    ('kept_build_ticked_switch_is_written_on', KEPT_FORM,
     'await (async () => { const k = await __kept({ RUNNER: "llama-server", MODEL_FILE: "m/a.gguf" }, { press: ["ENABLE_FLASH_ATTN", "ENABLE_WEBUI"] });'
     ' return __sent(k, ["ENABLE_FLASH_ATTN", "ENABLE_WEBUI", "ENABLE_JINJA"]); })()',
     json.dumps(["1", "1", None]),
     "#667: the operator ticks a switch the build states nothing of: «1» is written; the one beside it, not touched, stays unsaid (no key)"),
    ('kept_build_each_optional_switch_pressed_through_its_own_listener_is_stated', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({KEPT}, {{ press: {json.dumps(OPTIONAL_SWITCHES)} }}); return __sent(k, {json.dumps(OPTIONAL_SWITCHES)}); }})()',
     json.dumps(["1"] * 5),
     "#667, the review's I1: a real `change` on each of the five optional switches — the four the form draws and the projector's, which the page holds — states it «1»; "
     "the projector's listener marked nothing, and its press was sent as «» with the box ticked"),
    ('kept_build_projector_ticked_again_is_stated', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR} }}, {{ models: {SUGGESTS}, pick: true, press: ["OFFLOAD_MMPROJ", "OFFLOAD_MMPROJ"] }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, "1"]),
     "#667, the review's I1: the operator picks a model that suggests the projector, so the box is ticked; the operator takes the tick off and puts it back: the box is ticked and says «1», "
     "as it did before this change — not «» (which builds --no-mmproj-offload)"),
    ('kept_build_projector_unticked_is_written_off', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR}, OFFLOAD_MMPROJ: "1" }}, {{ models: {SUGGESTS}, press: ["OFFLOAD_MMPROJ"] }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([False, "0"]),
     "#667: the projector stated «1» and unticked is «0», not a dropped key"),
    ('kept_build_projector_written_by_the_set_is_stated', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR} }}, {{ set: [["OFFLOAD_MMPROJ", "1"]] }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, "1"]),
     "#667, the review's I1: CellForm.set sends the same `change` (a launch's set writing the box) and states the projector as a press does"),
    ('kept_build_projector_set_with_no_value_stays_unsaid', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR} }}, {{ models: {SUGGESTS}, set: [["OFFLOAD_MMPROJ", ""]] }}); return k.config.OFFLOAD_MMPROJ ?? null; }})()',
     json.dumps(None),
     "negative: a set that gives the projector no value states nothing of it — no `change` is sent (CellForm.unstate), and the key stays out"),
    ('kept_build_projector_stated_off_stays_off_when_only_another_field_changes', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR}, OFFLOAD_MMPROJ: "0", CTX_SIZE: "4096" }}, {{ models: {SUGGESTS}, ctx: "8192" }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null, k.config.CTX_SIZE]; }})()',
     json.dumps([False, "0", "8192"]),
     "#667, the review's I2: a build that states the projector «0» keeps it when the operator changes only the window: opening the form did not write the model's "
     "suggestion over the stated word (the same as before this change turned «0» into «1»)"),
    ('kept_build_projector_stated_on_stays_on_when_the_model_suggests_none', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR}, OFFLOAD_MMPROJ: "1", CTX_SIZE: "4096" }}, {{ models: [{{ path: "m/a.gguf", suggestedMmproj: "" }}], ctx: "8192" }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, "1"]),
     "#667, the review's I2: the other way — a stated «1» is not turned into «0» because the model suggests no projector"),
    ('new_build_projector_follows_a_picked_model_and_is_stated', KEPT_FORM,
     f'await (async () => {{ const k = await __kept(null, {{ models: {SUGGESTS}, pick: true }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, "1"]),
     "#667, review of 7060b2e05 (I-R1): the operator picks a model that has a projector in a new build: the box is ticked and the pick STATES it — «1» goes out "
     "(it went out «1» on main; the box ticked with no key built --no-mmproj-offload under a ticked box)"),
    ('new_build_pick_of_a_model_with_no_projector_states_it_off', KEPT_FORM,
     'await (async () => { const k = await __kept(null, { models: [{ kind: "model", path: "m/a.gguf", suggestedMmproj: "" }], pick: true }); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; })()',
     json.dumps([False, "0"]),
     "negative: a pick of a model with no projector says «0», as it did on main: the pick is the operator's, and what it writes is stated"),
    ('kept_build_with_no_word_of_the_projector_opens_it_off_and_saves_no_key', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR} }}, {{ models: {SUGGESTS}, ctx: "8192", reopen: true }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null, k.config.CTX_SIZE]; }})()',
     json.dumps([False, None, "8192"]),
     "#667, review of 7060b2e05 (I-R1): a kept build that says nothing of the projector's offload opens with the box OFF — the line it builds is "
     "--no-mmproj-offload — and changing only the window saves no key; the opening writes no suggestion into the box"),
    ('a_fork_s_projector_stands_on_the_card_where_its_build_says_nothing', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR_OF_FORK} }}, {{ models: {SUGGESTS}, ctx: "8192" }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null, k.config.CTX_SIZE]; }})()',
     json.dumps([True, None, "8192"]),
     "#758: a build on a fork added by link says nothing of its projector, and its server lays it on the card by itself: the box stands ON, as the line and the train say, "
     "and an Apply of another field states nothing of it"),
    ('a_fork_s_projector_unticked_is_written_off', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR_OF_FORK} }}, {{ models: {SUGGESTS}, press: ["OFFLOAD_MMPROJ"] }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([False, "0"]),
     "#758: one press of that box takes the projector into RAM and states it «0» (it stated «1» with the box ticked, the opposite of what was asked)"),
    ('a_fork_s_projector_stated_off_opens_off', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR_OF_FORK}, OFFLOAD_MMPROJ: "0" }}, {{ models: {SUGGESTS} }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([False, "0"]),
     "negative (#758): the fork's silence is read only where the build is silent: a stated «0» stands off and is kept"),
    ('a_fork_s_projector_set_with_no_value_goes_back_to_the_card', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR_OF_FORK}, OFFLOAD_MMPROJ: "0" }}, {{ models: {SUGGESTS}, set: [["OFFLOAD_MMPROJ", ""]] }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, None]),
     "#758: a set that gives the projector no value leaves it to the engine, and the box stands as this engine has it"),
    ('a_silent_projector_s_box_follows_the_engine_picked', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR} }}, {{ models: {SUGGESTS}, onto: ["linked-fork", "llama-server"] }}); return k.boxes; }})()',
     json.dumps([True, False]),
     "#758: the build that says nothing of the projector is put on the fork — the box stands on — and back on llama.cpp's own server, whose line writes --no-mmproj-offload — off"),
    ('a_silent_projector_s_box_is_redrawn_with_its_word_and_its_file', "",
     'await (async () => { const { EngineBoxes } = await import(pathToFileURL(process.env.JS_ROOT + "/engine-boxes.js").href);'
     ' const word = { dataset: {}, textContent: "" }; const marks = new Set(["mc-wrap", "is-muted"]);'
     ' const card = { classList: { contains: (one) => marks.has(one), toggle: (one, on) => (on ? marks.add(one) : marks.delete(one)) } };'
     ' const box = { checked: false, closest: () => ({ querySelector: () => word }) };'
     ' F({ "tr-OFFLOAD_MMPROJ": box, "tr-MMPROJ_FILE": { previousElementSibling: card } });'
     ' return [{ optionalOn: ["OFFLOAD_MMPROJ"] }, {}].map((row) => { EngineBoxes.draw("tr-", row); return [box.checked, word.dataset.i18n, marks.has("is-muted")]; }); })()',
     json.dumps([[True, "enabled", False], [False, "disabled", True]]),
     "#758: the box drawn for another engine says it in its word too, and the file of the pictures is grey only where the box is off"),
    ('a_stated_projector_s_box_stays_with_another_engine', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR}, OFFLOAD_MMPROJ: "0" }}, {{ models: {SUGGESTS}, onto: ["linked-fork"] }}); return k.boxes; }})()',
     json.dumps([False]),
     "negative (#758): a stated switch is the build's and stands on any engine as it says"),
    ('kept_build_projector_follows_a_picked_model', KEPT_FORM,
     f'await (async () => {{ const k = await __kept({PROJECTOR}, OFFLOAD_MMPROJ: "0" }}, {{ models: {SUGGESTS}, pick: true }}); return [k.offload, k.config.OFFLOAD_MMPROJ ?? null]; }})()',
     json.dumps([True, "1"]),
     "negative: a model the operator picks writes the projector it suggests and the offload with it, over a stated word — that is a pick, not the opening of the form"),
    ('new_build_form_opens_on_the_defaults_as_before', KEPT_FORM,
     f'await (async () => {{ const k = await __kept(null); return [k.screen, __sent(k, {json.dumps(FIELDS_OF_A_NEW_BUILD)})]; }})()',
     json.dumps([{"PARALLEL": "1", "N_GPU_LAYERS": "999", "CACHE_TYPE_K": "q8_0", "BATCH_SIZE": "1024", "ENABLE_FLASH_ATTN": True, "ENABLE_JINJA": True, "ENABLE_WEBUI": True},
                 ["1", "999", "q8_0", "q8_0", "1024", "1024", "1", "1", "1"]]),
     "negative: a build not made yet keeps the defaults the form always opened on — the saved config is the only thing a kept build opens on"),
]


# Issue #388 (the sibling of #377, the llama.cpp panel): «Command (on client)» (tr-currentCmdline) and the baseline «New command (on client)» is compared with
# (_cmdBaselineTokens) were set once, when the form opened (setEditCurrentCommand), and after «Apply» kept the command the cell had before it — «New command»
# marked what was saved as changed, until the cell was opened again. Now the board's reading brings them with the other panels of the aside: ONE call,
# CellForm.followBoard → SavedCommand.follow (the call from refreshTopology is pinned in scripts/test_js_topology_render.py). The page below is the form
# as the open leaves it — the cell's row holds 4096, the form too — and the controller's preview answers with the context size it was asked for, so a
# pin says which config a line was asked for. The panel is a fake that logs every write: «not written again» is part of what is pinned.
def _client(open_as="cell"):
    return (
        'const log = []; const panel = { dataset: {}, text: "", get textContent() { return this.text; }, set textContent(v) { log.push(String(v)); this.text = String(v); } };'
        ' F({ "tr-currentCmdline": panel, "tr-RUNNER": { value: "llama-server" }, "tr-CTX_SIZE": { value: "4096" } });'
        ' const cp = await import(pathToFileURL(process.env.JS_ROOT + "/command-preview.js").href);'
        ' globalThis.__fetchReply["/api/llama-command-preview"] = ({ body }) => ({ tokens: ["llama-server", "-c", JSON.parse(body).config.CTX_SIZE] });'
        ' const board = (ctx, fields = {}) => st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1", cellId: "c22013",'
        ' port: null, phase: "stopped", model: "model", slotConfig: ctx === null ? {} : { RUNNER: "llama-server", CTX_SIZE: ctx, ...fields } }] }] });'
        ' const asked = () => globalThis.__fetchCalls.filter((c) => c.path === "/api/llama-command-preview").map((c) => JSON.parse(c.body).config.CTX_SIZE);'
        ' const until = async (done) => { for (let i = 0; i < 200 && !done(); i++) await new Promise((r) => setImmediate(r)); };'
        ' const base = () => cp._cmdBaselineTokens["tr-"].join(" ");'
        ' rc.CELL_FORM.held.hostId = "h1"; rc.CELL_FORM.held.cellId = "c22013"; board("4096");'
        + (' await le.setEditCurrentCommand("tr-", "cell");' if open_as == "cell" else ' await le.setEditCurrentCommand("tr-", "new");')
        + ' globalThis.__fetchCalls.length = 0; log.length = 0;')


PINS += [
    ('client_command_follows_the_saved_config_after_apply',
     _client(),
     'await (async () => { const f = rc.CELL_FORM; const open = [panel.text.includes("4096"), base()];'
     ' board("8192"); f.followBoard(); await until(() => asked().length && base() !== open[1]);'
     ' return [open, panel.text.includes("8192"), panel.text.includes("4096"), base(), asked()]; })()',
     json.dumps([[True, "llama-server -c 4096"], True, False, "llama-server -c 8192", ["8192"]]),
     "defect-history #388: «Apply» saved 8192 and the board's next reading brings it — «Command (on client)» says the new line and the baseline of «New command» is "
     "it (both kept the line of the open, 4096, until the cell was opened again)"),
    ('client_command_after_apply_keeps_only_saved_settings',
     _client(),
     'await (async () => { const model = { MODEL_FILE: "m/a.gguf" };'
     ' const follow = async (ctx, fields) => { board(ctx, fields); rc.CELL_FORM.followBoard();'
     '   await until(() => base() === "llama-server -c " + ctx);'
     '   const [request] = calls().filter(c => c.path === "/api/llama-command-preview").map(c => JSON.parse(c.body)).filter(b => !("hostId" in b));'
     '   globalThis.__fetchCalls.length = 0; const c = request.config;'
     '   return [c.MODEL_FILE, c.CTX_SIZE, c.N_GPU_LAYERS, c.CACHE_TYPE_K, c.CACHE_TYPE_V, c.BATCH_SIZE, c.UBATCH_SIZE, c.PARALLEL,'
     '     c.ENABLE_JINJA ?? null, c.ENABLE_FLASH_ATTN ?? null, c.ENABLE_WEBUI ?? null, c.ALIAS]; };'
     ' return [await follow("8192", model), await follow("16384", { ...model, N_GPU_LAYERS: 0, ENABLE_JINJA: false,'
     '   ENABLE_FLASH_ATTN: "1", BATCH_SIZE: "512", ALIAS: "kept" })]; })()',
     json.dumps([["m/a.gguf", "8192", "", "", "", "", "", "", None, None, None, ""],
                 ["m/a.gguf", "16384", "0", "", "", "512", "", "", "0", "1", None, "kept"]]),
     "#684: the baseline requested after Apply must not add new-cell defaults to a saved build or lose its explicit settings"),
    ('client_command_is_asked_only_when_the_saved_config_changed',
     _client(),
     'await (async () => { const f = rc.CELL_FORM; f.followBoard(); f.followBoard(); await new Promise((r) => setImmediate(r)); const same = asked().length;'
     ' board("8192"); f.followBoard(); await until(() => asked().length); f.followBoard(); f.followBoard(); await new Promise((r) => setImmediate(r));'
     ' return [same, asked(), log.length]; })()',
     json.dumps([0, ["8192"], 1]),
     "negative: a reading comes every 1.5–5 s — the config the open drew from is not asked for again, one that changed is asked for once and written once"),
    ('client_command_keeps_panel_and_baseline_until_the_answer',
     _client(),
     'await (async () => { board("8192"); rc.CELL_FORM.followBoard(); const meanwhile = [panel.text.includes("4096"), base(), log.length];'
     ' await until(() => base() === "llama-server -c 8192"); return [meanwhile, panel.text.includes("8192")]; })()',
     json.dumps([[True, "llama-server -c 4096", 0], True]),
     "negative: this is not an open — until the answer comes the panel and the baseline hold what they said (a blanked baseline marks every flag of "
     "«New command» as added for the time of the request)"),
    ('client_command_is_the_saved_config_not_the_typed_one',
     _client(),
     'await (async () => { F({ ...globalThis.__fields, "tr-CTX_SIZE": { value: "9999" } }); board("8192"); rc.CELL_FORM.followBoard();'
     ' await until(() => base() === "llama-server -c 8192"); return [asked(), base()]; })()',
     json.dumps([["8192"], "llama-server -c 8192"]),
     "negative: a field typed into and not applied is not what the cell saved — the line and the baseline are asked for from the row's config, "
     "so «New command» still marks the typed 9999 as a change"),
    ('client_command_asks_again_when_the_controller_gave_no_answer',
     _client(),
     'await (async () => { const f = rc.CELL_FORM; board("8192"); globalThis.__fetchReply["/api/llama-command-preview"] = { __status: 500 };'
     ' f.followBoard(); await until(() => asked().length); await new Promise((r) => setImmediate(r)); const failed = [panel.text.includes("4096"), base(), log.length];'
     ' globalThis.__fetchReply["/api/llama-command-preview"] = ({ body }) => ({ tokens: ["llama-server", "-c", JSON.parse(body).config.CTX_SIZE] });'
     ' f.followBoard(); await until(() => base() === "llama-server -c 8192"); return [failed, panel.text.includes("8192")]; })()',
     json.dumps([[True, "llama-server -c 4096", 0], True]),
     "negative: no answer leaves the panel and the baseline as they were (an error is not an empty command), and the next reading asks again"),
    ('client_command_of_a_cell_with_no_saved_config_asks_nothing',
     _client(),
     'await (async () => { board(null); const kept = rc.CELL_FORM.followBoard(); await new Promise((r) => setImmediate(r));'
     ' return [kept, asked(), panel.text.includes("4096"), base()]; })()',
     json.dumps([True, [], True, "llama-server -c 4096"]),
     "absence named: a row that saves no config is not a command that was never saved — nothing is asked, and the panel keeps what it says"),
    ('client_command_of_a_new_cell_is_drawn_when_the_apply_made_it',
     _client("new"),
     'await (async () => { const none = [panel.text, base()]; board("8192"); rc.CELL_FORM.followBoard(); await until(() => base() === "llama-server -c 8192");'
     ' return [none, panel.text.includes("8192"), asked()]; })()',
     json.dumps([[en("noRunningCommand"), ""], True, ["8192"]]),
     "positive: a cell not made yet has no command; the Apply that makes it brings its row, and the panel and the baseline take its config"),
    ('client_command_outdated_answer_is_dropped',
     _client(),
     'await (async () => { board("8192"); rc.CELL_FORM.followBoard(); const opened = le.setEditCurrentCommand("tr-", "new"); await opened;'
     ' for (let i = 0; i < 20; i++) await new Promise((r) => setImmediate(r)); return [panel.text, base()]; })()',
     json.dumps([en("noRunningCommand"), ""]),
     "negative: a form opened on another cell while the answer was on its way — the answer is the old cell's and is not drawn, as the open's own is not"),
    # #651 step 5: a build on values starts from its values on its engine ID, not from its fields — the saved command is asked with the engine
    # ID and the values the board's row says the build keeps (SavedCommand.build), at the open and at the board's follow; a change of them
    # alone is a change of what the cell saved. The form's own preview asks with hostId; the saved command asks without, and is told by it.
    ('client_command_is_asked_on_the_build_s_engine_id_and_values',
     _client(),
     'await (async () => { const f = rc.CELL_FORM;'
     ' const onValues = (values, engineId) => st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: [{ isSlot: true, clientId: "h1",'
     ' cellId: "c22013", port: null, phase: "stopped", model: "model", slotConfig: { RUNNER: "llama-server", CTX_SIZE: "4096" }, engineId, slotValues: values }] }] });'
     ' const sent = () => globalThis.__fetchCalls.filter((c) => c.path === "/api/llama-command-preview").map((c) => JSON.parse(c.body))'
     '   .filter((body) => !("hostId" in body)).map((body) => [body.engineId ?? "-", "values" in body ? body.values : "-"]);'
     ' onValues({ context: "8192" }, "E1"); f.followBoard(); await until(() => sent().length >= 1);'
     ' f.followBoard(); await new Promise((r) => setImmediate(r)); const same = sent().length;'
     ' onValues({ context: "16384" }, "E1"); f.followBoard(); await until(() => sent().length >= 2);'
     ' onValues(["8192"], ""); f.followBoard(); await until(() => sent().length >= 3); const follow = sent();'
     ' globalThis.__fetchCalls.length = 0; onValues({ context: "4096" }, "E1"); await le.setEditCurrentCommand("tr-", "cell");'
     ' return [same, follow, sent()]; })()',
     json.dumps([1, [["E1", {"context": "8192"}], ["E1", {"context": "16384"}], ["-", "-"]], [["E1", {"context": "4096"}]]]),
     "#651 шаг 5: сохранённую команду спрашивают на айдишнике и значениях, которые строка доски говорит о сборке (SavedCommand.build): "
     "при открытии и при следовании за доской; смена одних значений — смена того, что ячейка сохранила, и строка спрашивается снова; "
     "negative: те же значения — без вопроса; значения списком и пустой айдишник — без этих полей"),
    # The review's finding 9б on !1149: the controller's refusal of the saved command is an answer of its own — not «no answer» (a lost request), not an
    # empty command. «Command (on client)» says it by its key in the reader's language (the one rule of the line's blocks, BuildLineSources.refusalWords),
    # again after a change of the language; the command shown before and the baseline of «New command» go; the same refusal is not asked for again at
    # every reading of the board, and a success on a new saved config brings the comparison back.
    ('client_command_refused_at_the_open_is_said_by_its_key_in_the_reader_s_language',
     _client(),
     'await (async () => { const i18n = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);'
     ' globalThis.__fetchReply["/api/llama-command-preview"] = { ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder",'
     ' params: { role: "context" }, tokens: [] };'
     ' await le.setEditCurrentCommand("tr-", "cell"); const opened = [panel.text, base()];'
     # The harness keeps no listener (window.addEventListener is a no-op there): the pin does what the page's «caravan:langchange» does, and
     # reads that the editor's listener does it.
     ' const source = (await import("node:fs")).readFileSync(process.env.JS_ROOT + "/llama-edit.js", "utf8");'
     ' const heard = /addEventListener\\("caravan:langchange", \\(\\) => \\{[^}]*ClientCommand\\.redraw\\("tr-"\\)/.test(source);'
     ' try { await i18n.setLang("ru"); le.ClientCommand.redraw("tr-"); return [opened, panel.text, base(), heard]; }'
     ' finally { await i18n.setLang("en"); le.ClientCommand.redraw("tr-"); } })()',
     json.dumps([[en("aliasRoleNoHolder", role=en("aliasRoles.context.name")), ""],
                 ru("aliasRoleNoHolder", role=ru("aliasRoles.context.name")), "", True], ensure_ascii=False),
     "Ревью, 9б (!1149): отказ при открытии — «Команда (на клиенте)» говорит его ключом на языке читателя, после смены языка — на новом; "
     "negative: не пустое поле и не прежняя команда; сравнение «Новой команды» снято"),
    ('client_command_refused_at_the_follow_clears_the_old_command_and_is_not_asked_again',
     _client(),
     'await (async () => { const f = rc.CELL_FORM;'
     ' globalThis.__fetchReply["/api/llama-command-preview"] = { ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder",'
     ' params: { role: "context" }, tokens: [] };'
     ' board("8192"); f.followBoard(); await until(() => asked().length && !base()); await new Promise((r) => setImmediate(r));'
     ' const refused = [panel.text, base()]; f.followBoard(); f.followBoard(); await new Promise((r) => setImmediate(r)); const again = asked().length;'
     ' globalThis.__fetchReply["/api/llama-command-preview"] = { ok: false, error: "engine id E9 does not exist", tokens: [] };'
     ' board("16384"); f.followBoard(); await until(() => panel.text === "engine id E9 does not exist");'
     ' const sentence = [panel.text, base()];'
     ' globalThis.__fetchReply["/api/llama-command-preview"] = ({ body }) => ({ tokens: ["llama-server", "-c", JSON.parse(body).config.CTX_SIZE] });'
     ' board("2048"); f.followBoard(); await until(() => base() === "llama-server -c 2048");'
     ' return [refused, again, sentence, panel.text.includes("2048"), base()]; })()',
     json.dumps([[en("aliasRoleNoHolder", role=en("aliasRoles.context.name")), ""], 1, ["engine id E9 does not exist", ""], True,
                 "llama-server -c 2048"], ensure_ascii=False),
     "Ревью, 9б (!1149): отказ после смены сохранённой сборки — поле говорит его ключом, прежняя команда 4096 и сравнение сняты; тот же "
     "отказ не спрашивают на каждом чтении доски; отказ без ключа — словами контроллера; успех на новой сборке возвращает сравнение"),
]

# #651 step 5 (the coordinator's variant 1: the form works only on values). The form holds the build's values by alias ID as the board
# says them (`slotValues`), hands them to the Settings tab (valuesNow, putValues), lays their role words over the build for every reader
# of a role (rolesOf — the KV check of the Apply among them), and the Apply sends them as they are, with no field written from them. The
# aliases are made up here: three aliases holding three roles on llama.cpp's one engine ID, which starts from alias commands; the draft's
# KV cache is a role no alias holds.
VALUES_CATALOG = json.dumps({
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "flash-attention", "group": "g", "place": 1, "template": {"type": "boolean"},
         "commands": {"E1": {"on": ["--flash-attn", "on"], "off": ["--flash-attn", "off"]}}},
        {"id": "kv-cache", "group": "g", "place": 2, "template": {"type": "list"},
         "commands": {"E1": {"words": ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], "choices": ["f16", "q8_0"]}}},
        {"id": "context", "group": "g", "place": 3, "template": {"type": "number", "integer": True, "min": 0},
         "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}},
    ],
    "roles": [{"id": "flash-attention", "holder": "flash-attention"}, {"id": "kv-cache", "holder": "kv-cache"},
              {"id": "context", "holder": "context"}, {"id": "draft-kv-cache", "holder": None}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}, {"number": "E2", "engine": "vllm"}],
    "unread": 0,
})
# Three kept cells of machine h1: one on values (its engine ID and its values), one on fields, one whose values the board says as a list.
KEPT_ON_VALUES = (
    'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }], nodes: [{ id: "h1", role: "host", servers: ['
    '{ isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: null, phase: "stopped", model: "model", engineId: "E1",'
    ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/model.gguf" }, slotValues: { context: "8192", "flash-attention": true } },'
    '{ isSlot: true, clientId: "h1", cellId: "c0a1b2c3d", port: null, phase: "stopped", model: "other",'
    ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/other.gguf" } },'
    '{ isSlot: true, clientId: "h1", cellId: "c0a1b2c3e", port: null, phase: "stopped", model: "listed",'
    ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/listed.gguf" }, slotValues: ["8192"] }] }] });')
# The form opened for a new cell of h1 on llama.cpp, a model picked, and its Apply answered with the id the controller gives the cell.
APPLY_ON_VALUES = (
    'globalThis.__withLlama(); st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }] }); ' + OPEN_FORM +
    ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;'
    ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { ok: true, hostId: "h1", cellId: "c3f9a02b1" };')
SAVES = ('const saves = () => calls().filter((c) => c.path === "/api/topology/server-cell/save-config").map((c) => { const b = JSON.parse(c.body);'
         ' return [b.engineId ?? "-", "values" in b ? b.values : "-", "roleWords" in b.config]; });')

PINS += [
    ('fill_holds_the_values_the_board_says_for_the_build',
     KEPT_ON_VALUES + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     '(() => { const f = rc.CELL_FORM; const fill = (id) => { try { rc.fillCellForm("h1", "gpu0", [], id); } catch (e) {} return f.valuesNow(); };'
     ' const onValues = fill("c3f9a02b1"); const own = f.values !== rc.boardCell("c3f9a02b1").slotValues;'
     ' return [onValues, own, f.engine.number, fill("c0a1b2c3d"), fill("c0a1b2c3e"), fill("c3f9a02b1"), fill("")]; })()',
     json.dumps([{"context": "8192", "flash-attention": True}, True, "E1", None, None, {"context": "8192", "flash-attention": True}, None]),
     '#651 шаг 5: форма держит значения сборки по айди алиаса так, как их говорит строка доски (`slotValues`), своей копией; '
     'negative: у сборки на полях, у значений списком и у новой ячейки значений нет (null) — и ничего не остаётся от сборки, '
     'открытой до неё'),
    ('the_values_go_to_the_tab_as_a_copy_and_a_put_tells_the_form',
     '',
     '(() => { const f = rc.CELL_FORM; let heard = 0;'
     ' F({ llamaRemoteEditForm: { dispatchEvent: (event) => { heard += event.type === "change" && event.bubbles ? 1 : 0; return true; } } });'
     ' const given = { context: "4096" }; const put = f.putValues(given); given.context = "1";'
     ' const now = f.valuesNow(); now.context = "2"; const after = f.valuesNow();'
     ' f.putValues(["4096"]); const listed = f.valuesNow(); f.putValues(null); return [put, after, listed, f.valuesNow(), heard]; })()',
     json.dumps([True, {"context": "4096"}, None, None, 3]),
     'вкладка «Настройки» берёт значения формы копией и кладёт свои тоже копией: правка одной стороны не меняет другую; каждая '
     'запись говорит форме «change» (превью, оценка и вкладка читают значения снова); negative: значения списком и null — '
     'форма не держит значений'),
    ('form_build_names_the_engine_id_and_the_values_of_the_cell_form',
     'F({ "tr-RUNNER": { value: "llama-server" } });',
     '(() => { const f = rc.CELL_FORM; f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "8192" };'
     ' const both = rc.formBuild("tr-"); const others = [rc.formBuild("te-"), rc.formBuild()]; both.values.context = "1";'
     ' const held = f.values.context; f.values = null; const idOnly = rc.formBuild("tr-");'
     ' f.engine = { number: "", runner: "" }; f.values = { context: "8192" }; return [others, held, idOnly, rc.formBuild("tr-")]; })()',
     json.dumps([[{}, {}], "8192", {"engineId": "E1"}, {"values": {"context": "8192"}}]),
     'строку сборки формы контроллер строит с её айдишником и её значениями (formBuild): форма tr- говорит оба, копией; '
     'negative: другая форма сборки не держит и не говорит ничего; без значений — без поля значений, без айдишника — без него'),
    ('roles_of_lays_the_role_words_of_the_values_the_form_holds',
     'F({ "tr-RUNNER": { value: "llama-server" } });',
     '(() => { const f = rc.CELL_FORM; const config = { RUNNER: "llama-server", MODEL_FILE: "m/model.gguf" };'
     ' const onFields = f.rolesOf(config) === config; f.values = { context: " 8192 ", "flash-attention": false };'
     ' const unread = f.rolesOf(config); bv.AliasCatalogReader.PAGE.data = { aliases: [] }; const broken = f.rolesOf(config);'
     ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + '; const laid = f.rolesOf(config);'
     ' f.engine = { number: "E7", runner: "llama-server" }; const named = f.aliasesId({ buildId: (said, engine) => `${said}|${engine}` });'
     ' return [onFields, unread, broken, laid, "roleWords" in config, named, f.aliasesId({ buildId: () => null }), f.aliasesId(null)]; })()',
     json.dumps([True, None, None, {"RUNNER": "llama-server", "MODEL_FILE": "m/model.gguf",
                                    "roleWords": {"flash-attention": "false", "kv-cache": None, "context": "8192"}},
                 False, "E7|llama-server", "", ""]),
     'каждый читатель роли читает сборку формы так, как сохранённую сборку на значениях: rolesOf кладёт поверх конфига слова ролей '
     'её значений (AliasRoles.laidOf, `words_of` контроллера) на айдишнике формы (aliasesId: её айдишник и её раннер); конфиг '
     'не тронут; negative: без значений — конфиг как есть; значения есть, а алиасы не прочитаны или ответ не тот — null: роль '
     'не сказать, догадки нет'),
    ('apply_sends_the_values_the_form_holds_as_they_are',
     APPLY_ON_VALUES + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     'await (async () => { ' + SAVES + ' const f = rc.CELL_FORM; const heard = []; f.on("saved", ({ config, values }) => heard.push([config.MODEL_FILE, values]));'
     ' f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "8192", "flash-attention": true };'
     ' const first = await rc.submitRemoteLlamaStart({ confirmed: true }); f.values = null; const second = await rc.submitRemoteLlamaStart({ confirmed: true });'
     ' return [first, second, saves(), heard, toastText()]; })()',
     json.dumps([True, True, [["E1", {"context": "8192", "flash-attention": True}, False], ["E1", "-", False]],
                 [["m/model.gguf", {"context": "8192", "flash-attention": True}], ["m/model.gguf", None]], en("saved")]),
     'Apply отправляет значения формы как есть (#651 шаг 5): контроллер их хранит и не пишет из них ни одного поля; «saved» '
     'говорит вкладке и конфиг, и значения; negative: слова ролей в конфиг сохранения не попадают; без значений — без поля значений'),
    ('values_brought_back_to_the_process_wait_for_nothing',
     SAVED_OVER + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     'await __savedOver(async ({ tab, doc, say, reads, apply }) => { const context = (value) => { rc.CELL_FORM.putValues({ context: value }); tab.sync(doc); };'
     ' context("8192"); await apply(); say(); reads(); say(); context("4096"); await apply(); say(); reads(); say(); }, { engineId: "E1", slotValues: { context: "4096" } })',
     json.dumps([[en("savedAfterRestart"), 0, ""], [en("savedAfterRestart"), 0, ""], [en("saved"), 0, ""], [en("saved"), 0, ""]]),
     "#652: a build kept on values and an engine ID: the values sent and the ID are weighed with the fields, so the value of the process brought back leaves nothing to wait for"),
    ('apply_holding_values_reads_the_aliases_first_and_without_them_says_why',
     APPLY_ON_VALUES,
     'await (async () => { const f = rc.CELL_FORM; f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "8192" };'
     ' globalThis.__fetchReply["/api/aliases"] = { __status: 500, error: "down" };'
     ' const refused = await rc.submitRemoteLlamaStart({ confirmed: true }); const said = toastText(); const first = calls().map((c) => c.path);'
     ' globalThis.__fetchCalls.length = 0; globalThis.__fetchReply["/api/aliases"] = ' + VALUES_CATALOG + ';'
     ' const taken = await rc.submitRemoteLlamaStart({ confirmed: true }); return [refused, said, first, taken, calls().map((c) => c.path)]; })()',
     json.dumps([False, en("bvCatalogUnread"), ["/api/aliases"], True, ["/api/aliases", "/api/topology/server-cell/save-config"]]),
     'форма со значениями сначала читает алиасы: без них роли сборки не сказать, и Apply отказывает словами, почему, — проверка '
     'не пропускается; negative: при отказе ничего не сохраняется; прочитаны — сохранение идёт'),
    ('apply_checks_the_kv_cache_by_the_values_the_form_holds',
     APPLY_ON_VALUES + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     'await (async () => { const f = rc.CELL_FORM; f.engine = { number: "E1", runner: "llama-server" };'
     ' f.values = { "flash-attention": false, "kv-cache": "q8_0" }; const refused = await rc.submitRemoteLlamaStart({ confirmed: true }); const said = toastText();'
     ' f.values = { "flash-attention": true, "kv-cache": "q8_0" }; const taken = await rc.submitRemoteLlamaStart({ confirmed: true });'
     ' const laid = { MODEL_FILE: "m/a.gguf", roleWords: { "flash-attention": "false", "kv-cache": "q8_0" } };'
     ' const direct = rc.cellConfigChecked({ MODEL_FILE: "m/a.gguf" }, "", laid);'
     ' return [refused, said, taken, calls().map((c) => c.path), direct.refused === said, direct.config]; })()',
     json.dumps([False, en("kvCacheNeedsFlash", type="q8_0"), True, ["/api/topology/server-cell/save-config"], True, {"MODEL_FILE": "m/a.gguf"}]),
     'проверка кэша KV при Apply читает роли из значений формы (rolesOf → cellConfigChecked): сжатый кэш V без flash attention в '
     'значениях — отказ словами с типом, хотя поля о нём молчат; negative: с flash attention идёт; конфиг сохранения — свой, '
     'не тот, по которому читали роли'),
]

# #651 step 5.5, the recovery of a build the controller could not restore (`adoptRefused`: its engine ID unknown, its values never sent). The board's row
# says it by `startRefusal` (`buildAdoptRefused`, with the version of the wait); the form is filled with it as the row said it, picks no engine, no model and
# no value for the build, and its recovery save (`saveRecovery`) sends the condition of the wait whole as `cellId` — `{ id, hostId, version }` — with no
# `hostId` and no `recovery` beside it, so a controller of before the condition reads none of it as a plain save. Saved is told only when it was.
PENDING_CELL = (
    'st.setTopology({ ...st.topology, hosts: [{ id: "h1", name: "box-a", ip: "192.0.2.21", gpus: [] }], nodes: [{ id: "h1", role: "host", servers: ['
    '{ isSlot: true, clientId: "h1", cellId: "c22031", port: null, phase: "reserved", model: "", slotConfig: {}, engineId: "E9999", slotValues: null,'
    ' startRefusal: { key: "buildAdoptRefused", version: "v1", error: "The controller could not restore the scout\'s saved configuration." } },'
    '{ isSlot: true, clientId: "h1", cellId: "c3f9a02b1", port: null, phase: "stopped", model: "other", startRefusal: null,'
    ' slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/other.gguf" } }] }] });')
RECOVERED = ('globalThis.__withLlama(); ' + PENDING_CELL + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';'
             ' try { rc.fillCellForm("h1", "gpu0", [], "c22031"); } catch (e) {}'
             ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "m/model.gguf" } }); globalThis.__fetchCalls.length = 0;'
             ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { ok: true, hostId: "h1", cellId: "c22031" };')
CONDITION = '{ id: "c22031", hostId: "h1", version: "v1" }'
SAVE_BODIES = ('const bodies = () => calls().filter((c) => c.path === "/api/topology/server-cell/save-config").map((c) => JSON.parse(c.body));')

PINS += [
    ('fill_of_a_pending_build_holds_its_refusal_and_picks_nothing',
     'globalThis.__withLlama(); ' + PENDING_CELL + ' bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     '(() => { try { rc.fillCellForm("h1", "gpu0", [], "c22031"); } catch (e) {} const f = rc.CELL_FORM;'
     ' return [f.held.hostId, f.held.cellId, f.held.startRefusal?.key ?? null, f.held.startRefusal?.version ?? null, f.engine.number, f.engineId(), f.valuesNow(),'
     ' f.read().MODEL_FILE ?? ""]; })()',
     json.dumps(["h1", "c22031", "buildAdoptRefused", "v1", "", "", None, ""]),
     "#651 5.5: the form filled for a build the controller could not restore holds the row's own wait (its key and its version) and the machine the row said, "
     "and picks nothing for it: not the engine ID the pending request named (E9999), no values, no model; negative: the version is the row's, not made up"),
    ('ordinary_fill_takes_the_wait_off_the_form',
     'globalThis.__withLlama(); ' + PENDING_CELL,
     '(() => { const f = rc.CELL_FORM; const fill = (id) => { try { rc.fillCellForm("h1", "gpu0", [], id); } catch (e) {} return f.held.startRefusal?.version ?? "none"; };'
     ' return [fill("c22031"), fill(""), fill("c22031"), fill("c3f9a02b1")]; })()',
     json.dumps(["v1", "none", "v1", "none"]),
     "#651 5.5: a filling for a new cell or for a build that waits for nothing leaves the form with no wait — a wait held from the filling before must not "
     "stand under another build's Apply; negative: the same build filled again says its wait again"),
    ('recovery_save_sends_the_condition_whole_as_the_cell_id_and_tells_saved_once',
     RECOVERED,
     'await (async () => { ' + SAVE_BODIES + ' const f = rc.CELL_FORM; const heard = []; f.on("saved", ({ config, values }) => heard.push([config.MODEL_FILE, values]));'
     ' f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "4096" };'
     ' const ok = await f.saveRecovery(' + CONDITION + '); const [body] = bodies();'
     ' return [ok, body.cellId, "hostId" in body, "recovery" in body, body.engineId, body.values, heard, f.held.startRefusal, toastText(), SettingsRun.line("c22031")]; })()',
     json.dumps([True, {"id": "c22031", "hostId": "h1", "version": "v1"}, False, False, "E1", {"context": "4096"},
                 [["m/model.gguf", {"context": "4096"}]], None, "", "saved"]),
     "#651 5.5: the recovery save sends `{ id, hostId, version }` whole as `cellId` — no outer `hostId`, no `recovery` — with the engine ID and the values the form "
     "holds as they are; «saved» is told once, with the config and the values sent, and the wait is off the form after it"),
    ('recovery_save_refused_tells_no_saved_and_keeps_the_wait',
     RECOVERED + ' globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { __status: 409, error: "changed", key: "buildRecoveryChanged" };',
     'await (async () => { const f = rc.CELL_FORM; const heard = []; f.on("saved", () => heard.push(1));'
     ' f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "4096" };'
     ' const ok = await f.saveRecovery(' + CONDITION + ');'
     ' return [ok, heard.length, f.held.startRefusal?.version ?? null, toastText()]; })()',
     json.dumps([False, 0, "v1", en("buildRecoveryChanged")]),
     "#651 5.5: a refusal of the recovery (409, the wait changed) is no save: «saved» is not told, the wait stays on the form, and the reader is told in "
     "their language by the key of the answer (not «Error: changed»); negative: the plain save keeps its own words for an answer with no key"),
    ('recovery_save_asks_nothing_of_the_controller_for_a_condition_that_is_not_the_form_s',
     RECOVERED,
     'await (async () => { ' + SAVE_BODIES + ' const f = rc.CELL_FORM; const heard = []; f.on("saved", () => heard.push(1));'
     ' f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "4096" };'
     ' const said = []; for (const condition of [{ id: "c3f9a02b1", hostId: "h1", version: "v1" }, { id: "c22031", hostId: "h2", version: "v1" },'
     ' { id: "c22031", hostId: "h1", version: "" }, { id: "c22031", hostId: "h1" }, null, "c22031"]) { said.push(await f.saveRecovery(condition)); said.push(toastText()); }'
     ' return [said, calls().length, heard.length]; })()',
     json.dumps([[False, en("buildRecoveryChanged")] * 6, 0, 0]),
     "#651 5.5: a condition that is not the filled build's (another cell, another machine, no version, none, a bare id) is refused on the page with the words of "
     "the changed build: nothing is sent and no plain save stands in for it"),
    ('plain_save_of_a_pending_build_sends_its_id_as_a_string_and_no_wait',
     RECOVERED,
     'await (async () => { ' + SAVE_BODIES + ' const f = rc.CELL_FORM; f.engine = { number: "E1", runner: "llama-server" }; f.values = { context: "4096" };'
     ' const ok = await f.save({ confirmed: true }); const [body] = bodies(); return [ok, body.cellId, "hostId" in body, "recovery" in body]; })()',
     json.dumps([True, "c22031", False, False]),
     "#651 5.5: the plain save keeps the cell's id as a string and carries no condition (the controller reads that body as before); only `saveRecovery` sends the object"),
]

# #651 step 5, the form's readers of a role (the coordinator's variant 1, point 6: «оценка памяти берёт окно, слоты, KV и пакет из значений;
# после переноса роли на другой алиас оценка следует за ролью»). A model of 32 layers with 8 KV heads of 128; the form's fields as a move
# left them (a window of 131072 in f16 over 3 slots, batches of 256, the layer split) and the values the form holds by alias ID. Two aliases
# can hold the window, «context» and «window»: ESTIMATE_MOVED carries the role from the first to the second. The figures on values are those
# of a stored build with the same words (CellFields.ofConfig, held to the controller by contract/llama_memory.json).
ESTIMATE_META = {"blockCount": 32, "headCount": 32, "headCountKv": 8, "embeddingLength": 4096, "keyLength": 128, "valueLength": 128,
                 "contextLength": 32768}
_NUMBER = {"type": "number", "integer": True, "min": 0}
_ESTIMATE = {
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "context", "group": "g", "place": 1, "template": _NUMBER, "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}},
        {"id": "window", "group": "g", "place": 2, "template": _NUMBER, "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}},
        {"id": "kv-cache", "group": "g", "place": 3, "template": {"type": "list"},
         "commands": {"E1": {"words": ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], "choices": ["f16", "q8_0"]}}},
        {"id": "parallel", "group": "g", "place": 4, "template": _NUMBER, "commands": {"E1": {"words": ["--parallel", "{v}"]}}},
        {"id": "batch", "group": "g", "place": 5, "template": _NUMBER, "commands": {"E1": {"words": ["--batch-size", "{v}"]}}},
        {"id": "ubatch", "group": "g", "place": 6, "template": _NUMBER, "commands": {"E1": {"words": ["--ubatch-size", "{v}"]}}},
        {"id": "split", "group": "g", "place": 7, "template": {"type": "list"},
         "commands": {"E1": {"words": ["--split-mode", "{v}"], "choices": ["layer", "tensor", "row"]}}},
        {"id": "share", "group": "g", "place": 8, "template": {"type": "number", "min": 0},
         "commands": {"E2": {"words": ["--gpu-memory-utilization", "{v}"]}}},
        {"id": "tp", "group": "g", "place": 9, "template": _NUMBER, "commands": {"E2": {"words": ["--tensor-parallel-size", "{v}"]}}},
    ],
    "roles": [{"id": "context", "holder": "context"}, {"id": "kv-cache", "holder": "kv-cache"}, {"id": "parallel", "holder": "parallel"},
              {"id": "batch", "holder": "batch"}, {"id": "ubatch", "holder": "ubatch"}, {"id": "gpu-split-mode", "holder": "split"},
              {"id": "gpu-memory", "holder": "share"}, {"id": "tensor-parallel", "holder": "tp"}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}, {"number": "E2", "engine": "vllm", "fromCommands": True}],
    "unread": 0,
}
ESTIMATE_CATALOG = json.dumps(_ESTIMATE)
ESTIMATE_MOVED = json.dumps({**_ESTIMATE, "roles": [{**role, "holder": "window"} if role["id"] == "context" else role
                                                    for role in _ESTIMATE["roles"]]})
TWO_CARDS = json.dumps([{"index": 0, "name": "Card A", "memoryTotalMiB": 24576, "memoryFreeMiB": 24000, "memoryUsedMiB": 576},
                        {"index": 1, "name": "Card B", "memoryTotalMiB": 32768, "memoryFreeMiB": 32000, "memoryUsedMiB": 768}])
ESTIMATE_FORM = (
    'globalThis.__withLlama(); st.setState({ ...st.state, models: [{ path: "m/model.gguf", sizeGb: 4, ggufMeta: ' + json.dumps(ESTIMATE_META) + ' }] });'
    ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-CTX_SIZE": { value: "131072" },'
    ' "tr-CACHE_TYPE_K": { value: "f16" }, "tr-CACHE_TYPE_V": { value: "f16" }, "tr-PARALLEL": { value: "3" }, "tr-BATCH_SIZE": { value: "256" },'
    ' "tr-UBATCH_SIZE": { value: "256" }, "tr-SPLIT_MODE": { value: "layer" } });'
    ' globalThis.__estimateValues = { context: "4096", window: "16384", "kv-cache": "q8_0", parallel: "1", batch: "1024", ubatch: "512", split: "tensor" };'
    ' globalThis.__memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);')
ON_VALUES = 'f.engine = { number: "E1", runner: "llama-server" }; f.values = { ...globalThis.__estimateValues };'

PINS += [
    ('the_estimate_reads_the_window_slots_cache_and_batches_of_the_values_by_role',
     ESTIMATE_FORM,
     '(() => { const mm = globalThis.__memory; const f = rc.CELL_FORM; const r = (v) => (v === null ? null : Math.round(v * 1e4) / 1e4);'
     ' const row = { ggufMeta: st.state.models[0].ggufMeta };'
     ' const fig = () => { const split = mm.offloadSplit("tr-"); return [r(mm.estimateKvCacheGb(row, "tr-")), r(mm.estimateBatchBuffersGb(row, "tr-")),'
     ' r(mm.cellModelOf("tr-")?.kvGb ?? null), split.known, split.partial]; };'
     ' const onFields = fig(); ' + ON_VALUES + ' const unread = fig();'
     ' bv.AliasCatalogReader.PAGE.data = ' + ESTIMATE_CATALOG + '; const onValues = fig();'
     ' bv.AliasCatalogReader.PAGE.data = ' + ESTIMATE_MOVED + '; const moved = fig();'
     ' delete f.values.batch; delete f.values.ubatch; const unset = fig();'
     ' return [onFields, unread, onValues, moved, unset, calls().length]; })()',
     json.dumps([[16.0313, 0.1641, 16.0313, True, True], [0, None, None, False, False], [0.2656, 0.3438, 0.2656, True, True],
                 [1.0625, 0.3438, 1.0625, True, True], [1.0625, None, 1.0625, False, False], 0]),
     'оценка памяти формы берёт окно, слоты, KV и пакеты из значений, которые держит форма (#651 шаг 5): 4096 в q8_0 на один слот, '
     'пакеты 1024/512 — как у сохранённой сборки с теми же словами; роль окна перешла к другому алиасу — оценка за ней (16384); '
     'negative: поля, оставленные переездом (131072 в f16 на три слота), не читает никто; без значений — поля как были; значения '
     'есть, алиасы не прочитаны — оценки нет (0 и null — «не знаю», не догадка), деление слоёв не заявлено (known false: на '
     'машине без карт иначе было бы «всё в RAM»), и сама оценка ничего не спрашивает'),
    ('the_split_of_the_cards_reads_the_values_the_form_holds_by_role',
     ESTIMATE_FORM + ' rc.CELL_FORM.held.gpus = ' + TWO_CARDS + ';',
     '(() => { const mm = globalThis.__memory; const f = rc.CELL_FORM; const box = { innerHTML: "", querySelectorAll: () => [], querySelector: () => null };'
     ' globalThis.__fields["tr-computeTarget"] = box;'
     ' const lit = () => { mm.refreshComputeTarget("tr-"); return (box.innerHTML.match(/compute-split-btn on" data-split="(\\w+)"/) || [])[1] ?? null; };'
     ' const said = () => [mm.placementFacts("tr-").mode, lit()];'
     ' const onFields = said(); ' + ON_VALUES + ' const model = Object.keys(mm.placementFacts("tr-").model).length;'
     ' const map = { innerHTML: "", querySelectorAll: () => [], querySelector: () => null, addEventListener() {} };'
     ' const mounted = () => { try { return mm.mountPlacementMap("tr-", map); } catch (e) { return "threw"; } };'
     ' mm.refreshComputeTarget("tr-"); const unread = [model, box.innerHTML.includes("compute-split-btn"), mounted()];'
     ' bv.AliasCatalogReader.PAGE.data = ' + ESTIMATE_CATALOG + '; const onValues = [...said(), mounted()];'
     ' f.values = { ...globalThis.__estimateValues, split: "" }; return [onFields, unread, onValues, said()]; })()',
     json.dumps([["layer", "layer"], [0, False, False], ["tensor", "tensor", True], ["layer", None]]),
     'раскладка по картам и плитка режима читают режим деления из значений формы по роли `gpu-split-mode`: tensor, хотя поле '
     'говорит layer; negative: без значений — поле; значение роли не задано — ни один режим плитки не горит, раскладка слоями; '
     'алиасы не прочитаны — раскладке нечего класть, плитки режима нет и карта раскладки не встаёт'),
    ('the_share_of_the_cards_reads_the_values_the_form_holds_by_role',
     'globalThis.__withVllm(); rc.CELL_FORM.held.gpus = ' + TWO_CARDS + ';'
     ' st.setState({ ...st.state, artifacts: [{ path: "omni-awq", sizeGb: 25.66 }] });'
     ' F({ "tr-RUNNER": { value: "vllm" }, "tr-TENSOR_PARALLEL": { value: "1" }, "tr-GPU_MEMORY_UTILIZATION": { value: "0.5" }, "tr-ENV": { value: "" },'
     ' "tr-VLLM_MODEL": { value: "omni-awq" } });'
     ' globalThis.__memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);',
     '(() => { const mm = globalThis.__memory; const f = rc.CELL_FORM; const r = (v) => (v === null ? null : Math.round(v * 100) / 100);'
     ' const share = () => { const p = mm.CardShare.of("tr-"); return p ? [p.tp, p.util, p.indexes, p.weightsGb] : null; };'
     ' const onFields = [share(), r(mm.computeFitRuntimeGb("tr-"))]; f.engine = { number: "E2", runner: "vllm" }; f.values = { tp: "2", share: "0.8" };'
     ' const unread = [share(), r(mm.computeFitRuntimeGb("tr-"))]; bv.AliasCatalogReader.PAGE.data = ' + ESTIMATE_CATALOG + ';'
     ' return [onFields, unread, [share(), r(mm.computeFitRuntimeGb("tr-"))]]; })()',
     json.dumps([[[1, 0.5, [0], 25.66], 12], [None, None], [[2, 0.8, [0, 1], 25.66], 38.4]]),
     'доля карт движка с долей (vLLM) читает число карт и долю из значений формы по ролям: две карты по 0.8 — 38.4 ГБ, хотя поля '
     'говорят одну карту по 0.5; negative: без значений — поля; алиасы не прочитаны — доли нет и цифра «не знаю» (null), не размер '
     'модели из библиотеки (25.66)'),
    ('the_bar_says_the_aliases_unread_and_the_ram_plan_is_asked_by_the_values',
     ESTIMATE_FORM,
     'await (async () => { const mm = globalThis.__memory; const rp = await import(pathToFileURL(process.env.JS_ROOT + "/ram-plan.js").href);'
     ' const f = rc.CELL_FORM; const bar = { innerHTML: "" }; globalThis.__fields["tr-asideVramBar"] = bar; const asked = [];'
     ' rp.RamPlanAsk.forms.set("tr-", { planFor: (config) => { asked.push(config); return null; }, answer: null });'
     ' const draw = () => { bar.innerHTML = ""; mm.refreshAsidePanels("tr-"); return [asked.length, bar.innerHTML.includes(' + json.dumps(en("bvCatalogReading")) + '),'
     ' bar.innerHTML.includes(' + json.dumps(en("bvCatalogUnread")) + ')]; };'
     ' try { ' + ON_VALUES + ' bv.AliasCatalogReader.PAGE.asking = new Promise(() => {}); const reading = draw();'
     ' bv.AliasCatalogReader.PAGE.asking = null; const failed = draw();'
     ' bv.AliasCatalogReader.PAGE.data = ' + ESTIMATE_CATALOG + '; draw(); const laid = asked.at(-1); f.values = null; draw(); const onFields = asked.at(-1);'
     ' return [reading, failed, laid.roleWords, laid.CTX_SIZE, "roleWords" in onFields, onFields.CTX_SIZE, calls().length];'
     ' } finally { rp.RamPlanAsk.forms.delete("tr-"); } })()',
     json.dumps([[0, True, False], [0, False, True],
                 {"context": "4096", "kv-cache": "q8_0", "parallel": "1", "batch": "1024", "ubatch": "512", "gpu-split-mode": "tensor"},
                 "131072", False, "131072", 0]),
     'полоса памяти формы со значениями и непрочитанными алиасами говорит словами, что алиасы читаются, а после отказа — что их не '
     'прочитать; план RAM тогда не спрашивается; прочитаны — контроллер спрошен о сборке со словами её ролей (их читает BuildRoles, '
     'поля остаются как есть); negative: без значений — вопрос о полях, без слов ролей; ничего не ушло в сеть'),
    ('fill_holds_the_values_before_the_form_is_drawn_and_reads_the_aliases_they_need',
     KEPT_ON_VALUES + ' globalThis.__withLlama();',
     'await (async () => { const f = rc.CELL_FORM; const seen = []; let heard = 0;'
     ' f.rolesOf = function (config) { seen.push(JSON.stringify(this.values)); return rc.CellForm.prototype.rolesOf.call(this, config); };'
     ' F({ "tr-modelInsight": { innerHTML: "" }, "tr-RUNNER": { value: "" },'
     ' llamaRemoteEditForm: { dispatchEvent: (event) => { heard += event.type === "change" ? 1 : 0; return true; }, addEventListener() {} } });'
     ' globalThis.__fetchReply["/api/aliases"] = ' + VALUES_CATALOG + ';'
     ' const fill = async (id, runner = "") => { seen.length = 0; globalThis.__fetchCalls.length = 0; globalThis.__fields["tr-RUNNER"].value = runner;'
     ' try { rc.fillCellForm("h1", "gpu0", [], id); } catch (e) {} const read = [[...new Set(seen)], calls().filter((c) => c.path === "/api/aliases").length];'
     ' const before = heard; for (let i = 0; i < 20; i += 1) await Promise.resolve(); return [...read, heard - before, f.engineId()]; };'
     ' try { const onFields = await fill("c0a1b2c3d"); const onValues = await fill("c3f9a02b1", "vllm"); const again = await fill("c3f9a02b1");'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); globalThis.__fetchReply["/api/aliases"] = { __status: 500, error: "down" };'
     ' const failed = await fill("c3f9a02b1"); return [onFields, onValues, again, failed]; } finally { delete f.rolesOf; } })()',
     json.dumps([[["null"], 0, 0, ""], [['{"context":"8192","flash-attention":true}'], 1, 1, "E1"],
                 [['{"context":"8192","flash-attention":true}'], 0, 0, "E1"], [['{"context":"8192","flash-attention":true}'], 1, 1, "E1"]]),
     'заполнение формы держит значения сборки раньше, чем что-то рисует: каждый читатель роли во время заполнения видит значения этой '
     'сборки, не прошлой и не пустоту; алиасы не прочитаны — форма спрашивает их один раз и говорит своим слушателям «change», когда '
     'ответ пришёл — и когда не пришёл (полоса скажет, что алиасы не прочитать); айди сборки — на раннере её конфига, хотя форма '
     'до заполнения стояла на другом; negative: сборка на полях без прочитанных алиасов и сборка с прочитанными — ничего не '
     'спрашивается и слушатели не дёргаются'),
    ('a_change_of_the_whole_build_draws_the_compute_target_again',
     KEPT_ON_VALUES + ' globalThis.__withLlama(); bv.AliasCatalogReader.PAGE.data = ' + VALUES_CATALOG + ';',
     '(() => { const heard = []; const was = rc.CELL_FORM.wired; rc.CELL_FORM.wired = false;'
     ' const form = { dispatchEvent: () => true, addEventListener: (kind, fn) => { if (kind === "change") heard.push(fn); } };'
     ' const box = { innerHTML: "", querySelectorAll: () => [], querySelector: () => null };'
     ' F({ llamaRemoteEditForm: form, "tr-computeTarget": box });'
     ' try { try { rc.fillCellForm("h1", "gpu0", [], "c3f9a02b1"); } catch (e) {}'
     ' const drawn = (target) => { box.innerHTML = ""; for (const fn of heard) { try { fn({ target, currentTarget: form }); } catch (e) {} } return box.innerHTML !== ""; };'
     ' return [heard.length, drawn(form), drawn({ id: "tr-CTX_SIZE" }), drawn({ id: "tr-DEVICE" })]; } finally { rc.CELL_FORM.wired = was; } })()',
     json.dumps([1, True, False, True]),
     'смена сборки целиком — значения положены вкладкой или пришли алиасы — рисует плитку вычислителя заново: её режим деления и '
     'раскладка читают значения; negative: правка поля, которого плитка не читает, её не рисует; правка устройства рисует, как раньше'),
]

# #651 step 5, P4 (the coordinator's variant 1, points 3 and 6): a writer of the form writes a build on values into its values, never into
# the fields its move left: a role into the value of the alias that holds it on the build's engine ID, an advice by the one rule of advice.
# The aliases are made up: the draft's type and its layers are roles held by aliases of other names, the depth is no role, and no engine
# ID names a field of an alias (`aliasFields`): the values do not go through fields.
_DRAFT = {
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "spec", "group": "g", "place": 1, "template": {"type": "text"}, "commands": {"E1": {"words": ["--spec-type", "{v}"]}}},
        {"id": "draft-gpu", "group": "g", "place": 2, "template": _NUMBER, "commands": {"E1": {"words": ["--gpu-layers-draft", "{v}"]}}},
        {"id": "draft-tokens", "group": "g", "place": 3, "template": _NUMBER, "commands": {"E1": {"words": ["--spec-draft-n-max", "{v}"]}}},
    ],
    "roles": [{"id": "draft-type", "holder": "spec"}, {"id": "draft-layers", "holder": "draft-gpu"}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}],
    "unread": 0,
}
DRAFT_CATALOG = json.dumps(_DRAFT)
# The role of the draft's type held by an alias with no command on E1: no alias holds it on the build's engine ID.
DRAFT_TYPE_UNHELD = json.dumps({**_DRAFT, "aliases": [{**alias, "commands": {}} if alias["id"] == "spec" else alias
                                                      for alias in _DRAFT["aliases"]]})
# The type's alias a closed list on E1 that does not name the type of a DFlash file: its holder refuses the word.
DRAFT_TYPE_LISTED = json.dumps({**_DRAFT, "aliases": [
    {**alias, "template": {"type": "list"}, "commands": {"E1": {"words": ["--spec-type", "{v}"], "choices": ["draft-mtp", "none"]}}}
    if alias["id"] == "spec" else alias for alias in _DRAFT["aliases"]]})
DRAFT_FORM = (
    'globalThis.__withLlama(); st.setState({ ...st.state, artifacts: [], models: [{ path: "x/q4/m.gguf", suggestedDraft: "x/default/dflash-x.gguf" },'
    ' { path: "x/default/dflash-x.gguf", ggufMeta: { specBlockSize: 16 } }, { path: "p/q4/m.gguf" }] });'
    ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "x/q4/m.gguf", dataset: {} },'
    ' "tr-SPEC_DRAFT_MODEL_FILE": { value: "old.gguf", dataset: {} }, "tr-SPEC_TYPE": { value: "stale", dataset: {} },'
    ' "tr-SPEC_ENABLED": { checked: false, closest: () => null }, "tr-SPEC_DRAFT_N_MAX": { value: "", dataset: {} },'
    ' "tr-SPEC_DRAFT_N_GPU_LAYERS": { value: "", dataset: {} } });'
    ' globalThis.__form = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);'
    ' rc.CELL_FORM.engine = { number: "E1", runner: "llama-server" };')
# A pick of the model as the form makes it, with the build's values `values` and the draft field holding `draft` before it; then what it
# left: the values, the fields the move left (never written), the draft file, the switch, the values the line is asked with, and what the
# speculation names — the advice not written, the roles no alias holds.
DRAFT_PICK = ('const pick = (values, draft = "old.gguf", model = "x/q4/m.gguf") => { rc.CELL_FORM.values = values; const g = globalThis.__fields;'
              ' g["tr-SPEC_DRAFT_MODEL_FILE"].value = draft; g["tr-SPEC_ENABLED"].checked = false; g["tr-MODEL_FILE"].value = model;'
              ' try { globalThis.__form.maybeAutofillModelHelpersPfx("tr-"); } catch (e) { /* the insight panels */ }'
              ' const spec = globalThis.__form.FormSpeculation.of("tr-");'
              ' return [rc.CELL_FORM.valuesNow(), [g["tr-SPEC_TYPE"].value, g["tr-SPEC_DRAFT_N_MAX"].value, g["tr-SPEC_DRAFT_N_GPU_LAYERS"].value],'
              ' g["tr-SPEC_DRAFT_MODEL_FILE"].value, g["tr-SPEC_ENABLED"].checked, rc.formBuild("tr-").values ?? null,'
              ' spec.unplaced.map((one) => one.why), spec.unheld ?? null, spec.refused ?? null]; };')
_DFLASH = "draft-dflash"
_PLACED = {"spec": _DFLASH, "draft-gpu": "999", "draft-tokens": "15"}

PINS += [
    ('the_pick_of_a_draft_writes_its_type_depth_and_layers_into_the_values_by_role',
     DRAFT_FORM + ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_CATALOG + ';',
     '(() => { ' + DRAFT_PICK +
     ' const placed = pick({}); const advised = { ...rc.CELL_FORM.advised }; const over = pick({ "draft-tokens": "7", temperature: "0.7" });'
     ' const kept = pick({ "draft-tokens": "7", "draft-gpu": "20" }, "x/default/dflash-x.gguf");'
     ' rc.CELL_FORM.advised = { "draft-tokens": "4" }; const ours = pick({ "draft-tokens": "4" }, "x/default/dflash-x.gguf");'
     ' const none = pick({ spec: "draft-mtp", "draft-gpu": "999", "draft-tokens": "15" }, "old.gguf", "p/q4/m.gguf");'
     ' return { placed, advised, over, kept, ours, none }; })()',
     json.dumps({
         "placed": [_PLACED, ["stale", "", ""], "x/default/dflash-x.gguf", True, _PLACED, [], [], []],
         "advised": {"draft-tokens": "15"},
         "over": [{**_PLACED, "temperature": "0.7"}, ["stale", "", ""], "x/default/dflash-x.gguf", True,
                  {**_PLACED, "temperature": "0.7"}, [], [], []],
         "kept": [{"draft-tokens": "7", "draft-gpu": "20", "spec": _DFLASH}, ["stale", "", ""], "x/default/dflash-x.gguf", True,
                  {"draft-tokens": "7", "draft-gpu": "20", "spec": _DFLASH}, [], [], []],
         "ours": [{"draft-tokens": "15", "spec": _DFLASH}, ["stale", "", ""], "x/default/dflash-x.gguf", True,
                  {"draft-tokens": "15", "spec": _DFLASH}, [], [], []],
         "none": [{"draft-tokens": "15"}, ["stale", "", ""], "", False, {"draft-tokens": "15"}, [], [], []],
     }),
     '#651 шаг 5, P4 (вариант 1, пункт 6): выбор файла черновика у сборки на значениях пишет тип черновика и его слои в значения '
     'алиасов, которые держат роли на айдишнике сборки, а глубину — по правилу совета; строку спрашивают с этими значениями; '
     'negative: поля, что оставил перенос, не пишутся; тот же черновик — глубина, которую задал человек, и его слои остаются, '
     'а глубину, что форма вписала сама, форма пишет заново; чужое значение сборки остаётся; модель без черновика снимает '
     'тип и слои из значений, а глубину не трогает, как у сборки на полях'),
    ('a_pick_names_a_role_no_alias_holds_on_the_build_s_engine_id_and_writes_it_nowhere',
     DRAFT_FORM + ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_TYPE_UNHELD + ';',
     'await (async () => { ' + DRAFT_PICK + ' const unheld = pick({}); const none = pick({}, "old.gguf", "p/q4/m.gguf");'
     ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_TYPE_LISTED + '; const refused = pick({});'
     ' const cc = await import(pathToFileURL(process.env.JS_ROOT + "/cell-config.js").href);'
     ' const roles = (runner) => Object.keys(cc.ModelPick.speculation({ held: "x/default/dflash-x.gguf", runner, draftChanged: true }).roles);'
     ' return [unheld, none, refused, roles(globalThis.__llamaRow), roles({ id: "strata", llamaConfig: false })]; })()',
     json.dumps([[{"draft-gpu": "999", "draft-tokens": "15"}, ["stale", "", ""], "x/default/dflash-x.gguf", False,
                  {"draft-gpu": "999", "draft-tokens": "15"}, [], ["draft-type"], []],
                 [{}, ["stale", "", ""], "", False, {}, [], [], []],
                 [{"draft-gpu": "999", "draft-tokens": "15"}, ["stale", "", ""], "x/default/dflash-x.gguf", True,
                  {"draft-gpu": "999", "draft-tokens": "15"}, [], [], [{"role": "draft-type", "word": "draft-dflash"}]],
                 ["draft-type", "draft-layers"], []]),
     'роль типа черновика не держит ни один алиас на айдишнике сборки: выбор черновика тип никуда не пишет и называет роль; '
     'переключатель не трогает — как у сборки на полях без поля типа; алиас типа — закрытый список без типа файла: тип не '
     'записан и назван со словом; negative: тип не уходит в поле SPEC_TYPE; модель без черновика ничего не называет; роли '
     'черновика — у сборки llama.cpp, движок не llama.cpp (Strata) их не получает'),
    ('a_pick_on_values_waits_for_the_aliases_and_writes_when_they_come',
     DRAFT_FORM,
     'await (async () => { ' + DRAFT_PICK +
     ' const reader = bv.AliasCatalogReader.PAGE; let asked = 0; let answer = null;'
     ' reader.read = () => { asked += 1; return new Promise((resolve) => { answer = resolve; }); };'
     ' try { const unread = pick({}); const before = asked;'
     ' reader.data = ' + DRAFT_CATALOG + '; answer(reader.data); for (let i = 0; i < 20; i += 1) await Promise.resolve();'
     ' const g = globalThis.__fields;'
     ' return [unread[0], unread[5], before, rc.CELL_FORM.valuesNow(), [g["tr-SPEC_TYPE"].value, g["tr-SPEC_DRAFT_N_MAX"].value], g["tr-SPEC_ENABLED"].checked]; }'
     ' finally { delete reader.read; } })()',
     json.dumps([{}, ["unread"], 1, _PLACED, ["stale", ""], True]),
     'алиасы не прочитаны: выбор черновика ничего не пишет ни в значения, ни в поля, называет совет непрочитанным и просит алиасы '
     'один раз; пришли — форма пишет тип, слои и глубину в значения, как при выборе'),
    ('the_switch_of_the_speculation_writes_the_draft_type_into_the_values',
     DRAFT_FORM + ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_CATALOG + ';',
     '(() => { const g = globalThis.__fields; g["tr-SPEC_DRAFT_MODEL_FILE"].value = "x/default/dflash-x.gguf";'
     ' rc.CELL_FORM.values = { spec: "draft-dflash", "draft-tokens": "15" };'
     ' const off = (g["tr-SPEC_ENABLED"].checked = false, globalThis.__form.FormSpeculation.switch("tr-", false), rc.CELL_FORM.valuesNow());'
     ' const on = (g["tr-SPEC_ENABLED"].checked = true, globalThis.__form.FormSpeculation.switch("tr-", true), rc.CELL_FORM.valuesNow());'
     ' rc.CELL_FORM.values = null; g["tr-SPEC_TYPE"].value = "draft-dflash";'
     ' const fields = (globalThis.__form.FormSpeculation.switch("tr-", false), g["tr-SPEC_TYPE"].value);'
     ' return [off, on, g["tr-SPEC_TYPE"].value === "none" ? "field" : "kept", fields]; })()',
     json.dumps([{"spec": "none", "draft-tokens": "15"}, {"spec": _DFLASH, "draft-tokens": "15"}, "field", "none"]),
     'переключатель спекуляции у сборки на значениях пишет тип черновика в значение алиаса роли: выкл — «none», вкл — тип '
     'файла, который держит поле; negative: поле SPEC_TYPE не пишется; у сборки на полях переключатель пишет поле, как раньше'),
    ('the_insight_names_a_draft_role_the_build_s_aliases_do_not_take',
     DRAFT_FORM + ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_TYPE_UNHELD + ';',
     '(() => { ' + DRAFT_PICK + ' const box = { innerHTML: "" }; globalThis.__fields["tr-modelInsight"] = box; pick({});'
     ' const lines = [...box.innerHTML.matchAll(/data-t="cell-remote-draft-role" data-t-state="([a-z]+)">([^<]*)</g)].map((m) => [m[1], m[2]]);'
     ' const said = rc.CELL_FORM.unwrittenWords({ unread: false, unheld: [], refused: [{ role: "draft-layers", word: "all" }], id: "E1" });'
     ' return [lines, said]; })()',
     json.dumps([[["unheld", en("bvRoleUnheld", id="E1", role=en("aliasRoles.draft-type.name"))]],
                 en("bvRoleRefused", id="E1", word="all", role=en("aliasRoles.draft-layers.name"))]),
     'подсказка модели называет роль черновика, которую не держит ни один алиас айдишника сборки, — там же, где глубину; '
     'слово, которое алиас роли не берёт, названо со словом и айдишником'),
    ('the_switch_on_values_goes_back_while_the_aliases_are_unread_and_names_a_type_no_alias_takes',
     KEPT_ON_VALUES + ' globalThis.__withLlama();',
     '(() => { const heard = []; const was = rc.CELL_FORM.wired; rc.CELL_FORM.wired = false;'
     ' const sw = { checked: true, closest: () => null, addEventListener: (kind, fn) => { if (kind === "change") heard.push(fn); } };'
     ' F({ "tr-SPEC_ENABLED": sw, "tr-SPEC_DRAFT_MODEL_FILE": { value: "", dataset: {} } });'
     ' rc.CELL_FORM.advised = { "draft-tokens": "4" };'
     ' try { try { rc.fillCellForm("h1", "gpu0", [], "c3f9a02b1"); } catch (e) {} const advised = { ...rc.CELL_FORM.advised };'
     ' globalThis.__fields["tr-SPEC_DRAFT_MODEL_FILE"].value = "x/default/dflash-x.gguf";'
     ' const press = (on) => { globalThis.__fields.toast.textContent = ""; sw.checked = on; for (const fn of heard) fn({ target: sw });'
     ' return [sw.checked, toastText(), rc.CELL_FORM.valuesNow()]; };'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); const unread = press(false);'
     ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_TYPE_UNHELD + '; const unheld = press(true);'
     ' bv.AliasCatalogReader.PAGE.data = ' + DRAFT_CATALOG + '; const placed = press(false);'
     ' return [heard.length, advised, unread, unheld, placed]; } finally { rc.CELL_FORM.wired = was; } })()',
     json.dumps([1, {}, [True, en("bvCatalogUnread"), {"context": "8192", "flash-attention": True}],
                 [True, en("bvRoleUnheld", id="E1", role=en("aliasRoles.draft-type.name")), {"context": "8192", "flash-attention": True}],
                 [False, "", {"context": "8192", "flash-attention": True, "spec": "none"}]]),
     'переключатель спекуляции у сборки на значениях: алиасы не прочитаны — переключатель возвращается назад и говорит почему, '
     'значения те же; тип не держит ни один алиас — тип назван, значения те же; держит — выкл пишет «none» в значение его алиаса; '
     'заполнение формы другой сборкой забывает, что совет формы вписал в прошлую'),
]

# #651 step 5, P4b (the coordinator's variant 1, point 3): the placement of a build on values — the split tile, the compute tiles, the map
# of the cards and RAM — reads its roles in the values the form holds and writes them into the values of the aliases that hold them, through
# one hand of the form (memory.js PlacementForm); the cards, the layers, the place's threads and the margins stay fields. The aliases are made
# up: eight aliases of other names hold the eight roles of a placement on llama.cpp's one engine ID. The fields the move left for the way back
# say another build: they are never read, nor written.
_PLACE = {
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "split", "group": "g", "place": 1, "template": {"type": "list"},
         "commands": {"E1": {"words": ["--split-mode", "{v}"], "choices": ["layer", "tensor", "row"]}}},
        {"id": "props", "group": "g", "place": 2, "template": {"type": "text"}, "commands": {"E1": {"words": ["--tensor-split", "{v}"]}}},
        {"id": "main", "group": "g", "place": 3, "template": _NUMBER, "commands": {"E1": {"words": ["--main-gpu", "{v}"]}}},
        {"id": "kvoff", "group": "g", "place": 4, "template": {"type": "boolean"},
         "commands": {"E1": {"on": ["--kv-offload"], "off": ["--no-kv-offload"]}}},
        {"id": "thr", "group": "g", "place": 5, "template": _NUMBER, "commands": {"E1": {"words": ["--threads", "{v}"]}}},
        {"id": "thrb", "group": "g", "place": 6, "template": _NUMBER, "commands": {"E1": {"words": ["--threads-batch", "{v}"]}}},
        {"id": "ncmoe", "group": "g", "place": 7, "template": _NUMBER, "commands": {"E1": {"words": ["--n-cpu-moe", "{v}"]}}},
        {"id": "cmoe", "group": "g", "place": 8, "template": {"type": "boolean"}, "commands": {"E1": {"on": ["--cpu-moe"]}}},
        {"id": "batch", "group": "g", "place": 9, "template": _NUMBER, "commands": {"E1": {"words": ["--batch-size", "{v}"]}}},
    ],
    "roles": [{"id": "gpu-split-mode", "holder": "split"}, {"id": "gpu-split-proportions", "holder": "props"},
              {"id": "primary-gpu", "holder": "main"}, {"id": "kv-offload", "holder": "kvoff"}, {"id": "threads", "holder": "thr"},
              {"id": "batch-threads", "holder": "thrb"}, {"id": "expert-layers-in-ram", "holder": "ncmoe"},
              {"id": "all-experts-in-ram", "holder": "cmoe"}, {"id": "batch", "holder": "batch"}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}],
    "unread": 0,
}
PLACE_CATALOG = json.dumps(_PLACE)
# The split's alias with no command on E1: no alias holds the role `gpu-split-proportions` on the build's engine ID.
PLACE_NO_PROPS = json.dumps({**_PLACE, "aliases": [{**alias, "commands": {}} if alias["id"] == "props" else alias for alias in _PLACE["aliases"]]})
# The form of a cell of a machine with two cards of 24 and 32 GB and 8 cores, on llama.cpp's engine ID E1, a model of 32 layers picked; the
# fields the move left say a row split of 1:1, the KV cache on the cards, 2 expert layers in RAM and 5 threads.
PLACE_FORM = (
    'globalThis.__withLlama(); st.setState({ ...st.state, models: [{ path: "m/model.gguf", sizeGb: 4, ggufMeta: ' + json.dumps(ESTIMATE_META) + ' }] });'
    ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "m/model.gguf" }, "tr-N_GPU_LAYERS": { value: "auto" },'
    ' "tr-DEVICE": { value: "" }, "tr-PLACE_THREADS": { value: "1" }, "tr-FIT": { type: "checkbox", checked: true }, "tr-FIT_TARGET": { value: "" },'
    ' "tr-SPLIT_MODE": { value: "row" }, "tr-TENSOR_SPLIT": { value: "1,1" }, "tr-MAIN_GPU": { value: "" },'
    ' "tr-KV_OFFLOAD": { type: "checkbox", checked: true }, "tr-THREADS": { value: "5" }, "tr-THREADS_BATCH": { value: "5" },'
    ' "tr-N_CPU_MOE": { value: "2" }, "tr-CPU_MOE": { type: "checkbox", checked: false } });'
    ' rc.CELL_FORM.held.gpus = ' + TWO_CARDS + '; rc.CELL_FORM.held.cpu = { physicalCores: 8, availableCores: 8, ram: { totalGb: 64, usedGb: 8 } };'
    ' rc.CELL_FORM.engine = { number: "E1", runner: "llama-server" };'
    ' globalThis.__memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);')
# The aliases read, said in the pin's own synchronous body: a reading an earlier pin asked can still answer while a setup awaits, and
# put its own answer over the pin's.
PLACE_READ = 'bv.AliasCatalogReader.PAGE.data = ' + PLACE_CATALOG + ';'
_WAY_BACK = ["row", "1,1"]

PINS += [
    ('the_split_tile_writes_the_mode_and_its_split_by_the_cards_into_the_values_by_role',
     PLACE_FORM,
     '(() => { ' + PLACE_READ + ' const mm = globalThis.__memory; const f = rc.CELL_FORM; const g = globalThis.__fields;'
     ' const press = (mode) => { g.toast.textContent = ""; let done; try { done = mm.applySplitMode("tr-", mode); } catch (e) { done = "threw"; }'
     ' return [done, f.valuesNow(), [g["tr-SPLIT_MODE"].value, g["tr-TENSOR_SPLIT"].value], toastText()]; };'
     ' f.values = { split: "layer" }; const tensor = press("tensor"); const back = press("layer");'
     ' f.values = { split: "layer", props: "3,1" }; const typed = press("tensor");'
     ' bv.AliasCatalogReader.PAGE.data = ' + PLACE_NO_PROPS + '; f.values = { split: "layer" }; const unheld = press("tensor");'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); f.values = { split: "layer" }; const unread = press("tensor");'
     ' f.values = null; g["tr-TENSOR_SPLIT"].value = ""; const fields = press("tensor");'
     ' return { tensor, back, typed, unheld, unread, fields }; })()',
     json.dumps({
         "tensor": [True, {"split": "tensor", "props": "24,32"}, _WAY_BACK, ""],
         "back": [True, {"split": "layer"}, _WAY_BACK, ""],
         "typed": [True, {"split": "tensor", "props": "3,1"}, _WAY_BACK, ""],
         "unheld": [True, {"split": "tensor"}, _WAY_BACK, en("bvRoleUnheld", id="E1", role=en("aliasRoles.gpu-split-proportions.name"))],
         "unread": [False, {"split": "layer"}, _WAY_BACK, en("bvCatalogUnread")],
         "fields": [True, None, ["tensor", "24,32"], ""],
     }),
     '#651 шаг 5, P4b (вариант 1, пункт 3): плитка режима деления у сборки на значениях пишет режим в значение алиаса роли '
     '`gpu-split-mode`, а доли по размерам карт — в значение алиаса роли `gpu-split-proportions` (24,32 для карт 24 и 32 ГБ); '
     'обратно в layer — доли, что вписала плитка, сняты; доли, что задал человек, остаются; negative: поля переноса (row, 1,1) '
     'не пишутся; долю не держит ни один алиас — режим записан, доля названа; алиасы не прочитаны — плитка ничего не пишет и '
     'говорит почему; у сборки на полях плитка пишет поля, как раньше'),
    ('the_compute_tiles_write_the_main_card_and_the_split_into_the_values_by_role',
     PLACE_FORM,
     '(() => { ' + PLACE_READ + ' const mm = globalThis.__memory; const f = rc.CELL_FORM; const g = globalThis.__fields;'
     ' const fields = () => ["N_GPU_LAYERS", "DEVICE", "PLACE_THREADS", "SPLIT_MODE", "TENSOR_SPLIT", "MAIN_GPU", "THREADS"].map((k) => g["tr-" + k].value);'
     ' const heard = []; g["tr-N_GPU_LAYERS"].dispatchEvent = (e) => { heard.push(e.type); return true; };'
     ' const tile = (sel) => { g.toast.textContent = ""; try { mm.applyComputeTarget("tr-", sel); } catch (e) { return "threw: " + e.message; }'
     ' return [f.valuesNow(), fields(), toastText()]; };'
     ' f.values = { split: "tensor", props: "24,32", main: "0", thr: "6" };'
     ' const one = tile({ mode: "gpu", gpuIdx: [1] }); const all = tile({ mode: "gpu" }); const cpu = tile({ mode: "cpu" });'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); f.values = { split: "tensor" }; g["tr-N_GPU_LAYERS"].value = "auto";'
     ' const unread = tile({ mode: "cpu" });'
     ' f.values = null; g["tr-SPLIT_MODE"].value = "tensor"; g["tr-TENSOR_SPLIT"].value = "24,32";'
     ' const onFields = tile({ mode: "gpu", gpuIdx: [1] });'
     ' return { one, all, cpu, unread, onFields, heard }; })()',
     json.dumps({
         "heard": [],
         "one": [{"main": "1", "thr": "6"}, ["auto", "CUDA1", "1", "row", "1,1", "", "5"], ""],
         "all": [{"split": "layer", "thr": "6"}, ["auto", "", "1", "row", "1,1", "", "5"], ""],
         "cpu": [{"thr": "6"}, ["0", "", "8", "row", "1,1", "", "5"], ""],
         "unread": [{"split": "tensor"}, ["auto", "", "8", "row", "1,1", "", "5"], en("bvCatalogUnread")],
         "onFields": [None, ["auto", "CUDA1", "1", "", "", "1", "5"], ""],
     }),
     'плитки вычислителя у сборки на значениях пишут главную карту и деление в значения алиасов ролей `primary-gpu`, '
     '`gpu-split-mode`, `gpu-split-proportions`: одна карта — главная 1, деления нет; все карты — главной нет, режим layer; '
     'CPU — главная, режим и доли сняты; карты, слои и потоки места остаются полями; negative: поля переноса не пишутся, '
     'потоки человека (`threads`) не трогаются; алиасы не прочитаны — плитка ничего не пишет, даже поля карт, и говорит '
     'почему; у сборки на полях — поля, как раньше; плитки пишут поля тихо (форму они рисуют сами)'),
    ('the_placement_map_reads_and_writes_its_roles_in_the_values',
     PLACE_FORM,
     '(() => { ' + PLACE_READ + ' const mm = globalThis.__memory; const f = rc.CELL_FORM; const g = globalThis.__fields; const told = [];'
     ' g.llamaRemoteEditForm = { dispatchEvent: (e) => { told.push(e.type); return true; } };'
     ' const read = () => { const panel = mm.placementPanelOf("tr-"); if (!panel) return null; const plan = panel.plan();'
     ' return [plan.kvOnCards, plan.expertPlacement.nCpuMoe, plan.held, panel.threads(plan)]; };'
     ' const way = () => [g["tr-KV_OFFLOAD"].checked, g["tr-N_CPU_MOE"].value, g["tr-THREADS"].value, g["tr-THREADS_BATCH"].value,'
     ' g["tr-SPLIT_MODE"].value, g["tr-CPU_MOE"].checked];'
     ' const onFields = read(); f.values = { batch: "512", kvoff: false, ncmoe: "4", thr: "6", thrb: "6" }; const onValues = read();'
     ' const panel = mm.placementPanelOf("tr-");'
     ' const heard = []; g["tr-PLACE_THREADS"].dispatchEvent = (e) => { heard.push(e.type); return true; };'
     ' panel.setThreads(8); const threads = [f.valuesNow(), g["tr-PLACE_THREADS"].value, told.length, [...heard]];'
     ' f.values = { ...f.valuesNow(), thr: "3" };'
     ' panel.fitByLimits(); const fitted = [f.valuesNow(), g["tr-PLACE_THREADS"].value, told.length];'
     ' panel.setKv(true); const kv = [f.valuesNow(), told.length, way(), g["tr-PLACE_THREADS"].value];'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); const unread = read();'
     ' return { onFields, onValues, threads, fitted, kv, unread }; })()',
     json.dumps({
         "onFields": [True, "2", "split", 5],
         "onValues": [False, "4", "moe", 6],
         "threads": [{"batch": "512", "kvoff": False, "ncmoe": "4"}, "8", 1, ["input", "change"]],
         "fitted": [{"batch": "512", "kvoff": False, "cmoe": False, "split": "layer", "thr": "3"}, "8", 2],
         "kv": [{"batch": "512", "kvoff": True, "cmoe": False, "split": "layer", "thr": "3"}, 3, [True, "2", "5", "5", "row", False], "1"],
         "unread": None,
     }),
     'карта карт и RAM у сборки на значениях читает свои роли из значений: KV не на картах, 4 слоя экспертов в RAM, 6 потоков '
     '(поля переноса говорят: KV на картах, 2 слоя, 5 потоков); «Взять N» снимает потоки человека из значений и пишет потоки '
     'места в поле; «Уложить по ручкам» пишет эксперты, режим и KV в значения, слои и потоки — в поля (KV в RAM — все 8 ядер); '
     'KV на карты — в значение алиаса роли, и потоки места — 1; каждая запись — одно событие формы, поле карта пишет, как '
     'пишет человек; потоки, что записал другой писатель между записями карты, карта не снимает снова; negative: поля переноса не пишутся; у сборки на полях карта читает '
     'поля; алиасы не прочитаны — карты нет (null), а не карта по полям'),
    ('a_role_the_placement_writes_waits_for_one_write_and_reads_as_written',
     PLACE_FORM,
     '(() => { ' + PLACE_READ + ' const mm = globalThis.__memory; const f = rc.CELL_FORM; const g = globalThis.__fields;'
     ' f.values = { kvoff: false, props: "24,32" }; const form = new mm.PlacementForm("tr-");'
     ' form.set("KV_OFFLOAD", ""); form.set("TENSOR_SPLIT", "3,1"); form.set("N_GPU_LAYERS", "12");'
     ' const waiting = [form.get("KV_OFFLOAD"), form.get("TENSOR_SPLIT"), form.get("N_GPU_LAYERS"), f.valuesNow(), g["tr-TENSOR_SPLIT"].value];'
     ' const said = form.flush(); const flushed = [f.valuesNow(), form.get("KV_OFFLOAD"), form.get("TENSOR_SPLIT"), said, form.flush()];'
     ' f.values = null; const fields = new mm.PlacementForm("tr-"); fields.set("TENSOR_SPLIT", "2,1");'
     ' const onFields = [g["tr-TENSOR_SPLIT"].value, fields.get("TENSOR_SPLIT"), fields.flush()];'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: null }); f.values = { props: "24,32" };'
     ' const unread = (() => { try { return new mm.PlacementForm("tr-").get("TENSOR_SPLIT"); } catch (e) { return "refused"; } })();'
     ' return { waiting, flushed, fields: onFields, unread }; })()',
     json.dumps({
         "waiting": ["1", "3,1", "12", {"kvoff": False, "props": "24,32"}, "1,1"],
         "flushed": [{"props": "3,1"}, "1", "3,1", {"unread": False, "unheld": [], "refused": [], "id": "E1"}, None],
         "fields": ["2,1", "2,1", None],
         "unread": "refused",
     }),
     'рука раскладки (PlacementForm): роль, записанная у сборки на значениях, ждёт одной записи в значения и до неё читается '
     'как записана (пустой KV — умолчание движка, «на картах»); поле карт пишется сразу; запись в значения — одна, второй '
     'нечего писать; negative: поле переноса не пишется; у сборки на полях роль — поле, записи в значения нет; алиасы не '
     'прочитаны — роль рука не читает, а отказывает (не пустое слово вместо значения)'),
    ('a_writer_names_what_it_did_not_write_in_the_reader_s_words',
     PLACE_FORM,
     '(() => { const f = rc.CELL_FORM; const reader = bv.AliasCatalogReader.PAGE; let wrote = null;'
     ' try { reader.data = ' + PLACE_NO_PROPS + '; f.values = {}; wrote = f.write({ roles: { "gpu-split-proportions": "24,32", "primary-gpu": "x" } }); }'
     ' catch (e) { wrote = "threw"; }'
     ' const words = (said) => { try { return f.unwrittenWords(said); } catch (e) { return "threw"; } };'
     ' reader.asking = new Promise(() => {}); const reading = words({ unread: true, unheld: [], refused: [] });'
     ' reader.asking = null; const unread = words({ unread: true, unheld: [], refused: [] });'
     ' return [wrote, reading, unread, words(wrote), words({ unread: false, unheld: [], refused: [], id: "E1" }), words(null)]; })()',
     json.dumps([{"unread": False, "unheld": ["gpu-split-proportions"], "refused": [{"role": "primary-gpu", "word": "x"}], "id": "E1"},
                 en("bvCatalogReading"), en("bvCatalogUnread"),
                 en("bvRoleUnheld", id="E1", role=en("aliasRoles.gpu-split-proportions.name")) + " "
                 + en("bvRoleRefused", id="E1", word="x", role=en("aliasRoles.primary-gpu.name")), "", ""]),
     'писатель формы называет то, что не записал, одним правилом (CellForm.unwrittenWords): алиасы читаются / не прочитаны; '
     'роль без алиаса на айдишнике сборки и слово, которое алиас роли не берёт, — с айдишником, на котором форма их искала '
     '(ответ записи несёт его); negative: всё записано или записи не было — пусто'),
]

# #651 step 5, P4b (the coordinator's variant 1, point 3): the YaRN chip of a build on values reads what the build holds of YaRN in its
# values — each of the three flags on the alias of the build's engine ID whose command writes it (the one rule of advice) — against the
# window its values give the role `context`, and a press writes the recipe into those values; the window told to the model stays a pair of
# the build's own words (EXTRA_ARGS). The aliases are made up: four aliases of other names on llama.cpp's one engine ID; the fields the move
# left for the way back say another window and another scaling, never read, nor written.
_YARN = {
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "ctx", "group": "g", "place": 1, "template": _NUMBER, "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}},
        {"id": "scaling", "group": "g", "place": 2, "template": {"type": "list"},
         "commands": {"E1": {"words": ["--rope-scaling", "{v}"], "choices": ["none", "linear", "yarn"]}}},
        {"id": "scale", "group": "g", "place": 3, "template": {"type": "number", "min": 0},
         "commands": {"E1": {"words": ["--rope-scale", "{v}"]}}},
        {"id": "orig", "group": "g", "place": 4, "template": _NUMBER, "commands": {"E1": {"words": ["--yarn-orig-ctx", "{v}"]}}},
    ],
    "roles": [{"id": "context", "holder": "ctx"}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}],
    "unread": 0,
}
YARN_READ = 'bv.AliasCatalogReader.PAGE.data = ' + json.dumps(_YARN) + ';'
YARN_FORM = (
    'globalThis.__withLlama(); st.setState({ ...st.state, models: [{ path: "a.gguf", ggufMeta: { contextLength: 32768, architecture: "qwen3" } }] });'
    ' F({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "a.gguf", dataset: {} },'
    ' "tr-CTX_SIZE": { value: "8192", placeholder: "", dataset: {}, closest: () => null },'
    ' "tr-ROPE_SCALING": { value: "linear", dataset: {} }, "tr-ROPE_SCALE": { value: "2", dataset: {} },'
    ' "tr-YARN_ORIG_CTX": { value: "", dataset: {} }, "tr-EXTRA_ARGS": { value: "--jinja", dataset: {}, dispatchEvent: () => true } });'
    ' globalThis.__form = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);'
    ' rc.CELL_FORM.engine = { number: "E1", runner: "llama-server" };')
_TOLD = "--override-kv qwen3.context_length=int:"

PINS += [
    ('the_yarn_chip_of_a_build_on_values_reads_and_writes_its_values',
     YARN_FORM,
     '(() => { ' + YARN_READ + ' const m = globalThis.__form; const f = rc.CELL_FORM; const g = globalThis.__fields; const told = [];'
     ' g.llamaRemoteEditForm = { dispatchEvent: (e) => { told.push(e.type); return true; } };'
     ' const draw = () => { const hint = { textContent: "", hidden: true };'
     ' const chip = { hidden: true, disabled: false, dataset: {}, className: "", textContent: "", title: "" };'
     ' try { m.YarnChip.draw("tr-", hint, chip); } catch (e) { return "threw: " + e.message; } return [chip.dataset.tState, chip.disabled]; };'
     ' const press = () => { try { m.YarnChip.press("tr-"); } catch (e) { return "threw: " + e.message; } return [f.valuesNow(), g["tr-EXTRA_ARGS"].value]; };'
     ' const way = () => ["CTX_SIZE", "ROPE_SCALING", "ROPE_SCALE", "YARN_ORIG_CTX"].map((k) => g["tr-" + k].value);'
     ' f.values = { ctx: "100000" }; const unset = draw(); const written = press(); const set = draw(); const cleared = press();'
     ' f.values = { ctx: "120000", scaling: "yarn", scale: "3.06", orig: "32768" }; g["tr-EXTRA_ARGS"].value = "--jinja ' + _TOLD + '100000";'
     ' const stale = draw(); const fresh = press(); const writes = told.length;'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: new Promise(() => {}) }); f.values = { ctx: "100000" };'
     ' g["tr-EXTRA_ARGS"].value = "--jinja"; const unread = [draw(), press()];'
     ' return { unset, written, set, cleared, stale, fresh, writes, unread, way: way() }; })()',
     json.dumps({
         "unset": ["unset", False],
         "written": [{"ctx": "100000", "scaling": "yarn", "scale": "3.06", "orig": "32768"}, "--jinja " + _TOLD + "100000"],
         "set": ["set", False],
         "cleared": [{"ctx": "100000"}, "--jinja"],
         "stale": ["stale", False],
         "fresh": [{"ctx": "120000", "scaling": "yarn", "scale": "3.67", "orig": "32768"}, "--jinja " + _TOLD + "120000"],
         "writes": 3,
         "unread": [["none", False], [{"ctx": "100000"}, "--jinja"]],
         "way": ["8192", "linear", "2", ""],
     }),
     '#651 шаг 5, P4b: чип YaRN у сборки на значениях читает окно из значения роли `context` (100000 при модели на 32768) и '
     'три флага YaRN из значений алиасов, чьи команды их пишут; нажатие пишет рецепт в значения одной записью, а окно для '
     'модели — парой своих слов (EXTRA_ARGS); нажатие на «задан» снимает три значения и пару; рецепт другого окна — «устарел», '
     'нажатие пишет рецепт окна 120000 (3.67); negative: поля переноса (окно 8192, linear, 2) не читаются и не пишутся; алиасы '
     'не прочитаны — окна нет, чип молчит и ничего не пишет'),
]

# #651 step 5, P4c: the own words of a build on values (EXTRA_ARGS) go into its values by the one rule of advice — the coordinator's
# variant 1, point 3: a flag goes to the alias whose command on the build's engine ID writes it; none or two — it stays and is named.
_OWN = {
    "groups": [{"id": "g", "label": "G"}],
    "aliases": [
        {"id": "ctx", "name": "context-size", "group": "g", "place": 1, "template": _NUMBER,
         "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}},
        {"id": "jinja", "name": "jinja-mode", "group": "g", "place": 2, "template": {"type": "boolean"},
         "commands": {"E1": {"on": ["--jinja"], "off": ["--no-jinja"]}}},
        {"id": "temp", "name": "temperature", "group": "g", "place": 3, "template": {"type": "number", "min": 0, "max": 2},
         "commands": {"E1": {"words": ["--temp", "{v}"]}}},
        {"id": "topa", "name": "top-k-a", "group": "g", "place": 4, "template": _NUMBER,
         "commands": {"E1": {"words": ["--top-k", "{v}"]}}},
        {"id": "topb", "name": "top-k-b", "group": "g", "place": 5, "template": _NUMBER,
         "commands": {"E1": {"words": ["--top-k", "{v}"]}}},
    ],
    "roles": [{"id": "context", "holder": "ctx"}],
    "engineIds": [{"number": "E1", "engine": "llama-server", "fromCommands": True}],
    "unread": 0,
}
OWN_READ = 'bv.AliasCatalogReader.PAGE.data = ' + json.dumps(_OWN) + ';'
_OWN_LEFT = "--temp 7 --top-k 40 " + _TOLD + "100000"

PINS += [
    ('the_own_words_of_a_build_on_values_go_into_its_values_by_the_advice_rule',
     YARN_FORM,
     'await (async () => { ' + OWN_READ + ' const m = globalThis.__form; const f = rc.CELL_FORM; const g = globalThis.__fields; const told = [];'
     ' g.llamaRemoteEditForm = { dispatchEvent: (e) => { told.push(e.type); return true; } }; const box = g["tr-EXTRA_ARGS"];'
     ' const hoist = async (text) => { box.value = text; g.toast.textContent = ""; globalThis.__fetchCalls.length = 0; told.length = 0;'
     ' try { await m.hoistExtraArgs("tr-"); } catch (e) { return "threw: " + e.message; }'
     ' return [f.valuesNow(), box.value, toastText(), calls().map((c) => c.path), told.length]; };'
     ' f.values = { ctx: "8192", temp: "0.7" };'
     ' const moved = await hoist("--ctx-size 16384 --jinja ' + _OWN_LEFT + '");'
     ' f.values = { ctx: "8192" }; const own = await hoist("' + _TOLD + '100000 -x");'
     ' const many = await hoist("--top-k 40");'
     ' const off = await hoist("--no-jinja");'
     ' Object.assign(bv.AliasCatalogReader.PAGE, { data: null, asking: new Promise(() => {}) });'
     ' const unread = await hoist("--ctx-size 4096");'
     ' return { moved, own, many, off, unread, way: g["tr-CTX_SIZE"].value }; })()',
     json.dumps({
         "moved": [{"ctx": "16384", "temp": "0.7", "jinja": True}, _OWN_LEFT,
                   "EXTRA_ARGS → context-size, jinja-mode. --temp 7 — the template of temperature does not take this value."
                   " --top-k 40 — several aliases write it: top-k-a, top-k-b."
                   " " + _TOLD + "100000 — no alias on E1 has the flag --override-kv.", [], 1],
         "own": [{"ctx": "8192"}, _TOLD + "100000 -x", "", [], 0],
         "many": [{"ctx": "8192"}, "--top-k 40", "--top-k 40 — several aliases write it: top-k-a, top-k-b.", [], 0],
         "off": [{"ctx": "8192", "jinja": False}, "", "EXTRA_ARGS → jinja-mode.", [], 1],
         "unread": [{"ctx": "8192", "jinja": False}, "--ctx-size 4096", "Reading the aliases…", [], 0],
         "way": "8192",
     }),
     "#651 шаг 5, P4c: свои слова сборки на значениях уходят в значения по правилу совета, контроллера форма не спрашивает: флаг — "
     "в значение алиаса, чья команда на ID движка его пишет, остальное остаётся в своих словах; не перенесённое названо: шаблон не "
     "берёт, пишут два алиаса, флага нет ни у одного; одна запись — одно событие формы; поле переноса не тронуто. Слова, которых "
     "не пишет ни один алиас (пара YaRN), стоят как набраны, без слова; при непрочитанных алиасах ничего не уходит, и это сказано"),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    if len(PINS) < 40:
        print(f"js remote-cells FAILED: всего {len(PINS)} пинов — снимок пуст или урезан")
        return 1
    node = find_node()
    if node is None:
        print("js remote-cells: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    ids = [p[0] for p in PINS]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        print(f"js remote-cells FAILED: повторяющиеся id пинов: {sorted(dup)}")
        return 1
    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]
    # Every pin must be independent of its neighbors: that's exactly why
    # reset() sits in front of it. This is proven right here — the whole set
    # is run a SECOND time in reverse order, and the values must match.
    # Without this check a pin can pass because of state left behind by the
    # previous one (this actually happened: two "port not set" pins stayed
    # green only because they ran before the cell was opened).
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev")).replace("out[", "rev[")
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    probe_path = ROOT / "scripts" / ".probe_js_remote_cells.tmp.mjs"
    probe_path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, probe_path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        probe_path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print("js remote-cells FAILED: node вышел с кодом %d" % run.returncode)
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    for pid, _s, _e, _x, _m in PINS:
        if got.get(pid, "\0missing") != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка: прямой прогон {json.dumps(got.get(pid), ensure_ascii=False)[:120]}, "
                         f"обратный {json.dumps(rev.get(pid), ensure_ascii=False)[:120]}")
    section = ""
    for pid, _setup, _expr, expected, msg in PINS:
        head = pid.split("_", 1)[0]
        if head != section:
            section = head
            print(f"{section}:")
        want = json.loads(expected)
        have = got.get(pid, {"__missing": True})
        ok = have == want
        check(ok, msg if ok else f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:300]}\n        получено  {json.dumps(have, ensure_ascii=False)[:300]}")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    # The port picker, its swap, the exclusions and the scan left with their controller routes (404): the module draws none of
    # their markup and sends none of their requests, and no cell's button is read by a port any more.
    print("ушло с доски:")
    js = (ROOT / "static" / "js" / "remote-cells.js").read_text(encoding="utf-8")
    for gone in ("port-picker", "port-tile", "port-scan", "data-pick-port", "data-swap-port", "data-release-port",
                 "/api/port-exclusions", "reassign-port", "swap-port", "data-cell-port-reassign", "nodeCellPort",
                 "data-node-cell-port", "nodeStartPort", "cellPort"):
        check(gone not in js, f"negative: в remote-cells.js нет «{gone}»")
    # The «Assembly settings» screen went whole (issue #195, step 2): its markup, its opener and its buttons.
    # A path back to it — an overlay id, an openCellForm, a header Apply — turns these red.
    print("экран «Настройки сборки» ушёл (issue #195):")
    html = (ROOT / "static" / "index.html").read_text(encoding="utf-8")
    for gone in ("llamaRemoteEditOverlay", "llamaRemoteEditStart", "llamaRemoteEditClose",
                 "cell-remote-modal", "cell-remote-apply", "cell-remote-cancel"):
        check(gone not in html, f"negative: в index.html нет «{gone}»")
    check('id="cellEditorHome"' in html and 'id="cellEditor"' in html,
          "узел редактора живёт в своём скрытом доме (cellEditorHome) — вкладка ставит его себе, а не диалог")
    modules = sorted((ROOT / "static" / "js").glob("*.js"))
    for gone in ("llamaRemoteEditOverlay", "openCellForm", "openLlamaRemoteEdit", "llamaRemoteEditStart", "llamaRemoteEditClose",
                 "mcAwaitPick", "mcOpen", "pickPending"):
        hits = [m.name for m in modules if gone in m.read_text(encoding="utf-8")]
        check(not hits, f"negative: ни один модуль страницы не зовёт «{gone}»" + (f" — зовут: {', '.join(hits)}" if hits else ""))
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for f in _fail:
            print("  - " + f.splitlines()[0])
        return 1
    print(f"js remote-cells OK: настоящий модуль в node, {len(PINS)} пинов действий клиентских ячеек значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
