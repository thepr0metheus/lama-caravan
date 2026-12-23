#!/usr/bin/env python3
"""Value snapshot: a build's Settings tab, said by alias (static/js/cell-settings.js; #650 step 4, the owner's mockups of 2026-12-12,
before it issue #197).

The tab leads with the engine ID the build is on (a build picks an engine ID, not an engine) and the aliases with a command on that ID,
by the groups and places of the /params page: each row the alias's value typed by its template, what its command writes into the line
for it, and the model's advice where one is placed by flag. Under the rows the line itself, each word by its source. The service fields
and the build's own fields are the second half: the ONE `#cellEditor` node placed here by its button (`CellForm.mount`, #196), less the
fields the aliases already show. The tab used to say the build by the dictionary's meanings with «+ add parameter»; the meanings are
gone from it (one truth per value), and a new alias is added on /params.

A build keeps its values by alias ID, and the tab edits those (#651 step 5, the coordinator's variant 1: the form works only on
values): the form holds them (`valuesNow`, `putValues`), Apply saves them as they are with the fields and the engine ID through the
form's own save, and no field of an alias is read or written — a field a build on values still carries says nothing in its row. A build
of an engine that starts from alias commands, still on its fields, keeps none: idle the tab says so; held, it asks the controller what
its fields say as values and why it stays (`GET /api/aliases/lines?cell=`, build-values.js BuildDraft), shows them read-only, and puts
the build onto them only at the operator's word. The aliases here are the controller's table (contract/build_values.json): its groups,
its aliases and its engine IDs — and three IDs of this test, E5 (a second ID of llama.cpp with five aliases), E6 (an ID of the
operator's flags, no engine) and E8 (an engine that starts every build by its fields).

Pinned by value with a fake form, a fake page, a fake reader of the aliases, a fake line and a fake draft: the idle tab (values in words,
no controls, the engine ID and its counts, the rows by group and place, the words each command writes — the model's window and the place's
threads said as such —, a refused row with the word it says and nothing it writes, the advice and the advice not placed, a stale field
of a build on values not read); builds of vLLM, of a command of their own and of no model; a build on its fields idle (rows unheld, the
note) and an engine on fields (its note); the aliases unread (said, retried) and reading; the provenance line in its three states (issue
#205); the open tab (controls by template, every switch with «not set», the search and «only set or advised», Take buttons); the line
asked with the values, by source, once per edit burst, the older answer dropped; the filter over rows, groups and the second half's
fields (dimming, never redrawing); a value written into the values the form holds (no field touched, the foot names the alias, one
drawing, the caret given back), a word typed that the template refuses (kept in the box, nothing written into the line), a switch set,
unset and a list, an alias no field ever kept, the advice taken; the picker — the grid of engine IDs of the build window (issue #720,
the owner's variant Б: every ID with an engine, none refused for the model's file, an engine the registry lacks refused in words; the
build's model's marks first, then the IDs on its machine; the filters, the search, a star that marks and picks nothing; a build of no
model file with no stars and no fault) —, the ID the build is on closing it, the trial of any other ID — of the build's own engine as
well (#650, the owner's mockup 3): what leaves the line, each alias with its value, the values it does not take, the advice it cannot
place — above the grid, asked with the values «Take» keeps, and its taking; the draft of a build on its fields (asked, ready with why, taken, applied, discarded,
failed and retried, a late answer let go); the fields button (the editor moves, the old host stands empty, the second half stands in
place of the first, «only set» over its fields with the count it puts away and «Show all»), the redraw of the board giving the node and
the caret back, «Save as a set…» behind the admin's hand, the form changed by another hand, Apply (and its refusal while a value is
refused) and Discard, the keeper's questions, the stars, adopt and release, the handlers, the engine ID read from the board, a Qwen4
build's kept config (#557), and that the form is never asked by a machine and a port. The words come from static/js/i18n/en.js. Since issue #195 the tab is the whole way to a build's settings, and the markup is
pinned for it: every block the dialog used to open to rides inside the ONE `#cellEditor` node the tab mounts.

Run: python3 scripts/test_js_cell_settings.py
"""
import json
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _contract import Contract  # noqa: E402
from _css_rules import CssRules  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

TABLE = Contract.table("build_values")

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def esc(text):
    """A word as the page writes it: escapeHtml of static/js/utils.js."""
    return (str(text).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            .replace('"', "&quot;").replace("'", "&#39;"))


def editor_node(markup):
    """The one editor node (`#cellEditor`) whole, from its own div to its closing one by depth. The Settings tab mounts
    this node (issue #195): a block left outside it does not travel to the tab, and the dialog's removal would take it."""
    start = markup.find('<div id="cellEditor"')
    if start < 0:
        return ""
    depth = 0
    for m in re.finditer(r"<div\b|</div>", markup[start:]):
        depth += 1 if m.group(0).startswith("<div") else -1
        if depth == 0:
            return markup[start:start + m.end()]
    return ""


# What the cell's dialog used to open to, by a marker of its own inside the one editor node (issue #195, step 1):
# the tab is the full editor, so every block of the dialog must ride in the node the tab mounts — not beside it.
EDITOR_BLOCKS = {
    'id="tr-MODEL_FILE"': "модель/файл",
    'id="tr-MODEL_NAME"': "имя модели на входе машины",
    "runner-tabs": "выбор раннера",
    'id="tr-computeTarget"': "раскладка по картам",
    'id="tr-placementMap"': "карта размещения",
    'id="tr-commandFields"': "поля командной ячейки",
    'id="tr-COMMAND"': "команда",
    'id="tr-envFields"': "блок ENV",
    'id="tr-vllmFields"': "панель vLLM",
    'id="tr-strataFields"': "панель Strata",
    'id="tr-basaltFields"': "панель Basalt",
    # #337: the Settings tab writes the alias experts-in-ram-gib into this input (CellForm.set): it rides in the node the tab mounts.
    'id="tr-BASALT_RESIDENT_GIB"': "бюджет экспертов Basalt в RAM",
    'id="tr-gr00tFields"': "панель GR00T",
    'id="tr-voiceCloneFields"': "панель voice-clone",
    'id="tr-pageFields"': "панель страницы",
    'id="tr-whisperFields"': "панель whisper",
    'id="tr-translateFields"': "панель перевода",
    'id="tr-seamlessFields"': "панель seamless",
    'id="tr-moonshineFields"': "панель moonshine",
    'id="tr-llamaFields"': "поля llama.cpp",
    'id="tr-dynamicFields"': "вкладки движка",
    'id="tr-cacheModels"': "кэш модели на диске",
    'id="tr-schedulePanel"': "расписание",
    'id="tr-backups"': "бэкапы",
    'id="tr-cacheList"': "список кэша моделей",
    'id="tr-purgeCache"': "чистка кэша моделей",
    'id="tr-currentCmdline"': "текущая команда",
    'id="tr-previewCmdline"': "новая команда (превью)",
    'id="tr-asideVramBar"': "оценка памяти",
}

# The values build c1 keeps that its aliases take; its seventh, top-p 1.5, is one the template refuses.
C1_SET = {"context", "parallel", "flash-attention", "kv-cache", "all-experts-in-ram", "expert-layers-in-ram"}
ON_E5 = ["context", "parallel", "flash-attention", "kv-cache", "threads"]
# The fields a build on values of a llama.cpp ID keeps beside its values, as the controller names them (`serviceFields`, #651 step 5,
# ServiceFields::of), cut to the ones this test draws: the form shows them alone for such a build.
SERVICE = ["MODEL_FILE", "EXTRA_ARGS", "API_KEY", "CORS_ORIGINS", "N_GPU_LAYERS", "DEVICE", "ALIAS", "ENV", "MEMORY_CEILING_GB"]


class PanelFields(HTMLParser):
    """The fields of the runners' panels of the editor (static/index.html) that the second half can hide by name: each input of a panel
    with the field's name, and the `data-field` of the nearest element around it (itself included) — the rule of the tab hides a field by
    that word (`CellSettings.hideHtml`, #651 step 5, P5). A field of no such word stays in view whatever the rule says."""

    PANELS = ("tr-vllmFields", "tr-strataFields", "tr-basaltFields", "tr-gr00tFields")
    VOID = {"input", "br", "img", "hr", "meta", "link", "source", "wbr", "col", "area", "base", "embed", "param", "track"}

    def __init__(self):
        super().__init__()
        self.stack = []
        self.found = []

    def handle_starttag(self, tag, attrs):
        said = dict(attrs)
        panel = said.get("id") in self.PANELS or any(el["panel"] for el in self.stack)
        word = said.get("data-field") or next((el["word"] for el in reversed(self.stack) if el["word"]), None)
        if panel and said.get("name"):
            self.found.append((said["name"], word))
        if tag not in self.VOID:
            self.stack.append({"tag": tag, "panel": said.get("id") in self.PANELS, "word": said.get("data-field")})

    def handle_endtag(self, tag):
        while self.stack:
            if self.stack.pop()["tag"] == tag:
                break

    @classmethod
    def of(cls, path):
        parser = cls()
        parser.feed(path.read_text(encoding="utf-8"))
        return parser.found


def on(eid):
    """The aliases of the table with a command on engine ID `eid`, in the order of the /params page: groups in order, places within."""
    order = {group["id"]: at for at, group in enumerate(TABLE["groups"])}
    rows = [alias for alias in TABLE["aliases"] if eid in alias["commands"]]
    return sorted(rows, key=lambda alias: (order.get(alias["group"], len(order)), alias.get("place") or 0))


PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const root = process.env.JS_ROOT;
const TABLE = __TABLE__;
const ON_E5 = __ON_E5__;
const SERVICE = __SERVICE__;
// The fields llama.cpp's registry row keeps each role in, as the controller says them (contract/controller.json `roleFields`).
const LLAMA_ROLES = __LLAMA_ROLES__;
// The same of the seamless row: an engine whose builds start from their fields, with roles of its own fields.
const SEAMLESS_ROLES = __SEAMLESS_ROLES__;

// The neighbours the tab asks, stubbed by the harness and answered here: the engines the caravan has, whether an engine takes the form's
// model (basalt does not, strata says why — the form's own rule, which the picker no longer asks: issue #720 offers both, and the grid
// pins it), whether an engine's window of 0 is the model's, and the library's model with its advice.
// The rows as `/api/state` gives them: the dictionary word of `labelKey` (llama.cpp, vLLM), a package's own name (`words.name`), and a
// legacy row's label. The picker names an engine as the page does everywhere (`EngineWords.label`), never by its id.
const REGISTRY = [{ id: "llama-server", modelField: "MODEL_FILE", labelKey: "runnerLlama" }, { id: "vllm", labelKey: "runnerVllm" },
                  { id: "basalt", words: { name: { en: "Basalt" } } }, { id: "strata", label: "Strata" }];
const AVAILABLE = { basalt: { ok: false }, strata: { ok: false, reason: "needs a Strata pack" } };
const MODELS = new Map([["m/model.gguf", { path: "m/model.gguf", ggufMeta: { contextLength: 262144 },
  advice: [["--temp", "0.7"], ["--top-p", "0.8"], ["--made-up", "1"]] }]]);
globalThis.__stubReturns = {
  "llama-edit.runnerRegistry": () => REGISTRY,
  "llama-edit.runnerAvailability": (runner) => AVAILABLE[runner.id] || { ok: true },
  "llama-edit.usesLlamaConfig": (engine) => engine === "llama-server",
  "form.modelsByPath": () => MODELS,
};

const { CellSettings } = await import(pathToFileURL(root + "/cell-settings.js").href);
const { BuildEdit } = await import(pathToFileURL(root + "/build-edit.js").href);
const { ModelFitsReading } = await import(pathToFileURL(root + "/model-fits.js").href);
const { SettingsIdGrid } = await import(pathToFileURL(root + "/settings-id-grid.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const out = { en: Object.fromEntries(Object.entries(en).filter(([k]) => /^(bv|cwSet|cwDirty|launchSaveAs|cloudTryAgain|paramsStarTip|lastStopUnknown|engineIdsNoVersion$|engineIdsMissingOn$|engineFactRan$|engineTileOwnModel$|jobAsr$|machineBuildOwnWeights$|fit|savedAfterRestart$)/.test(k))) };
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

// The answer of GET /api/aliases the tab reads: the controller's table — and E5, a second ID of llama.cpp with commands of five aliases,
// and E6, an ID of the operator's flags with no engine.
const ANSWER = {
  groups: TABLE.groups, roles: [], unread: 0,
  aliases: [...TABLE.aliases.map((alias) => (ON_E5.includes(alias.id) ? { ...alias, commands: { ...alias.commands, E5: alias.commands.E1 } } : alias)),
            { id: "my-flag", name: "My flag", comment: "", group: TABLE.groups[0].id, place: 99, role: null, template: { type: "text" },
              commands: { E6: { words: ["--my", "{v}"] } } }],
  // As `GET /api/aliases` says an ID: `version` is its rule (an object), `resolvedVersion` the words of the version it resolves to — none
  // for E2, whose rule resolves to no version: it says «no version», not its rule.
  // Every engine of the table starts its builds from the commands of their aliases (`fromCommands`, the controller's MovedEngines): the
  // form holds a build's values there. E6, of no engine, starts none.
  engineIds: [...TABLE.engineIds.map((row) => ({ ...row, fromCommands: true, serviceFields: SERVICE, aliasFields: TABLE.aliasFields[row.number], reservedFlags: TABLE.reservedFlags[row.number],
                ...(row.number === "E1" ? { version: { kind: "package" }, resolvedVersion: "v1.1.0" } : {}),
                ...(row.number === "E2" ? { version: { kind: "package" } } : {}) })),
              { number: "E5", engine: "llama-server", name: "probe", version: { kind: "exact" }, resolvedVersion: "b9000", fromCommands: true,
                serviceFields: SERVICE.filter((field) => field !== "CORS_ORIGINS"),
                aliasFields: Object.fromEntries(ON_E5.map((id) => [id, TABLE.aliasFields.E1[id]])) },
              { number: "E6", engine: "", name: "my flags", fromCommands: false, serviceFields: null, aliasFields: {} }],
};

// The launch sets and the stars (the page's LAUNCH_CATALOG): «Save as a set…» keeps a set by meaning until the sets move to aliases (B11).
const DICT = [
  { id: "slots", label: "Requests at once", kind: { type: "integer" }, carriers: { "llama-server": { fields: ["PARALLEL"] } } },
  { id: "threads", label: "Threads", kind: { type: "integer" }, carriers: { "llama-server": { fields: ["THREADS"] } } },
];
class Catalog {
  constructor(data) { this.data = data; this.reads = []; this.reply = null; }
  read(fresh) { this.reads.push(!!fresh); const p = this.reply || Promise.resolve(this.data || { meanings: DICT }); p.then((d) => { if (d) this.data = d; }, () => {}); return p; }
}

// A fake reader of the aliases, as build-values.js AliasCatalogReader: `data` is the answer once read.
class Aliases {
  constructor(answer, { read = true } = {}) { this.answer = answer; this.data = read ? answer : null; this.reads = []; this.reply = null; }
  read(fresh) { this.reads.push(!!fresh); const p = this.reply || Promise.resolve(this.answer); return p.then((d) => { this.data = d; return d; }); }
}

// ── a fake form: the cell editor's, as remote-cells.js CellForm answers ──
// A build is held by its key alone — its id (cellId); the form is asked by no port. How many arguments every holds and fill of every
// fake form was given is kept (ARITY). The editor node and its hosts are the form's (#196): one node, moved between hosts, never copied.
// The engine ID: the board says the one each build is kept on, the form takes it at a filling (CellForm.engine) and says it while its
// runner is still that ID's (engineId); a pick moves the runner with the ID (pick), heard by the form's own listeners. The values: the
// board's at a filling, a copy (null for a build that keeps none); the tab puts them through the form's hand (putValues), heard by its
// listeners as an edit is; the save sends them with the fields. The form has no hand that writes a field for the tab: a tab that tried
// one would throw here.
const ARITY = [];
const KEPT_ON = { c1: "E1", c2: "E1", c4: "E1" };
class Form {
  constructor(saved, values) {
    this.saved = saved; this.savedValues = values; this.key = ""; this.fields = {}; this.values = null; this.calls = []; this.runnerId = "llama-server";
    this.eid = { number: "", runner: "" };
    this.listeners = { filled: [], saved: [], moved: [], answered: [] }; this.saveAnswer = true; this.duringSave = null;
    this.host = ""; this.hosts = {}; this.node = { id: "cellEditor", parentElement: null }; this.onWrite = null; this.held = { hostId: "h1" };
    this.unsaid = new Set();
  }
  holds(...a) { ARITY.push(["holds", a.length]); return !!this.key && this.key === String(a[0]); }
  fill(...a) {
    ARITY.push(["fill", a.length]);
    const [k] = a;
    this.calls.push(["fill", String(k)]);
    if (!(String(k) in this.saved)) return false;
    this.key = String(k);
    this.fields = { ...(this.saved[this.key] || {}) };
    const kept = this.savedValues[this.key];
    this.values = kept ? { ...kept } : null;
    this.runnerId = this.fields.RUNNER || "llama-server";
    this.eid = { number: KEPT_ON[this.key] || "", runner: this.runnerId };
    this.emit("filled");
    return true;
  }
  read() { return { ...this.fields }; }
  // As CellForm.readAs: the config a pick leaves, said before it — another runner's choice writes its runner; nothing for a runner whose
  // choice the form cannot say before it (`unsaid`: a package's start mounts its own fields).
  readAs(runner) {
    if (this.unsaid.has(runner)) return null;
    return runner === this.runnerId ? this.read() : { ...this.read(), RUNNER: runner };
  }
  valuesNow() { return this.values ? { ...this.values } : null; }
  putValues(next) {
    this.calls.push(["values", next ? { ...next } : null]);
    this.values = next ? { ...next } : null;
    this.onWrite?.();
    return true;
  }
  cellId() { return this.key; }
  runner() { return this.runnerId; }
  engineId() { return this.eid.number && this.eid.runner === this.runnerId ? this.eid.number : ""; }
  pick(number, runner) {
    this.calls.push(["pick", String(number), String(runner)]);
    if (this.runnerId !== runner) { this.runnerId = runner; this.fields.RUNNER = runner; }
    this.eid = { number: String(number), runner };
    this.onWrite?.();
    return true;
  }
  mount(hostId) {
    this.calls.push(["mount", hostId]);
    const host = this.hosts[hostId] || (this.hosts[hostId] = { id: hostId, children: [] });
    const was = this.node.parentElement;
    if (was === host) { if (this.host !== hostId) this.emit("moved", hostId, this.host); this.host = hostId; return true; }
    if (was) was.children.splice(was.children.indexOf(this.node), 1);
    this.node.parentElement = host; host.children.push(this.node);
    const left = this.host; this.host = hostId;
    if (left !== hostId) this.emit("moved", hostId, left);
    return true;
  }
  hostId() { return this.host; }
  async save() {
    this.calls.push(["save"]);
    const sent = this.read();
    const values = this.valuesNow();
    if (this.duringSave) await this.duringSave();
    if (!this.saveAnswer) return false;
    this.saved[this.key] = sent;
    this.savedValues[this.key] = values;
    this.emit("saved", { config: sent, values, engineId: this.engineId(), cacheModels: false }, this.key);
    return true;
  }
  element() { return null; }
  on(kind, fn) { this.listeners[kind].push(fn); }
  emit(kind, ...a) { for (const fn of this.listeners[kind]) fn(...a); }
}

// ── a fake page: the parts the tab finds, by the selectors it asks ──
const LAYERS = ["engine-id", "top", "values", "actions", "line", "hide", "engine"];
const page = () => {
  const els = new Map();
  const paints = {};
  const mk = (sel, extra = {}) => {
    const e = { sel, dataset: {}, _outer: "", _inner: "", ...extra };
    Object.defineProperty(e, "outerHTML", { get() { return this._outer; }, set(v) {
      this._outer = v;
      const m = /data-t-state="([a-z-]+)"/.exec(v); if (m) this.dataset.tState = m[1];
      paints[sel] = (paints[sel] || 0) + 1;
    } });
    Object.defineProperty(e, "innerHTML", { get() { return this._inner; }, set(v) { this._inner = v; paints[sel + " |inner"] = (paints[sel + " |inner"] || 0) + 1; } });
    els.set(sel, e);
    return e;
  };
  const doc = { els, paints, activeElement: null, ids: new Map(), listeners: [], byKind: {},
    // A bar that says something (issue #652): the foot of a build with anything drawn in it.
    querySelector: (s) => (s === "[data-cell-window-foot] > *" ? [...els].find(([sel, e]) => sel.startsWith("[data-cell-window-foot") && e._inner)?.[1]
      : s === "[data-cell-window-foot]" ? [...els].find(([sel]) => sel.startsWith(s.slice(0, -1)))?.[1] : els.get(s)) || null,
    querySelectorAll: (s) => (s === "[data-cell-settings-view]" ? [...els.values()].filter((e) => e.dataset.cellSettingsView) : []),
    getElementById: (id) => doc.ids.get(id) || null,
    addEventListener(kind, fn) { this.listeners.push(kind); (this.byKind[kind] ||= []).push(fn); } };
  const cell = (k) => {
    const view = mk(`[data-cell-settings-view="${k}"]`, { dataset: { cellSettingsView: k } });
    view.aliasRows = []; view.groupRows = []; view.fieldRows = []; view.editorGroups = []; view.layers = {};
    view.querySelectorAll = (s) => (s === "[data-cw-alias]" ? view.aliasRows : s === "[data-cw-group]" ? view.groupRows : s === ".field[data-field]" ? view.fieldRows
      : s === "#cellEditor .advanced-group" ? view.editorGroups : []);
    view.querySelector = (s) => view.layers[s] || null;
    for (const name of LAYERS) {
      const l = mk(`layer ${name} ${k}`);
      l.remove = () => { l.removed = (l.removed || 0) + 1; };
      l.insertAdjacentHTML = (pos, html) => { (l.inserted ||= []).push([pos, html]); };
      view.layers[`[data-cw-layer="${name}"]`] = l;
    }
    view.layers[".cw-lead"] = mk(`lead ${k}`);
    const foot = mk(`[data-cell-window-foot="${k}"]`, { dataset: { running: "", cellWindowFoot: k } });
    foot.querySelector = (one) => (foot._inner.includes(one.slice(1, -1)) ? {} : null);
    return { view, foot, layer: (n) => view.layers[`[data-cw-layer="${n}"]`], lead: () => view.layers[".cw-lead"]._outer };
  };
  return { doc, cell, paints };
};
const state = (html) => (String(html).match(/data-t-state="([a-z-]+)"/) || [])[1] ?? null;
// The rows as drawn, in order: [alias ID, state].
const rows = (html) => [...String(html).matchAll(/data-t="cell-settings-alias" data-t-id="[^"]*:([^"]+)" data-t-state="([a-z]+)"/g)].map((m) => [m[1], m[2]]);
// One row's markup: from its start to the next row's.
const rowOf = (html, id) => String(html).split('<div class="cwm bv-row').find((piece) => piece.slice(piece.indexOf('"')).startsWith(`" data-cw-alias="${id}"`)) || "";
// The rows and the groups the markup leaves in sight, and the rows it marks as found (#750): what a block written again shows in its first frame.
const drawnRows = (html) => {
  const rows = [...String(html).matchAll(/<div class="cwm bv-row([^"]*)" data-cw-alias="([^"]+)"/g)].map((m) => [m[2], m[1].trim().split(" ")]);
  return { rows: rows.filter(([, cls]) => !cls.includes("cws-off")).map(([id]) => id), found: rows.filter(([, cls]) => cls.includes("cws-found")).map(([id]) => id), all: rows.length,
           groups: [...String(html).matchAll(/<div class="cws-group([^"]*)" data-cw-group="([^"]+)"/g)].filter((m) => !m[1].includes("cws-off")).map((m) => m[2]) };
};
const said = (html, id) => (rowOf(html, id).match(/<code class="bv-result[^"]*">([^<]*)<\/code>/) || [])[1] ?? null;
// The alias's command beside its field (#650): the words with {v}, or a switch's two commands.
const command = (html, id) => (rowOf(html, id).match(/<code class="bv-command">([^<]*)<\/code>/) || [])[1] ?? null;
// What a trial says, in order: its paragraphs and the items of its list of the aliases that leave the line; the picker's grid after it aside.
const trialWords = (html) => [...String(html).split('<div class="fit-grid-box"')[0].matchAll(/<(p|li)(?: class="[^"]*")?>([^<]*)<\/\1>/g)].map((m) => m[2]);
// The IDs of the picker's grid (issue #720), in order: the ID, its state, whether it is shut, the words an eye reads on it — its number, its
// version, the day it started, the count of its aliases, «now» or «trial» —, what a screen reader calls it, and what the hover says after that.
const cardWords = (inner) => String(inner).replace(/<[^>]+>/g, "|").split("|").map((one) => one.trim()).filter(Boolean);
const idCards = (html) => [...String(html).matchAll(/data-cell-settings-pick="([^"]+)" data-t="cell-settings-pick" data-t-id="[^"]+" data-t-state="([a-z]+)" aria-pressed="(?:true|false)"( disabled)? aria-label="([^"]*)" title="([^"]*)">(.*?)<\/button>/g)]
  .map((m) => [m[1], m[2], !!m[3], cardWords(m[6]), m[4], m[5].startsWith(m[4]) ? m[5].slice(m[4].length) : null]);
// Its tiles, an engine each (issue #748): the engine, its name, its state, what stands at the right of the name, its IDs in order.
const idTiles = (html) => String(html).split(/<div class="engine-tile(?=[" ])/).slice(1).map((one) => [(one.match(/ data-t-id="([^"]*)"/) || [])[1],
  (one.match(/data-t="engine-tile-name"[^>]*>(.*?)<\/b><\/span>/) || ["", ""])[1].replace(/<[^>]*>/g, "").trim(), (one.match(/ data-t-state="([a-z]+)"/) || [])[1],
  (one.match(/data-t="engine-tile-said"[^>]*>([^<]*)</) || [])[1] ?? "", [...one.matchAll(/data-cell-settings-pick="([^"]+)"/g)].map((m) => m[1])]);
// The grid's filters as drawn: [filter, pressed, words, count]; its stars: [ID, model, what a press says]; the IDs the search hides.
const pills = (html) => [...String(html).matchAll(/data-fit-filter="([a-z]+)" aria-pressed="(true|false)"[^>]*>([^<]*) <i>(\d+)<\/i><\/button>/g)].map((m) => [m[1], m[2] === "true", m[3], Number(m[4])]);
const fitStars = (html) => [...String(html).matchAll(/data-fit-set="([^"]+)" data-fit-for="([^"]+)" data-fit-to="(on|off)"/g)].map((m) => [m[1], m[2], m[3]]);
const unfound = (html) => [...String(html).matchAll(/<span class="engine-version-box" data-fit-words="[^"]*"( hidden)?><button type="button" class="[^"]*" data-cell-settings-pick="([^"]+)"/g)]
  .filter((m) => m[1]).map((m) => m[2]);
// What the trial says the line is made from after the choice (#650 round 3): "values", "fields" or "unknown"; null with no trial drawn.
const trialState = (html) => (String(html).match(/data-t="cell-settings-trial" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || [])[1] ?? null;
const value = (html, id) => (rowOf(html, id).match(/<span class="am-value">([^<]*)<\/span>/) || [])[1] ?? null;
const input = (html, id) => (rowOf(html, id).match(new RegExp(`<input [^>]*value="([^"]*)"[^>]*id="bv-${id}"`)) || [])[1] ?? null;
const hint = (html, id) => { const m = rowOf(html, id).match(/<span class="am-hint( warn)?">([^<]*)<\/span>/); return m ? [!!m[1], m[2]] : null; };
const advice = (html, id) => { const m = rowOf(html, id).match(/<span class="bv-advice( is-same)?">([^<]*)/); return m ? [!!m[1], m[2].replace(/ · $/, "")] : null; };
const lineWords = (html) => [...String(html).split('<p class="bv-line-legend">')[0].matchAll(/<span class="bv-src-([a-z]+)">([^<]*)<\/span>/g)].map((m) => [m[1], m[2]]);
const unplaced = (html) => [...String(html).matchAll(/data-t="cell-settings-unplaced" data-t-id="[^"]*" data-t-state="unknown">([^<]*)<a href="\/params"/g)].map((m) => m[1].trim());
const hidden = (html) => { const m = String(html).match(/<style data-cw-layer="hide">([^<]*)<\/style>/); return m ? [...m[1].matchAll(/(?<!:not\()\[data-field="([^"]+)"\]/g)].map((x) => x[1]).sort().concat(m[1].includes(".cell-kind-row") ? [".cell-kind-row"] : []) : null; };
// The fields the second half shows alone (every other field of it hidden: `[data-field]:not(…)`); null where it hides fields by name.
// The fields the rule of the second half leaves in view: the rule hides every element of the host that names a field (`[data-field]`, a
// row of the editor's groups and a box of a runner's panel alike) but these; a rule over the rows alone is said by its head.
const shownOnly = (html) => {
  const m = String(html).match(/<style data-cw-layer="hide">([^<]*)<\/style>/);
  const rule = m ? m[1].split(",").find((one) => one.includes(":not(")) : null;
  if (!rule) return null;
  const kept = [...rule.matchAll(/:not\(\[data-field="([^"]+)"\]\)/g)].map((x) => x[1]);
  return /^#\S+ \[data-field\]:not\(/.test(rule) ? [...new Set(kept)].sort() : [`a rule of ${rule.split(":not(")[0]}`];
};
// A wait the snapshot itself holds the process for: the harness lets no page timer keep it alive (_js_globals.mjs unrefs them), and the
// line is asked after the tab's own timer (LINE_WAIT 0 here) — the wait re-refs its own so the tab's timer fires first.
const tick = () => new Promise((resolve) => { setTimeout(resolve, 5).ref?.(); });

// The builds by their ids: their fields (`slotConfig`) and their values by alias ID (`slotValues`), as the board says them. c1 keeps seven
// values, one the template refuses (top-p 1.5 above its 1), and of the placement too (the experts in RAM); its fields say the model, a
// place's threads and its own words — and a window of 4096 its move left in its fields, which says nothing now: a build on values starts
// from its values. c2 keeps the threads; c3 keeps none, so its window is the model's. c4 keeps no values: it starts by its fields.
const SAVED = {
  c1: { CTX_SIZE: "4096", EXTRA_ARGS: "--foo 1", MODEL_FILE: "m/model.gguf", PLACE_THREADS: "12", RUNNER: "llama-server" },
  c2: { THREADS: "8", RUNNER: "llama-server" },
  c3: { MODEL_FILE: "m/model.gguf", RUNNER: "llama-server" },
  c4: { THREADS: "8", TOP_P: "1.5", RUNNER: "llama-server" },
};
const VALUES = {
  c1: { context: "32768", parallel: "2", "flash-attention": true, "kv-cache": "f16", "all-experts-in-ram": false, "expert-layers-in-ram": "12", "top-p": "1.5" },
  c2: { threads: "8" },
  c3: {},
  c4: null,
};
const board = (k) => ({ editable: true, engine: "llama-server", engineId: KEPT_ON[k] ?? null, config: SAVED[k], values: VALUES[k] ?? null });
// The note above the rows of a build that keeps no values, its div whole by depth: its state, its words and its buttons; null where none
// is drawn.
const noteOf = (html) => {
  const s = String(html);
  const start = s.indexOf('<div class="cws-draft"');
  if (start < 0) return null;
  let depth = 0, end = s.length;
  for (const m of s.slice(start).matchAll(/<div\b|<\/div>/g)) {
    depth += m[0] === "</div>" ? -1 : 1;
    if (depth === 0) { end = start + m.index + m[0].length; break; }
  }
  const div = s.slice(start, end);
  return { state: (div.match(/data-t="cell-settings-draft" data-t-id="[^"]*" data-t-state="([a-z]+)"/) || [])[1] ?? null,
           words: [...div.matchAll(/<(p|li)(?: class="[^"]*")?>([^<]*)<\/\1>/g)].map((x) => x[2]),
           buttons: [...div.matchAll(/<button [^>]*(data-cell-settings-draft-[a-z]+)="[^"]*">([^<]*)<\/button>/g)].map((x) => [x[1], x[2]]) };
};

// ── before the form is given ──
let cs = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(ANSWER), admin: () => false });
out.unbound = { html: cs.html("c1", board("c1")), notEditable: cs.html("c1", { ...board("c1"), editable: false }),
                command: cs.html("cc", { editable: true, engine: "custom", config: { COMMAND: "bash ~/run_tts.sh $PORT" } }),
                vllm: cs.html("cv", { editable: true, engine: "vllm", engineId: "E2", config: { RUNNER: "vllm" }, values: { context: "8192", "gpu-memory": "0.9" } }),
                reserved: cs.html("cr", { editable: true, engine: "llama-server", config: {}, values: {} }),
                window: cs.html("c3", board("c3")),
                onFields: cs.html("c4", board("c4")),
                foot: cs.footHtml("c1"), open: await cs.open("c1"), fields: await cs.fields("c1"), saveSet: cs.saveAsSet("c1"),
                pick: cs.pickId("E5"), take: cs.takeAdvice("temperature"), value: cs.setValue("context", "1") };
const idle = out.unbound.html;
out.idle = {
  view: state(idle), controls: (idle.match(/data-cell-settings-value=/g) || []).length,
  eid: { state: (idle.match(/data-t="cell-settings-engine-id" data-t-id="c1" data-t-state="([a-z]+)"/) || [])[1],
         disabled: /data-t="cell-settings-engine-id"[^>]* disabled>/.test(idle),
         label: (idle.match(/<b class="eid-number">([^<]*)<\/b> <span class="cws-eid-engine">([^<]*)<\/span>/) || []).slice(1),
         counts: (idle.match(/<span class="cws-eid-note">([^<]*)<\/span>/) || [])[1], link: /<a class="cws-eid-link" href="\/engines"/.test(idle) },
  lead: (idle.match(/<p class="cw-lead">([^<]*)<\/p>/) || [])[1],
  rows: rows(idle),
  words: Object.fromEntries(["context", "flash-attention", "kv-cache", "all-experts-in-ram", "expert-layers-in-ram", "top-p", "temperature"].map((id) => [id, value(idle, id)])),
  lines: Object.fromEntries(["context", "threads", "temperature", "all-experts-in-ram", "flash-attention", "kv-cache", "lora-adapter", "top-p"].map((id) => [id, said(idle, id)])),
  commands: Object.fromEntries(["context", "temperature", "all-experts-in-ram", "flash-attention", "kv-cache"].map((id) => [id, command(idle, id)])),
  hints: Object.fromEntries(["top-p", "context", "kv-cache", "flash-attention"].map((id) => [id, hint(idle, id)])),
  lora: [rows(idle).find(([id]) => id === "lora-adapter")?.[1], value(idle, "lora-adapter")],
  note: noteOf(idle),
  advice: { temperature: advice(idle, "temperature"), topP: advice(idle, "top-p"), take: /data-cell-settings-advice=/.test(idle) },
  unplaced: unplaced(idle),
  groups: [...idle.matchAll(/data-cw-group="([^"]+)"[^>]*><p class="cws-group-head">([^<]*) <span class="cws-group-count">([^<]*)<\/span>/g)].map((m) => [m[1], m[2], m[3]]),
  top: /data-cw-layer="top"/.test(idle), open: /data-cell-settings-open="c1"/.test(idle), add: /data-t="cell-settings-add"/.test(idle),
  saveSet: /data-cell-settings-save-set=/.test(idle), line: /data-cw-layer="line"/.test(idle), hide: hidden(idle), shown: shownOnly(idle),
  fieldsBtn: { state: (idle.match(/data-cell-settings-fields="c1"[^>]*data-t-state="([a-z]+)"/) || [])[1],
               pressed: (idle.match(/data-cell-settings-fields="c1"[^>]*aria-pressed="([a-z]+)"/) || [])[1],
               words: (idle.match(/data-cell-settings-fields="c1"[^>]*>([^<]*)</) || [])[1] },
  host: { state: (idle.match(/id="cws-engine-c1"[^>]*data-t-state="([a-z]+)"/) || [])[1], hook: /data-t="cell-settings-fields-host"/.test(idle) },
  provenance: idle.includes(esc(en.cwSetProvenance)),
  changed: BuildEdit.changed({ A: "1", B: "" }, { A: "1", B: "x", C: "" }),
};
const other = (h, key) => ({ lead: (h.match(/<p class="cw-lead">([^<]*)<\/p>/) || [])[1], open: new RegExp(`data-cell-settings-open="${key}"`).test(h),
  fields: new RegExp(`data-cell-settings-fields="${key}"`).test(h), host: h.includes(`id="cws-engine-${key}"`), rows: rows(h),
  label: (h.match(/data-t="cell-settings-engine-id"[^>]*>(.*?) <span aria-hidden="true">/) || [])[1], empty: (h.match(/<p class="cw-empty">([^<]*)<\/p>/) || [])[1] ?? null,
  advice: /bv-advice/.test(h), hide: hidden(h), shown: shownOnly(h) });
out.others = { command: other(out.unbound.command, "cc"), vllm: other(out.unbound.vllm, "cv"), reserved: other(out.unbound.reserved, "cr"),
               window: { context: said(out.unbound.window, "context"), threads: said(out.unbound.window, "threads") } };
// ── a build on its fields, idle: its rows keep no value, and the note says why; a field it keeps is no value of its row ──
{
  const h = out.unbound.onFields;
  out.onFields = { states: [...new Set(rows(h).map(([, st]) => st))], words: [value(h, "threads"), value(h, "top-p")], note: noteOf(h),
                   counts: (h.match(/<span class="cws-eid-note">([^<]*)<\/span>/) || [])[1], controls: (h.match(/data-cell-settings-value=/g) || []).length,
                   open: /data-cell-settings-open="c4"/.test(h), hide: hidden(h), shown: shownOnly(h) };
}
// ── an engine that starts every build by its fields (E8): its rows keep no value, and the note names the engine ──
// The target language is a role held there, kept in a field of the seamless row (`roleFields`): a field the aliases carry, which the
// second half still shows on an ID whose builds start from their fields (R3) — there is no other place for the build's settings.
{
  const registry = globalThis.__stubReturns["llama-edit.runnerRegistry"];
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "seamless", roleFields: SEAMLESS_ROLES }];
  const seam = { ...ANSWER, roles: [{ id: "target-language", holder: "target-language" }],
    aliases: ANSWER.aliases.map((alias) => (alias.id === "target-language" ? { ...alias, commands: { E8: { words: ["--tgt-lang", "{v}"] } } } : alias)),
    engineIds: [...ANSWER.engineIds, { number: "E8", engine: "seamless", name: "speech", fromCommands: false, version: { kind: "package" },
                                       resolvedVersion: "v1", aliasFields: {} }] };
  const c8 = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(seam), admin: () => false });
  const h = c8.html("c8", { editable: true, engine: "seamless", engineId: "E8", config: { RUNNER: "seamless", TGT_LANG: "rus" }, values: null });
  out.engineFields = { rows: rows(h), word: value(h, "target-language"), note: noteOf(h), hide: hidden(h), shown: shownOnly(h),
                       carried: [...CellSettings.carried(c8.reading("c8"))], hides: CellSettings.hides(c8.reading("c8"), "SEAMLESS_TGT_LANG") };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = registry;
}
// ── an engine ID of llama.cpp with no command at all (#650): the model's advice named, never written — not left out with the rows ──
{
  const bare = { ...ANSWER, engineIds: [...ANSWER.engineIds, { number: "E7", engine: "llama-server", name: "bare", version: { kind: "package" },
                                                               resolvedVersion: "v1.1.0", fromCommands: true, aliasFields: {} }] };
  const c7 = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(bare), admin: () => false });
  const h = c7.html("c7", { editable: true, engine: "llama-server", engineId: "E7", config: { MODEL_FILE: "m/model.gguf", RUNNER: "llama-server" }, values: {} });
  out.bareId = { rows: rows(h).length, empty: (h.match(/<p class="cw-empty">([^<]*)<\/p>/) || [])[1] ?? null, unplaced: unplaced(h) };
}

// ── the aliases unread: said, not blank; and the retry ──
{
  const dead = new Aliases(ANSWER, { read: false });
  dead.reply = Promise.reject(new Error("no aliases"));
  const cd = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: dead, admin: () => false });
  const reading = cd.html("c1", board("c1"));
  await cd.ensureAliases();
  const unread = cd.valuesHtml("c1");
  out.aliasesUnread = { reading: reading.includes(esc(en.bvCatalogReading)), eid: /data-cw-layer="engine-id"/.test(reading),
                        unread: unread.includes(esc(en.bvCatalogUnread)), retry: /data-cell-settings-retry="c1"/.test(unread), rows: rows(unread).length };
  dead.reply = null;
  await cd.ensureAliases(undefined, true);
  out.aliasesRetried = { reads: dead.reads, rows: rows(cd.valuesHtml("c1")).length };
}

// ── the provenance line: the set the build was launched from, in its three states (issue #205) ──
{
  const SETS = [{ id: "cool", name: "Cool set", source: "owner", values: { context: 8192 } },
                { id: "noname", name: "", source: "owner", values: { context: 4096 } }];
  const catP = new Catalog({ meanings: DICT, sets: SETS });
  // A set's window is named by the alias that holds the role of the window (#651 step 5.4c, finding 2 «Basic»): the answer says who.
  const cp = new CellSettings({ catalog: catP, aliases: new Aliases({ ...ANSWER, roles: [{ id: "context", holder: "context" }] }), admin: () => false });
  const WHEN = { lang: "en", now: Date.UTC(2026, 10, 20, 16, 0, 0), timeZone: "UTC" };
  cp.when = () => WHEN;
  const TAKEN = Date.UTC(2026, 10, 20, 12, 0, 0) / 1000;
  const mark = { id: "cool", name: "Name at the taking", takenAt: TAKEN };
  const boardWith = (provenance) => ({ editable: true, engine: "llama-server", engineId: "E1", config: SAVED.c1, values: VALUES.c1, provenance });
  const lineOf = (html) => (html.match(/<p class="cws-note" data-t="cell-settings-provenance" data-t-state="([a-z]+)">([^<]*)<\/p>/) || []).slice(1);
  const absent = cp.html("c1", boardWith(null));
  const named = cp.html("c2", boardWith(mark));
  const gone = cp.html("c3", boardWith({ id: "deleted", name: "Gone set", takenAt: TAKEN }));
  SETS[0].name = "Renamed set";
  const renamed = cp.html("c2", boardWith(mark));
  const noname = cp.html("c4", boardWith({ id: "noname", name: "", takenAt: TAKEN }));
  const timeless = cp.html("c5", boardWith({ id: "cool", name: "x", takenAt: "not a moment" }));
  cp.html("c2", { editable: true, engine: "llama-server" });
  const kept = cp.valuesHtml("c2");
  const cleared = cp.html("c2", boardWith(null));
  const { LastStop } = await import(pathToFileURL(root + "/last-stop.js").href);
  const whenWord = new LastStop({ state: "known", at: TAKEN }, WHEN).written(true);
  out.provenance = {
    absent: { line: lineOf(absent), honest: absent.includes(esc(en.cwSetProvenance)) },
    named: { line: lineOf(named), liveName: named.includes("Cool set"), storedName: named.includes("Name at the taking"),
             honest: named.includes(esc(en.cwSetProvenance)),
             words: named.includes(esc(en.cwSetProvenanceFrom.replace("{name}", "Cool set").replace("{when}", whenWord))) },
    gone: { line: lineOf(gone), honest: gone.includes(esc(en.cwSetProvenance)), name: gone.includes("Gone set"),
            hook: /data-t="cell-settings-provenance"/.test(gone) },
    renamed: { line: lineOf(renamed), old: renamed.includes("Cool set") },
    noname: lineOf(noname),
    timeless: lineOf(timeless),
    kept: kept.includes("Renamed set"),
    cleared: lineOf(cleared),
    rule: [CellSettings.provenance(null, SETS, WHEN).state, CellSettings.provenance(mark, SETS, WHEN).state,
           CellSettings.provenance({ id: "deleted" }, SETS, WHEN).state, CellSettings.provenance(mark, [], WHEN).state],
  };
}

// ── bound ──
const asked = [];
let answer = true;
const confirm = async (text, opts) => { asked.push([text, opts]); return answer; };
let adminYes = false;
const writesSeen = [];
const fresh = () => new Form(JSON.parse(JSON.stringify(SAVED)), JSON.parse(JSON.stringify(VALUES)));
let form = fresh();
const cat = new Catalog({ meanings: DICT });
const ALIASES = new Aliases(ANSWER);
// The line as the controller builds it (POST /api/llama-command-preview with runnerCommand): each asking waits until the test answers it.
const lineAsks = [];
const lineAsk = (config, hostId, engineId, values) => new Promise((resolve) => lineAsks.push({ config: { ...config }, hostId, engineId,
  values: values ? { ...values } : null, resolve }));
// What a save on a tried engine ID would keep the build on, as the controller says it (POST /api/aliases/basis): each asking waits until
// the test answers or refuses it.
const basisAsks = [];
const basisAsk = (config, engineId, values) => new Promise((resolve, reject) => basisAsks.push({ config: { ...config }, engineId,
  values: values ? { ...values } : null, resolve, reject }));
// What the fields of a build on its fields say as values (GET /api/aliases/lines?cell=): each asking waits until the test answers it.
const draftAsks = [];
const draftAsk = (cellId) => new Promise((resolve, reject) => draftAsks.push({ cellId, resolve, reject }));
// The page's toasts: what the tab says when it refuses an Apply before asking.
const TOAST = { textContent: "", classList: { add() {}, remove() {} } };
globalThis.__fields = { ...(globalThis.__fields || {}), toast: TOAST };
CellSettings.LINE_WAIT = 0;
let P = page();
let A = P.cell("c1");
// The marks of the models as the controller keeps them (GET /api/model-fits): none of c1's model here; the grid's own block pins them.
const NO_FITS = () => new ModelFitsReading({ get: async () => ({ ok: true, fits: {} }), post: async () => ({ ok: false, error: "not here" }) });
cs = new CellSettings({ catalog: cat, aliases: ALIASES, admin: () => adminYes, line: lineAsk, basis: basisAsk, draft: draftAsk, fits: NO_FITS() });
cs.bind(P.doc, { form, confirm, admin: () => adminYes, catalog: cat, write: (cfg) => { writesSeen.push(cfg); return true; } });
cs.bind(P.doc, { form, confirm });
out.bound = { listeners: Object.fromEntries(Object.entries(form.listeners).map(([k, v]) => [k, v.length])),
              doc: P.doc.listeners, editor: !!cs.editor };
out.noKeeper = [typeof cs.keeps, typeof form.keepBy];

// The launch sets arrive: one read while it is being read; a fresh one reads again.
cat.data = null;
cs.html("c1", board("c1"));
await cs.ensureDictionary(P.doc, false);
await cs.ensureDictionary(P.doc, true);
out.readState = { reads: cat.reads, data: !!cat.data };

// ── open: the form is filled for the build, the rows gain controls ──
out.open = await cs.open("c1", P.doc);
out.openFill = form.calls.filter((c) => c[0] === "fill");
const held = A.view._outer;
out.openHtml = {
  view: state(held), top: /data-cw-layer="top"/.test(held), query: /data-cell-settings-query="c1"/.test(held),
  onlyWords: (held.match(/checked> ([^<]*)<\/label>/) || [])[1],
  eid: { state: (held.match(/data-t="cell-settings-engine-id" data-t-id="c1" data-t-state="([a-z]+)"/) || [])[1],
         disabled: /data-t="cell-settings-engine-id"[^>]* disabled>/.test(held) },
  context: [input(held, "context"), /inputmode="decimal" id="bv-context"/.test(held)],
  topP: [input(held, "top-p"), hint(held, "top-p")],
  flash: [...rowOf(held, "flash-attention").matchAll(/aria-pressed="(true|false)" data-cell-settings-value="flash-attention" data-cell-settings-word="([01]?)">([^<]*)</g)].map((m) => [m[2], m[1] === "true", m[3]]),
  kv: [...rowOf(held, "kv-cache").matchAll(/role="option" aria-selected="(true|false)"[^>]* data-vc-value="([^"]*)"/g)].map((m) => [m[2], m[1] === "true"]),
  lora: [input(held, "lora-adapter"), rows(held).find(([id]) => id === "lora-adapter")?.[1]],
  draft: [draftAsks.length, noteOf(held)],
  take: [...held.matchAll(/data-cell-settings-advice="([^"]+)" data-t="cell-settings-advice" data-t-id="c1:[^"]+"/g)].map((m) => m[1]),
  star: /data-cell-settings-star=|class="cws-star/.test(held),
  actions: { add: /data-t="cell-settings-add"/.test(held), saveSet: /data-cell-settings-save-set=/.test(held), fields: /data-cell-settings-fields="c1"/.test(held) },
  hide: hidden(held), shown: shownOnly(held),
  foot: A.foot.innerHTML,
};

// ── the line: asked once the form holds the build, said «asking» at once, drawn by source when answered ──
out.lineAsking = state(A.layer("line")._outer);
await tick();
out.lineAsked = lineAsks.map((one) => [one.hostId, one.engineId, one.values?.context, one.config.CTX_SIZE]);
// A line of values names the source of each word itself (#651): the controller lays it unit by unit.
lineAsks[0].resolve({ ok: true, tokens: ["/opt/llama/llama-server", "--model", "/models/m/model.gguf", "--n-gpu-layers", "99", "--ctx-size", "32768", "--threads", "12",
                                          "--parallel", "2", "--foo", "1"],
  sources: ["service", "service", "service", "service", "service", "alias", "alias", "build", "build", "alias", "alias", "own", "own"] });
await tick();
{
  const html = A.layer("line")._outer;
  out.line = { state: state(html), words: lineWords(html),
               legend: [...(html.split('<p class="bv-line-legend">')[1] || "").matchAll(/<span class="bv-src-([a-z]+)">([^<]*)<\/span>/g)].map((m) => [m[1], m[2]]) };
}

// ── the search and «only set or advised»: classes on rows, groups and the second half's fields, never a redraw ──
{
  const cls = () => ({ t: {}, toggle(n, on) { this.t[n] = on; }, contains(n) { return !!this.t[n]; } });
  const row = (id) => { const el = { dataset: { cwAlias: id }, classList: cls() }; A.view.aliasRows.push(el); return el; };
  const group = (id, members) => { const el = { dataset: { cwGroup: id }, classList: cls(), querySelectorAll: (s) => (s === "[data-cw-alias]" ? members : []) }; A.view.groupRows.push(el); return el; };
  const field = (f, parked = false) => { const el = { dataset: { field: f }, classList: cls(), closest: (s) => (parked && s.includes("[hidden]") ? {} : null) };
    A.view.fieldRows.push(el); return el; };
  const context = row("context"), temperature = row("temperature"), threads = row("threads");
  const groups = [group("tabContext", [context]), group("tabChat", [temperature]), group("tabPerformance", [threads])];
  // The second half's fields: the build's own words, two empty fields of a group, a field an alias of E1 keeps (CTX_SIZE, with a value),
  // and an empty field of a panel its runner put away; the editor's groups of them, and the note of the fields «only set» puts away.
  const extra = field("EXTRA_ARGS"), key = field("API_KEY"), cors = field("CORS_ORIGINS"), ctx = field("CTX_SIZE"), parked = field("PKG_WORD", true);
  // MMAP: a field of the editor no alias carries and no start of a build on values reads (the controller's `serviceFields` leave it out).
  const mmap = field("MMAP");
  const egroup = (members) => { const el = { classList: cls(), querySelectorAll: (s) => (s === ".field[data-field]" ? members : []) }; A.view.editorGroups.push(el); return el; };
  const editorGroups = [egroup([key, cors]), egroup([ctx]), egroup([extra]), egroup([mmap])];
  const moreWords = { textContent: "" };
  const more = { hidden: true, querySelector: (s) => (s === "[data-cws-more-words]" ? moreWords : null) };
  A.view.layers["[data-cws-more]"] = more;
  const before = P.paints['layer values c1 |inner'] || 0;
  const off = (el) => !!el.classList.t["cws-off"];
  const snap = () => ({ context: { ...context.classList.t }, temperature: { ...temperature.classList.t }, threads: { ...threads.classList.t },
    groups: groups.map((g) => !!g.classList.t["cws-off"]), extra: off(extra), key: off(key), cors: off(cors), ctx: off(ctx), parked: off(parked), mmap: off(mmap),
    found: !!key.classList.t["cws-found"], editorGroups: editorGroups.map(off), more: [more.hidden, moreWords.textContent] });
  cs.query = "--temp"; cs.applyFilter(P.doc); out.filterFound = snap();
  cs.query = "32768"; cs.applyFilter(P.doc); out.filterValue = snap();
  cs.query = ""; cs.applyFilter(P.doc); out.filterSet = snap();
  cs.onlySet = false; cs.applyFilter(P.doc); out.filterAll = snap();
  cs.onlySet = true; cs.applyFilter(P.doc);
  out.filterPaints = (P.paints['layer values c1 |inner'] || 0) - before;
  // «Показать все» under the fields: «only set» let go, the fields it put away stand again, the note goes.
  out.filterShowAll = [cs.showAllFields(P.doc), cs.onlySet, off(key), off(cors), more.hidden];
  cs.onlySet = true; cs.applyFilter(P.doc);
  // A word its template refuses stays in sight under «only set», advised or not: Apply waits until it is fixed or cleared.
  {
    const refusedRow = row("response-length");
    const was = form.values;
    form.values = { ...was, "response-length": "-" };
    cs.applyFilter(P.doc);
    const shown = off(refusedRow);
    form.values = was;
    cs.applyFilter(P.doc);
    out.filterRefused = [shown, off(refusedRow)];
  }
  // The row the keyboard stands in never goes from under the caret (#750): a value typed into a row the search had found and erased again, a field of
  // the second half erased for another word; and an erased field that was saved stays until it is applied, wherever the caret goes.
  {
    const at = (row) => { P.doc.activeElement = row && { closest: (s) => (s === "[data-cw-alias], .field[data-field]" ? row : null) }; cs.applyFilter(P.doc); };
    const seen = [];
    for (const row of [threads, key, null]) { at(row); seen.push([off(threads), off(key)]); }
    const { base } = cs.edit;
    cs.edit.base = { ...base, config: { ...base.config, API_KEY: "word" } }; cs.applyFilter(P.doc); seen.push([off(threads), off(key)]);
    cs.edit.base = base; cs.applyFilter(P.doc); seen.push([off(threads), off(key)]);
    out.filterCaret = seen;
  }
  // A build on its fields (c4) on an ID whose builds start from values: the second half shows it its service fields alone, as it shows a
  // build on values (#651 step 5.4c, the remainder's R3: `CellSettings.hides`) — the fields of its aliases and a field outside them (MMAP)
  // are away, and the note does not count them; a service field with no word (API_KEY) is the half's and counted. PARALLEL holds a word,
  // TOP_K none.
  {
    const had = new Set(P.doc.els.keys());
    cs.html("c4", board("c4"));  // the board draws the build: its engine ID, E1, and its fields
    const F = P.cell("c4");
    const own = (f) => { const el = { dataset: { field: f }, classList: cls(), closest: () => null }; F.view.fieldRows.push(el); return el; };
    const parallel = own("PARALLEL"), topK = own("TOP_K"), mmapOwn = own("MMAP"), keyOwn = own("API_KEY");
    const group4 = (members) => { const el = { classList: cls(), querySelectorAll: (s) => (s === ".field[data-field]" ? members : []) }; F.view.editorGroups.push(el); return el; };
    const groups4 = [group4([parallel]), group4([topK, mmapOwn])];
    const words4 = { textContent: "" };
    const more4 = { hidden: true, querySelector: (s) => (s === "[data-cws-more-words]" ? words4 : null) };
    F.view.layers["[data-cws-more]"] = more4;
    const { now } = cs.edit;
    cs.edit.now = { ...now, config: { ...now.config, PARALLEL: "2" } };
    cs.applyFilter(P.doc, "c4");
    cs.edit.now = now;
    out.filterOnFields = { parallel: off(parallel), topK: off(topK), mmap: off(mmapOwn), key: off(keyOwn), editorGroups: groups4.map(off),
                           more: [more4.hidden, words4.textContent] };
    for (const k of [...P.doc.els.keys()]) if (!had.has(k)) P.doc.els.delete(k);
  }
  A.view.aliasRows.length = 0; A.view.groupRows.length = 0; A.view.fieldRows.length = 0; A.view.editorGroups.length = 0;
  delete A.view.layers["[data-cws-more]"];
}

// ── the same said by the markup (#750): the block of the build is written again by every reading of the board, and its rows never stand unfiltered ──
{
  const form2 = fresh(), P2 = page();
  P2.cell("c1");
  const c2 = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(ANSWER), line: async () => null, draft: draftAsk, fits: NO_FITS() });
  const idleRows = drawnRows(c2.html("c1", board("c1")));
  c2.bind(P2.doc, { form: form2, confirm });
  await c2.open("c1", P2.doc);
  // As the board draws it: whole, with the config and the values the board has.
  const look = () => drawnRows(c2.html("c1", board("c1")));
  const drawn = { idle: idleRows, set: look() };
  c2.query = "--TEMP "; drawn.command = look();
  c2.query = "32768"; drawn.value = look();
  c2.query = "no such alias"; drawn.none = look();
  c2.query = ""; c2.onlySet = false; drawn.every = look();
  c2.onlySet = true;
  // A number erased, for another to be typed: its row stays under the caret. A row that was empty and is let empty goes as before.
  c2.setValue("context", "", P2.doc); drawn.erased = look();
  c2.setValue("context", "9", P2.doc); drawn.typed = look();
  c2.setValue("context", "", P2.doc);
  c2.setValue("top-p", "0.9", P2.doc);   // the build keeps a word its alias refuses: Apply would wait for it
  drawn.saved = await c2.apply(P2.doc); drawn.applied = look();
  // Another build drawn beside the one the form holds is not searched, and shows its rows whole.
  c2.query = "--temp"; drawn.other = drawnRows(c2.html("c2", board("c2")));
  out.drawnFilter = drawn;
}

// ── a value written: the form takes it into its values, no field touched; the row says changed, the foot names the alias, the caret
// comes back ──
let writes = 0;
form.onWrite = () => { writes += 1; cs.sync(P.doc); };
const valuesSel = 'layer values c1 |inner';
const beforePaint = P.paints[valuesSel] || 0;
const inSight = [];
P.doc.activeElement = { id: "bv-context", selectionStart: 4, selectionEnd: 4, closest: (s) => (["[data-cell-settings-view]", "[data-stage-list]"].includes(s) ? A.view : null),
                        matches: (s) => s.split(", ").includes("input"), scrollIntoView: (how) => { inSight.push(how); } };
P.doc.ids.set("bv-context", { focus() { this.focused = (this.focused || 0) + 1; }, setSelectionRange(a, b) { this.range = [a, b]; } });
out.setContext = cs.setValue("context", "8192", P.doc);
{
  const body = A.layer("values")._inner;
  out.afterSet = { puts: form.calls.filter((c) => c[0] === "values").map((c) => c[1].context), field: form.fields.CTX_SIZE,
                   row: rows(body).find(([id]) => id === "context")?.[1], words: said(body, "context"),
                   dirty: cs.dirty(), values: cs.valuesDirty(), foot: A.foot.innerHTML, paints: (P.paints[valuesSel] || 0) - beforePaint, writes,
                   focus: [P.doc.ids.get("bv-context").focused, P.doc.ids.get("bv-context").range] };
}
// Issue #652: the bar never lies over the field with the keyboard. Drawn, it brings that field in sight; so does a press on that very field while
// it stands. A press on anything else moves nothing: «▾» of another row leaves the keyboard where it was, a star of the list has it itself. It moves
// nothing for a keyboard elsewhere, and nothing once there is no bar.
{
  const field = P.doc.activeElement, press = (target) => P.doc.byKind.click[1]({ target }), seen = [inSight.length], moved = [];
  press(field);
  seen.push(inSight.length);
  press({ matches: () => false });
  press({ matches: field.matches });   // a field that takes no keyboard, shut as it is
  const other = (name, matches, closest) => { const el = { matches, closest, scrollIntoView: () => { moved.push(name); } }; P.doc.activeElement = el; press(el); };
  other("a star of the list", () => false, field.closest);
  other("a field outside the list", field.matches, () => null);
  P.doc.activeElement = field;
  seen.push(inSight.length);
  cs.setValue("context", "32768", P.doc);
  press(field);
  seen.push(inSight.length);
  out.inSight = { seen, moved, how: inSight[0], bar: A.foot.innerHTML };
}
P.doc.activeElement = null;
out.back = { dirty: cs.dirty(), values: cs.valuesDirty(), foot: A.foot.innerHTML };
// Issue #652: what the bar says — four names and how many more, whole in its hover too; of a build that runs, that it keeps its old settings; its
// two buttons by their words, shut while a save is on its way. Nothing changed: nothing.
{
  const { SettingsBar } = await import("../static/js/settings-bar.js");
  const read = (changed, state) => {
    const html = SettingsBar.html("c1", changed, state);
    return { tip: (html.match(/class="cw-dirty-text" title="([^"]*)"/) || [])[1], words: (html.match(/class="cw-dirty-text"[^>]*>([^<]*)</) || [])[1],
             buttons: [...html.matchAll(/<button[^>]*?( disabled)?>([^<]*)</g)].map((m) => [m[2], !m[1]]) };
  };
  out.barSays = [read(["a<1>", "b", "c", "d", "e", "f"], { running: true }), read(["a", "b", "c", "d"]), read(["a"], { busy: true }), SettingsBar.html("c1", [], { running: true })];
}

// A space typed before the next word stays in the box: the value is read trimmed, and the box the hand types in gets the hand's text
// back; a value another hand wrote meanwhile is drawn as it is.
{
  const drawn = () => input(A.layer("values")._inner, "chat-template");
  const again = { kept: null, get value() { return this.kept ?? drawn(); }, set value(v) { this.kept = v; }, focus() {}, setSelectionRange(a, b) { this.range = [a, b]; } };
  P.doc.ids.set("bv-chat-template", again);
  const typing = (value) => { P.doc.activeElement = { id: "bv-chat-template", value, selectionStart: value.length, selectionEnd: value.length,
    closest: (s) => (s === "[data-cell-settings-view]" ? A.view : null) }; again.kept = null; };
  typing("chatml ");
  cs.setValue("chat-template", "chatml ", P.doc);
  out.space = [again.value, drawn(), again.range, form.values["chat-template"]];
  typing("chatml ");
  form.values = { ...form.values, "chat-template": "llama3" };
  cs.sync(P.doc);
  out.spaceOther = [again.value, drawn()];
  P.doc.activeElement = null;
  cs.setValue("chat-template", "", P.doc);
  out.spaceBack = cs.valuesDirty();
}

// A word the template refuses, typed on the way to one it takes: the box keeps it, the hint says why; then the value.
{
  const typed = (word) => { cs.setValue("response-length", word, P.doc); const body = A.layer("values")._inner;
    return [rows(body).find(([id]) => id === "response-length")?.[1], input(body, "response-length"), hint(body, "response-length"), said(body, "response-length")]; };
  out.typing = [typed("-"), typed("-1")];
  cs.setValue("response-length", "", P.doc);
  out.typingBack = cs.valuesDirty();
}

// A switch and a list: the words the controls answer with, the values they write — a switch's true or false, a list's word.
cs.setValue("flash-attention", "0", P.doc);
cs.setValue("kv-cache", "q8_0", P.doc);
{
  const now = form.valuesNow();
  out.switchList = { said: [now["flash-attention"], now["kv-cache"]], values: cs.valuesDirty(), names: cs.changedNames("c1") };
}
{
  // Every switch can say no value: the form writes no field it states itself, and a switch with no value writes no flag (#651 step 5).
  const segs = (id) => [...rowOf(A.layer("values")._inner, id).matchAll(new RegExp(`data-cell-settings-value="${id}" data-cell-settings-word="([01]?)"`, "g"))].map((m) => m[1]);
  const unset = cs.setValue("flash-attention", "", P.doc);
  const body = A.layer("values")._inner;
  out.switchUnset = [unset, Object.hasOwn(form.valuesNow(), "flash-attention"), rows(body).find(([id]) => id === "flash-attention")?.[1],
                     said(body, "flash-attention"), segs("flash-attention"), segs("prompt-cache")];
}
cs.setValue("prompt-cache", "1", P.doc);
{
  const body = A.layer("values")._inner;
  out.promptCache = [form.valuesNow()["prompt-cache"], said(body, "prompt-cache")];
}
cs.setValue("prompt-cache", "", P.doc);
{
  const body = A.layer("values")._inner;
  out.promptCache.push(Object.hasOwn(form.valuesNow(), "prompt-cache"), rows(body).find(([id]) => id === "prompt-cache")?.[1], said(body, "prompt-cache"));
}
cs.setValue("flash-attention", "1", P.doc);
cs.setValue("kv-cache", "f16", P.doc);
out.switchBack = cs.valuesDirty();
// An alias no field of a build ever kept (a LoRA adapter): its value is the build's like any other's.
{
  const took = cs.setValue("lora-adapter", "a.gguf", P.doc);
  const body = A.layer("values")._inner;
  out.lora = [took, form.valuesNow()["lora-adapter"], rows(body).find(([id]) => id === "lora-adapter")?.[1], said(body, "lora-adapter")];
  cs.setValue("lora-adapter", "", P.doc);
}
// The model's advice taken: written as the value; the row then says the advice is its value.
out.advice = { take: cs.takeAdvice("temperature", P.doc), value: form.valuesNow().temperature };
{
  const body = A.layer("values")._inner;
  out.advice.row = [rows(body).find(([id]) => id === "temperature")?.[1], advice(body, "temperature")];
}
out.advice.none = [cs.takeAdvice("context", P.doc), cs.takeAdvice("lora-adapter", P.doc)];
cs.setValue("temperature", "", P.doc);
out.advice.back = cs.valuesDirty();
out.noField = form.calls.filter((c) => c[0] !== "values" && c[0] !== "fill").length;
form.onWrite = null;

// ── the engine ID: the picker is the grid of engine IDs (#720); any other ID tried first, with the values «Take» keeps; taken, applied ──
{
  out.picker = { opened: cs.togglePicker(P.doc) };
  const html = A.layer("engine-id")._outer;
  out.picker.state = state(html);
  out.picker.cards = idCards(html);
  out.picker.pills = pills(html);
  out.picker.tiles = idTiles(html);
  out.picker.legend = cardWords((html.match(/<div class="fit-grid-legend"[^>]*>(.*?)<\/div>/) || [])[1]);
  out.picker.menus = (html.match(/class="ui-menu/g) || []).length;
  out.picker.grid = (html.match(/data-fit-grid="([^"]+)"/) || [])[1] ?? null;
  const calls = form.calls.length;
  out.picker.refused = [cs.pickId("E6", P.doc), cs.pickId("E9", P.doc), form.calls.length - calls];
  // The ID the build is on: the picker closes, nothing is tried or taken.
  out.picker.current = [cs.pickId("E1", P.doc), cs.picking, cs.trial, form.calls.length - calls];
  // An ID of the build's own engine is tried first, as any other (the owner's mockup 3: E1 → E2, both llama.cpp): the aliases with a value
  // and no command on it named with their values, the advice no command of it places, the trial above the list, its two buttons.
  cs.togglePicker(P.doc);
  out.picker.sameTried = { tried: cs.pickId("E5", P.doc), trial: cs.trial, calls: form.calls.length - calls, idChanged: cs.idChanged() };
  // Until the controller says what a save on E5 would keep the build on, the trial promises no line: it says where to look (#650 round 3).
  {
    const unknown = A.layer("engine-id")._outer;
    out.picker.sameUnknown = { state: trialState(unknown), words: trialWords(unknown).slice(0, 2) };
  }
  await tick();
  const sameAsk = basisAsks.at(-1);
  out.picker.sameAsk = { asks: basisAsks.length, engineId: sameAsk?.engineId, values: Object.keys(sameAsk?.values || {}).sort(), runner: sameAsk?.config.RUNNER };
  // E5 on values: a save there keeps the build on the values «Take» leaves it.
  sameAsk?.resolve("values");
  await tick();
  const sameTrial = A.layer("engine-id")._outer;
  out.picker.sameState = trialState(sameTrial);
  out.picker.sameWords = trialWords(sameTrial);
  out.picker.sameAbove = sameTrial.indexOf('class="cws-trial"') > 0 && sameTrial.indexOf('class="cws-trial"') < sameTrial.indexOf('class="fit-grid-box"');
  out.picker.sameMarked = { trial: [...sameTrial.matchAll(/class="engine-version[^"]* is-trial[^"]*" data-cell-settings-pick="([^"]+)"/g)].map((m) => m[1]),
                            now: [...sameTrial.matchAll(/class="engine-version[^"]* is-on[^"]*" data-cell-settings-pick="([^"]+)"/g)].map((m) => m[1]),
                            words: idCards(sameTrial).filter(([id]) => ["E1", "E5"].includes(id)).map((card) => [card[0], card[1], card[3].at(-1), card[4].split(" · ").at(-1)]) };
  out.picker.sameButtons = [/data-cell-settings-take="E5"/.test(sameTrial), /data-cell-settings-trial-cancel="c1"/.test(sameTrial)];
  out.picker.same = { took: cs.takeId("E5", P.doc), calls: form.calls.slice(calls), picking: cs.picking, dirty: cs.dirty(), values: cs.valuesDirty(),
                      idChanged: cs.idChanged(), foot: A.foot.innerHTML };
  const body = A.layer("values")._inner;
  const eid = A.layer("engine-id")._outer;
  out.picker.onE5 = { rows: rows(body).map(([id]) => id), counts: (eid.match(/<span class="cws-eid-note">([^<]*)<\/span>/) || [])[1],
                      label: (eid.match(/<b class="eid-number">([^<]*)<\/b> <span class="eid-name">([^<]*)<\/span> <span class="cws-eid-engine">([^<]*)<\/span>/) || []).slice(1),
                      unplaced: unplaced(body), hide: hidden(A.layer("hide")._outer), shown: shownOnly(A.layer("hide")._outer) };
  answer = false;
  out.picker.leave = await cs.leave("c2", P.doc);
  answer = true;
  // Another engine: tried first — what leaves the line and what its commands refuse are said before the taking.
  out.picker.trial = cs.pickId("E2", P.doc);
  await tick();
  // The asking carries the config «Взять» leaves and the values it keeps there.
  const e2Ask = basisAsks.at(-1);
  out.picker.e2Ask = { engineId: e2Ask?.engineId, values: Object.keys(e2Ask?.values || {}).sort(), runner: e2Ask?.config.RUNNER };
  // E2 on values — its engine moved, the build's values not empty, the two lines agree: the mockup's words.
  e2Ask?.resolve("values");
  await tick();
  const trial = A.layer("engine-id")._outer;
  out.picker.trialState = trialState(trial);
  out.picker.trialWords = trialWords(trial);
  out.picker.trialButtons = [/data-cell-settings-take="E2"/.test(trial), /data-cell-settings-trial-cancel="c1"/.test(trial), form.calls.filter((c) => c[0] === "pick").length];
  cs.cancelTrial(P.doc);
  out.picker.cancelled = [cs.trial, /cws-trial/.test(A.layer("engine-id")._outer)];
  cs.pickId("E2", P.doc);
  await tick();
  const late = basisAsks.at(-1);
  const before = form.calls.length;
  out.picker.taken = { took: cs.takeId("E2", P.doc), calls: form.calls.slice(before), names: cs.changedNames("c1"), runner: form.runner(),
                       rows: rows(A.layer("values")._inner).length, lead: (A.lead().match(/<p class="cw-lead">([^<]*)<\/p>/) || [])[1] };
  // The answer for a trial that ended with the taking is let go: no trial comes back.
  late?.resolve("values");
  await tick();
  out.picker.lateAnswer = [cs.trial, cs.trialBasis, /cws-trial/.test(A.layer("engine-id")._outer)];
  cs.discard();
  out.picker.discarded = { id: form.engineId(), runner: form.runner(), values: form.valuesNow(), pending: cs.pending(), foot: A.foot.innerHTML, picking: cs.picking };
  // The answer of a trial another trial replaced is let go; a refused asking — no answer — leaves the trial saying where to look.
  cs.togglePicker(P.doc);
  cs.pickId("E5", P.doc);
  await tick();
  const replaced = basisAsks.at(-1);
  cs.pickId("E2", P.doc);
  await tick();
  const refused = basisAsks.at(-1);
  replaced?.resolve("values");
  await tick();
  const stale = { trial: cs.trial, state: trialState(A.layer("engine-id")._outer) };
  refused?.reject(new Error("no answer"));
  await tick();
  const unanswered = A.layer("engine-id")._outer;
  out.picker.unknown = { two: replaced !== refused, stale, state: trialState(unanswered), words: trialWords(unanswered).slice(0, 3),
                         buttons: [/data-cell-settings-take="E2"/.test(unanswered), /data-cell-settings-trial-cancel="c1"/.test(unanswered)] };
  cs.cancelTrial(P.doc);
  // A pick the form cannot say before it (note 18165: a package's start mounts its own fields) is not asked about: no answer could be the
  // save's, and the trial says where to look after the choice.
  form.unsaid.add("vllm");
  const asked = basisAsks.length;
  cs.pickId("E2", P.doc);
  await tick();
  const unsaid = A.layer("engine-id")._outer;
  out.picker.unsaid = { asks: basisAsks.length - asked, trial: cs.trial, state: trialState(unsaid), words: trialWords(unsaid).slice(0, 2) };
  form.unsaid.delete("vllm");
  cs.cancelTrial(P.doc);
  cs.togglePicker(P.doc);
}

// ── the picker's grid (#720, the owner's variant Б): the build's model's marks order it — seen working, said, then the IDs on the build's
// machine —; the filters and the search; a star sets the mark and picks nothing; no ID is refused for the model's file (basalt and strata,
// which the form's own rule refuses here, are offered and tried); an engine the registry lacks is refused in words; a build of no model
// file draws no star and says no fault ──
{
  const posts = [];
  const FITS = { m: { E4: { source: "auto", at: 1766102400 }, E2: { source: "manual", at: null } }, other: { E1: { source: "manual", at: null } } };
  const reader = new ModelFitsReading({
    get: async () => ({ ok: true, fits: FITS }),
    post: async (path, body) => {
      posts.push([path, body]);
      const now = { ...(reader.fits?.[body.model] || {}) };
      if (body.fit) now[body.engineId] = { source: "manual", at: null }; else delete now[body.engineId];
      return { ok: true, model: body.model, engineId: body.engineId, fit: body.fit, fits: now };
    },
  });
  const ghost = { ...ANSWER, engineIds: [...ANSWER.engineIds, { number: "E10", engine: "ghost", name: "", version: { kind: "package" },
                                                                resolvedVersion: "v9", fromCommands: true, aliasFields: {} }] };
  const fg = fresh();
  const G = page();
  const GC = G.cell("c1");
  let admin = true;
  // The engines' catalog says what each engine does and what the owner wrote of it; of basalt it says nothing.
  const engines = new Catalog({ meanings: DICT, engineCatalog: [{ id: "vllm", labelKey: "runnerVllm", registered: true, jobs: ["llm", "asr"], note: "Loads whole" },
                                                                     { id: "llama-server", labelKey: "runnerLlama", registered: true, jobs: ["llm"] }] });
  const cg = new CellSettings({ catalog: engines, aliases: new Aliases(ghost), admin: () => admin, basis: () => new Promise(() => {}), fits: reader });
  cg.bind(G.doc, { form: fg, confirm });
  await cg.open("c1", G.doc);
  const opened = cg.togglePicker(G.doc);
  const before = idCards(GC.layer("engine-id")._outer).map(([id]) => id);
  await tick();
  const html = GC.layer("engine-id")._outer;
  out.grid = { opened, before, state: reader.state, cards: idCards(html), tiles: idTiles(html), pills: pills(html), stars: fitStars(html),
               lit: (html.match(/class="fit-card-star is-on"/g) || []).length, empty: /data-t="fit-grid-empty"[^>]*data-t-state="filter" data-fit-none hidden/.test(html) };
  const box = { dataset: { fitGrid: "settings:c1" }, querySelectorAll: () => [], querySelector: () => null };
  const view = { dataset: { cellSettingsView: "c1" } };
  const inGrid = (match, dataset, extra = {}) => {
    const el = { dataset, ...extra };
    el.closest = (sel) => (sel === match ? el : sel === "[data-fit-grid]" ? box : sel === "[data-cell-settings-view]" ? view : null);
    return el;
  };
  const shown = () => idCards(GC.layer("engine-id")._outer).map(([id]) => id);
  // The filters: the marked, the machine's, all again by «Show all».
  out.grid.fit = [cg.onClick({ target: inGrid("[data-fit-filter]", { fitFilter: "fit" }) }, G.doc), shown(), pills(GC.layer("engine-id")._outer)];
  out.grid.host = [cg.onClick({ target: inGrid("[data-fit-filter]", { fitFilter: "host" }) }, G.doc), shown()];
  out.grid.reset = [cg.onClick({ target: inGrid("[data-fit-reset]", {}) }, G.doc), cg.grid.filter, shown()];
  // A word typed into the search: kept, and the cards it does not find hidden in place — and at the next drawing alike; another grid's search
  // (the build window's) is not this tab's.
  const typed = inGrid("[data-fit-grid-search]", {}, { value: "basalt", matches: (sel) => sel === "[data-fit-grid-search]" });
  const elsewhere = { value: "vllm", matches: (sel) => sel === "[data-fit-grid-search]", dataset: {},
                      closest: (sel) => (sel === "[data-fit-grid]" ? { dataset: { fitGrid: "build" } } : sel === "[data-cell-settings-view]" ? view : null) };
  out.grid.search = [cg.onInput({ target: typed }, G.doc), cg.onInput({ target: elsewhere }, G.doc), cg.grid.query];
  cg.paint(G.doc);
  out.grid.found = unfound(GC.layer("engine-id")._outer);
  cg.onClick({ target: inGrid("[data-fit-reset]", {}) }, G.doc);
  // A star: the mark set at the controller for the build's model, the button held meanwhile; nothing picked or tried; the grid drawn again
  // in the order the marks put it now. Taken off, the ID goes back among the rest.
  const on = inGrid("[data-fit-set]", { fitSet: "E1", fitFor: "m", fitTo: "on" }, { disabled: false });
  const picks = () => fg.calls.filter((call) => call[0] === "pick").length;
  out.grid.star = { pressed: cg.onClick({ target: on }, G.doc), held: on.disabled, trial: cg.trial, picks: picks() };
  await tick();
  out.grid.star.order = shown();
  const off = inGrid("[data-fit-set]", { fitSet: "E2", fitFor: "m", fitTo: "off" }, { disabled: false });
  out.grid.star.off = cg.onClick({ target: off }, G.doc);
  await tick();
  out.grid.star.after = shown();
  out.grid.star.posts = posts;
  out.grid.star.picksAfter = picks();
  // A viewer sees the lit stars of the marks and nothing to press; a press of hers says nothing to the controller.
  admin = false;
  cg.paint(G.doc);
  const viewer = GC.layer("engine-id")._outer;
  const sent = posts.length;
  out.grid.viewer = { buttons: fitStars(viewer).length, lit: (viewer.match(/<span class="fit-card-star is-on" aria-hidden="true">⟦favorite⟧<\/span>/g) || []).length,
                      press: cg.onClick({ target: inGrid("[data-fit-set]", { fitSet: "E5", fitFor: "m", fitTo: "on" }, { disabled: false }) }, G.doc),
                      posts: posts.length - sent };
  admin = true;
  // No ID is refused for the model's file: basalt, which the form's rule refuses for this file, is tried as any other; the engine the
  // registry lacks is refused, in words.
  out.grid.tried = [cg.pickId("E3", G.doc), cg.trial, /data-t="cell-settings-trial"/.test(GC.layer("engine-id")._outer), cg.pickId("E10", G.doc)];
  cg.cancelTrial(G.doc);
  // A build of no model file (15 builds of 91 on the live caravan, 2026-12-19): no marks, no star, no words of a fault — the IDs on the
  // machine first, in the table's order.
  fg.fields.MODEL_FILE = "";
  cg.paint(G.doc);
  const bare = GC.layer("engine-id")._outer;
  out.grid.noModel = { order: idCards(bare).map(([id]) => id), stars: fitStars(bare).length, lit: (bare.match(/fit-card-star/g) || []).length,
                       pills: pills(bare), marked: (bare.match(/class="engine-(tile|version) is-fit/g) || []).length,
                       said: idCards(bare).filter((card) => card[4].includes(en.fitNone)).length };
  fg.fields.MODEL_FILE = SAVED.c1.MODEL_FILE;
  cg.togglePicker(G.doc);
  out.grid.closed = [cg.picking, /data-fit-grid=/.test(GC.layer("engine-id")._outer)];
  // An engine that takes no file of the library (its own weights: no tab in the editor, or a picker it ignores) is offered, its card saying
  // so in the reason's place — the words the build window's card says (machine-build.js `engines`): ghost, given a registry row of its own.
  const registry = globalThis.__stubReturns["llama-edit.runnerRegistry"];
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "ghost", editorTab: false }];
  cg.togglePicker(G.doc);
  await tick();
  const ownCard = idCards(GC.layer("engine-id")._outer).find(([id]) => id === "E10"), ownTile = idTiles(GC.layer("engine-id")._outer).find(([engine]) => engine === "ghost");
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "ghost", sharedPicker: "ignored" }];
  out.grid.own = { card: ownCard, tile: ownTile, ignored: SettingsIdGrid.offer({ engine: "ghost" }), plain: SettingsIdGrid.offer({ engine: "vllm" }) };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = registry;
  cg.togglePicker(G.doc);
}

// ── the line again: one asking per burst of edits, the older answer dropped, the words kept while asking, a refusal said ──
{
  await tick();
  cs.setValue("parallel", "3", P.doc);
  await tick();
  const first = lineAsks.at(-1);
  cs.setValue("parallel", "4", P.doc);
  await tick();
  const second = lineAsks.at(-1);
  second.resolve({ ok: true, tokens: ["llama-server", "--parallel", "4"], sources: ["service", "alias", "alias"] });
  await tick();
  first.resolve({ ok: true, tokens: ["llama-server", "--parallel", "3"], sources: ["service", "alias", "alias"] });
  await tick();
  out.lineSeq = { asked: [first.values?.parallel, second.values?.parallel], words: lineWords(A.layer("line")._outer) };
  const n = lineAsks.length;
  cs.setValue("parallel", "5", P.doc);
  cs.setValue("parallel", "2", P.doc);
  out.lineKept = { state: state(A.layer("line")._outer), words: lineWords(A.layer("line")._outer) };
  await tick();
  out.lineBurst = [lineAsks.length - n, lineAsks.at(-1).values?.parallel];
  const refusal = "engine id E1 has no engine: reassign it on /engines";
  lineAsks.at(-1).resolve({ ok: false, error: refusal });
  await tick();
  const said = (words) => ({ state: state(A.layer("line")._outer), words: lineWords(A.layer("line")._outer), text: A.layer("line")._outer.includes(esc(words)) });
  out.lineRefused = { ...said(refusal), none: A.layer("line")._outer.includes(esc(en.bvLineNone)) };
  cs.setValue("parallel", "3", P.doc);
  await tick();
  lineAsks.at(-1).resolve({ ok: true, tokens: [], command: "" });
  await tick();
  out.lineNone = said(en.bvLineNone);
  cs.setValue("parallel", "2", P.doc);
  await tick();
  lineAsks.at(-1).resolve(null);
  await tick();
  out.lineUnavailable = said(en.commandPreviewUnavailable);
  // The review's finding on !1149: a refusal the controller names by a key is said by the page's words for it, in the reader's language, and
  // again in the new one once the line is drawn after a change of language.
  cs.setValue("parallel", "4", P.doc);
  await tick();
  lineAsks.at(-1).resolve({ ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder", params: { role: "context" } });
  await tick();
  out.lineKeyed = { ...said(en.aliasRoleNoHolder.replace("{role}", en["aliasRoles.context.name"])),
    english: A.layer("line")._outer.includes("no alias holds the role context") };
  const ru = (await import(pathToFileURL(root + "/i18n/ru.js").href)).default;
  const { setLang } = await import(pathToFileURL(root + "/i18n.js").href);
  await setLang("ru");
  cs.drawLine(P.doc, cs.key);
  out.lineKeyedRu = A.layer("line")._outer.includes(esc(ru.aliasRoleNoHolder.replace("{role}", ru["aliasRoles.context.name"])));
  await setLang("en");
  cs.drawLine(P.doc, cs.key);
}

// ── the fields button: the one editor comes to the tab, and goes back; the host it left stands empty ──
out.fields = await cs.fields("c1", P.doc);
out.fieldsOpen = { host: form.hostId(), open: cs.fieldsOpen("c1"), node: form.hosts[CellSettings.ENGINE + "c1"].children.map((n) => n.id),
                   moved: A.layer("engine").dataset.tState, btn: (A.layer("actions")._outer.match(/data-cell-settings-fields="c1"[^>]*>([^<]*)</) || [])[1],
                   half: A.view.dataset.cwsHalf, now: A.layer("actions")._outer.includes(`<span class="cw-btn is-pressed" aria-current="true">${esc(en.bvFieldsNow).replace("[[down|]]", "⟦down⟧")}</span>`),
                   add: /data-t="cell-settings-add"/.test(A.layer("actions")._outer), saveSet: /data-cell-settings-save-set=/.test(A.layer("actions")._outer),
                   drawn: cs.html("c1", board("c1")).includes('data-cws-half="fields"') };
const againFields = await cs.fields("c1", P.doc);
out.fieldsHome = { again: againFields, host: form.hostId(), left: form.hosts[CellSettings.ENGINE + "c1"].children.map((n) => n.id),
                   open: cs.fieldsOpen("c1"), half: A.view.dataset.cwsHalf };
// A second build open while the editor stands in the first tab: the editor goes home, the first tab is drawn idle.
out.fields2 = await cs.fields("c1", P.doc);
form.calls.length = 0;
const B = P.cell("c2");
out.other = [await cs.open("c2", P.doc), form.hostId(), form.hosts[CellSettings.ENGINE + "c1"].children.map((n) => n.id), state(A.view.outerHTML), state(B.view.outerHTML)];

// ── the board drew again: the tab gives the node its place; the hand its caret the drawing does (launch-path.js LaunchKeys) ──
{
  const C = fresh();
  const Q = page();
  Q.cell("c1");
  const cq = new CellSettings({ catalog: cat, aliases: ALIASES, admin: () => false });
  cq.bind(Q.doc, { form: C, confirm });
  await cq.open("c1", Q.doc);
  await cq.fields("c1", Q.doc);
  // The operator typed in a field of the editor and left it: a part of the page written later takes them nowhere (#750).
  Q.doc.ids.set("tr-CTX_SIZE", { focus() { this.focused = (this.focused || 0) + 1; } });
  for (const fn of Q.doc.byKind.focusin || []) fn({ target: { id: "tr-CTX_SIZE", selectionStart: 2, selectionEnd: 4, closest: (s) => (s === "#cellEditor" ? {} : null) } });
  out.mountedBefore = cq.mounted();
  C.node.parentElement = null;
  C.hosts["cws-engine-c1"] = { id: "cws-engine-c1", children: [] };
  out.mounted = [cq.mounted(), C.hostId(), C.node.parentElement?.id, Q.doc.ids.get("tr-CTX_SIZE").focused ?? 0];
  cq.key = "c5";
  out.mountedIdle = cq.mounted();
}

// ── a build on its fields (c4, on E1, whose engine starts from values): held, what its fields say as values is asked of the controller,
// shown read-only with why it stays, and put in the form's hands only at the operator's word; Apply puts the build onto them; Discard
// leaves it on its fields, and the draft is asked again; a failed asking says so and is asked again at the operator's word; an answer for
// a draft let go is let go ──
{
  const F4 = fresh();
  const Q = page();
  const V = Q.cell("c4");
  const asks = [];
  const lines = [];
  const cd = new CellSettings({ catalog: cat, aliases: ALIASES, admin: () => false,
    draft: (cellId) => new Promise((resolve, reject) => asks.push({ cellId, resolve, reject })),
    line: (config, hostId, engineId, values) => new Promise((resolve) => lines.push({ values, resolve })) });
  cd.bind(Q.doc, { form: F4, confirm });
  const body = () => V.layer("values")._inner;
  const states = () => Object.fromEntries(rows(body()).filter(([id]) => ["threads", "context", "top-p", "parallel"].includes(id)));
  const view = { dataset: { cellSettingsView: "c4" } };
  const inView = (match) => { const e = { dataset: {} }; e.closest = (s) => (s === match ? e : s === "[data-cell-settings-view]" ? view : null); return e; };
  await cd.open("c4", Q.doc);
  await tick();
  out.draftAsking = { asks: asks.map((one) => one.cellId), note: noteOf(body()), states: [...new Set(rows(body()).map(([, st]) => st))],
                      line: lines.map((one) => one.values), pending: cd.pending() };
  // «Сохранить как набор…» of a build on its fields (#651 R3): no values while the controller's draft is not read — the page makes up
  // none out of the fields —, each setting the build keeps named; the draft's values once it is ready.
  out.draftSetAsking = cd.setValues("c4");
  asks[0].resolve({ values: { threads: "8", context: "8192" }, reasons: ['TOP_P = "1.5": the template does not take it'], error: "" });
  await tick();
  out.draftReady = { note: noteOf(body()), states: states(), words: [value(body(), "threads"), value(body(), "context"), value(body(), "parallel")],
                     controls: (body().match(/data-cell-settings-value=/g) || []).length, take: /data-cell-settings-advice=/.test(body()),
                     pending: cd.pending(), foot: V.foot.innerHTML, set: cd.setValue("threads", "4", Q.doc), values: F4.valuesNow() };
  out.draftSetReady = cd.setValues("c4");
  const took = cd.onClick({ target: inView("[data-cell-settings-draft-take]") }, Q.doc);
  out.draftTaken = { took, values: F4.valuesNow(), note: noteOf(body()), states: states(), input: input(body(), "context"), pending: cd.pending(),
                     foot: V.foot.innerHTML, again: cd.takeDraft(Q.doc) };
  cd.setValue("context", "16384", Q.doc);
  out.draftEdited = { values: F4.valuesNow(), foot: V.foot.innerHTML };
  const applied = await cd.apply(Q.doc);
  out.draftApplied = { applied, saved: F4.savedValues.c4, fields: F4.saved.c4, note: noteOf(body()), states: states(), pending: cd.pending(),
                       foot: V.foot.innerHTML, asks: asks.length };
  // The build is on its fields again (another hand saved it so): Discard fills the form from its fields, and the draft is asked again.
  F4.savedValues.c4 = null;
  cd.discard();
  await tick();
  out.draftAgain = { asks: asks.map((one) => one.cellId), note: noteOf(body())?.state ?? null, values: F4.valuesNow() };
  asks[1].resolve({ values: { threads: "8" }, reasons: [], error: "" });
  await tick();
  out.draftSame = noteOf(body());
  cd.takeDraft(Q.doc);
  out.draftDiscard = [cd.pending(), cd.discard(), F4.valuesNow(), cd.pending()];
  await tick();
  // A filling lets the draft asked for the one before go: its answer draws nothing.
  cd.discard();
  await tick();
  asks[2].resolve({ values: { threads: "1" }, reasons: [], error: "" });
  await tick();
  out.draftLate = { asks: asks.length, note: noteOf(body())?.state ?? null };
  asks[3].reject(new Error("the controller did not answer"));
  await tick();
  out.draftFailed = noteOf(body());
  const retried = cd.onClick({ target: inView("[data-cell-settings-draft-retry]") }, Q.doc);
  await tick();
  out.draftRetried = { retried, asks: asks.length, note: noteOf(body())?.state ?? null };
  asks[4].resolve({ values: null, reasons: [], error: "no model to build the line of" });
  await tick();
  out.draftError = noteOf(body());
}

// ── the line of a build on its fields (#651 step 5.4c, R0: the role is the one link between a field and an alias): a word of a field of
// a role an alias holds on the ID is the alias's, a word of any other field the build's, though the controller names an alias for it ──
{
  const F5 = fresh();
  const Q = page();
  const V = Q.cell("c4");
  const lines = [];
  const registry = globalThis.__stubReturns["llama-edit.runnerRegistry"];
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => REGISTRY.map((row) => (row.id === "llama-server" ? { ...row, roleFields: LLAMA_ROLES } : row));
  const roles = TABLE.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id }));
  const cd = new CellSettings({ catalog: cat, aliases: new Aliases({ ...ANSWER, roles }), admin: () => false, draft: () => new Promise(() => {}),
    line: (config, hostId, engineId, values) => new Promise((resolve) => lines.push({ values, resolve })) });
  cd.bind(Q.doc, { form: F5, confirm });
  await cd.open("c4", Q.doc);
  await tick();
  lines.at(-1)?.resolve({ ok: true, tokens: ["llama-server", "--ctx-size", "8192", "--temp", "0.7", "--threads", "8", "--foo", "1"],
    owners: [null, "CTX_SIZE", "CTX_SIZE", "TEMPERATURE", "TEMPERATURE", "THREADS", "THREADS", "EXTRA_ARGS", "EXTRA_ARGS"] });
  await tick();
  out.fieldsLine = { asked: lines.length, words: lineWords(V.layer("line")._outer) };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = registry;
}

// ── «+ Add alias» and «Save as a set…»: the admin's hand ──
{
  const opened = [];
  cs.editor = { open: (o) => { opened.push(o); return true; } };
  // «Сохранить как набор…» of a build on values keeps its values by alias ID, as its engine ID takes them now (#651 step 5.4c): a field its
  // move left (PARALLEL) says nothing of it, and its own words, which no set keeps, are named.
  form.fields.PARALLEL = "7";
  form.fields.EXTRA_ARGS = "--foo 1";
  out.saveSetViewer = { no: cs.saveAsSet("c2"), reads: opened.length, add: /data-t="cell-settings-add"/.test(cs.actionsHtml("c2")) };
  adminYes = true;
  const actions = cs.actionsHtml("c2");
  const taken = cs.reading("c2").read.values;
  out.saveSet = { yes: cs.saveAsSet("c2"), opened: opened.length, values: opened[0]?.values ?? null, taken, omitted: opened[0]?.omitted,
                  runner: opened[0]?.runner, add: (actions.match(/<a class="cw-btn" href="\/params"[^>]*data-t="cell-settings-add"[^>]*>.*?<span>([^<]*)<\/span><\/a>/) || [])[1] ?? null,
                  addOther: /data-t="cell-settings-add"/.test(cs.actionsHtml("c1")) };
  adminYes = false;
}

// ── the form changed by another hand: a field (the editor standing in the tab, the map), then a value ──
cs.discard();
form.fields.CACHE_TYPE_K = "q8_0";
{
  const kv = () => [rows(B.layer("values")._inner).find(([id]) => id === "kv-cache")?.[1], said(B.layer("values")._inner, "kv-cache")];
  const field = [cs.sync(P.doc), cs.dirty(), cs.valuesDirty(), ...kv()];
  form.values = { ...form.values, "kv-cache": "q8_0" };
  out.sync = [...field, cs.sync(P.doc), cs.valuesDirty(), ...kv(), cs.sync(P.doc)];
}
cs.discard();

// ── Apply: the one way to save, the form's own ──
cs.setValue("context", "65536", P.doc);
let busyFoot = null;
form.duringSave = async () => { busyFoot = B.foot.innerHTML; form.values = { ...form.values, parallel: "8" }; };
const twice = [cs.apply(P.doc), cs.apply(P.doc)];
out.apply = { results: await Promise.all(twice), saves: form.calls.filter((c) => c[0] === "save").length, busyState: state(busyFoot),
              values: cs.valuesDirty(), saved: form.savedValues["c2"].context, base: cs.edit.base.values.context, fields: form.saved["c2"] };
form.duringSave = null;
form.saveAnswer = false;
cs.setValue("threads", "12", P.doc);
out.applyRefused = [await cs.apply(P.doc), cs.valuesDirty().sort(), state(B.foot.innerHTML)];
form.saveAnswer = true;
// A value its template refuses: Apply names it before anything is asked, and saves nothing — the controller would refuse the save.
{
  const saves = form.calls.filter((c) => c[0] === "save").length;
  TOAST.textContent = "";
  cs.setValue("top-p", "1.5", P.doc);
  out.applyValueRefused = [await cs.apply(P.doc), form.calls.filter((c) => c[0] === "save").length - saves, TOAST.textContent];
  cs.setValue("top-p", "", P.doc);
}

// ── Discard ──
const keptConfig = form.saved["c2"];
delete form.saved["c2"];
out.discardGone = [cs.discard(), cs.valuesDirty()];
form.saved["c2"] = keptConfig;
form.calls.length = 0;
out.discard = [cs.discard(), form.calls.filter((c) => c[0] === "fill"), cs.valuesDirty(), B.foot.innerHTML];

// ── the question about edits let go ──
cs.setValue("threads", "4", P.doc);
answer = false;
out.leaveNo = await cs.leave("c1", P.doc);
answer = true;
out.leaveAsk = [];
{
  const before = asked.length;
  await cs.leave("c1", P.doc);
  out.leaveAsk.push(asked[before] ? [asked[before][0], asked[before][1]] : null);
  P.doc.els.set('[data-t="machine-build"][data-t-state="cell"][data-t-id="c2"] .cell-details-name', { textContent: " Hermes-4-70B " });
  await cs.leave("c1", P.doc);
  out.leaveAsk.push(asked[before + 1] ? [asked[before + 1][0], asked[before + 1][1]] : null);
  P.doc.els.delete('[data-t="machine-build"][data-t-state="cell"][data-t-id="c2"] .cell-details-name');
}
answer = false;
form.calls.length = 0;
{
  const before = asked.length;
  out.openOtherNo = [await cs.open("c1", P.doc), cs.key, form.calls.filter((c) => c[0] === "fill").length, asked.length - before];
}
answer = true;
out.openOtherYes = [await cs.open("c1", P.doc), cs.key, form.calls.filter((c) => c[0] === "fill").map((c) => [c[1]])];
out.reopen = [await cs.open("c1", P.doc), cs.key];
out.openGone = [await cs.open("c0ffee", P.doc), cs.key, cs.holds("c1")];

// ── the stars use the same alias IDs and write protocol as /params; a starred row stands first in its group ──
{
  const { AliasFavorites } = await import(pathToFileURL(root + "/alias-favorites.js").href);
  const toggled = [];
  const favorites = new AliasFavorites(async (path, body) => { toggled.push([path, body]); return { paramFavorites: ["response-length", body.id] }; });
  favorites.read({ paramFavorites: ["response-length"] });
  const fs = fresh();
  const SP = page();
  const SC = SP.cell("c1");
  const catalog = new Catalog({ meanings: DICT });
  catalog.favorites = favorites;
  const answered = { ...ANSWER, aliases: ANSWER.aliases.map((alias) => (alias.id === "context" ? { ...alias, comment: "<operator>\nsecond line" } : alias)) };
  const sc = new CellSettings({ catalog, aliases: new Aliases(answered), admin: () => true });
  sc.bind(SP.doc, { form: fs, confirm });
  await sc.open("c1", SP.doc);
  const held = SC.view._outer;
  const viewer = new CellSettings({ catalog, aliases: new Aliases(answered), admin: () => false }).html("c1", board("c1"));
  out.stars = { held: [(held.match(/class="cws-star on"[^>]*aria-pressed="true"/g) || []).length, (held.match(/class="cws-star"/g) || []).length],
                order: rows(held).map(([id]) => id).filter((id) => ["context", "response-length"].includes(id)),
                comment: [rowOf(held, "context").includes('<span class="bv-comment">&lt;operator&gt;</span>'), rowOf(held, "context").includes("<operator>")],
                viewer: [/data-cell-settings-star/.test(viewer), (viewer.match(/class="cws-star on"/g) || []).length],
                hook: /data-t="cell-settings-star" data-t-id="c1:response-length"/.test(held) };
  const starEl = (key, id) => ({ dataset: { cellSettingsStar: id },
    closest: (sel) => (sel === "[data-cell-settings-star]" ? starEl(key, id) : sel === "[data-cell-settings-view]" ? { dataset: { cellSettingsView: key } } : null) });
  const now = await sc.onClick({ target: starEl("c1", "parallel") }, SP.doc);
  const foreign = sc.onClick({ target: starEl("c9", "threads") }, SP.doc);
  out.starClick = { now, toggled, favs: favorites.ids, foreign };
}

// ── the notes beside the values (#692): a list and the hints are a combo with a note under the value; a switch has its note under it ──
{
  const noted = { ...ANSWER, aliases: ANSWER.aliases.map((alias) => ({ ...alias,
    ...(alias.id === "kv-cache" ? { valueNotes: [{ value: "f16", note: "full precision" }, { value: "q8_0", note: "half the memory" }] } : {}),
    ...(alias.id === "context" ? { valueNotes: [{ value: "8192", note: "enough for chat" }, { value: "32768", note: "a long document" }] } : {}),
    ...(alias.id === "flash-attention" ? { valueNotes: [{ value: "on", note: "needs a quantised V cache" }] } : {}) })) };
  const fs = fresh();
  const SP = page();
  const SC = SP.cell("c1");
  const sc = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(noted), admin: () => true });
  sc.bind(SP.doc, { form: fs, confirm });
  await sc.open("c1", SP.doc);
  const held = SC.view._outer;
  const kv = rowOf(held, "kv-cache"), ctx = rowOf(held, "context"), fa = rowOf(held, "flash-attention");
  out.notes = {
    kvCombo: [/role="combobox"/.test(kv), /readonly/.test(kv), /role="listbox"/.test(kv), (kv.match(/role="option"/g) || []).length,
              (kv.match(/<div class="vc-note" data-t="value-note"><b>f16<\/b> — full precision<\/div>/g) || []).length, /q8_0<\/span><span class="vc-hint">half the memory/.test(kv)],
    ctxCombo: [/role="combobox"/.test(ctx), !/readonly/.test(ctx), (ctx.match(/role="option"/g) || []).length, /data-t="value-combo-own"/.test(ctx), /<b>32768<\/b> — a long document/.test(ctx), /id="bv-context"/.test(ctx)],
    switchNote: [/data-cell-settings-word="1"/.test(fa), /<b>on<\/b> — needs a quantised V cache/.test(fa)],
    plain: [!/role="combobox"/.test(rowOf(held, "response-length")), /id="bv-response-length"/.test(rowOf(held, "response-length"))],
  };
}

// ── adopt and release: a form filled by another hand (the launch builder), edited here as it stands ──
{
  const fs = fresh();
  const SP = page();
  SP.cell("c2");
  const adoptAsks = [];
  const sc = new CellSettings({ catalog: cat, aliases: ALIASES, admin: () => false,
    draft: (cellId) => { adoptAsks.push(cellId); return new Promise(() => {}); } });
  sc.bind(SP.doc, { form: fs, confirm });
  await sc.fields("c1", SP.doc);
  fs.fill("c2");
  fs.fields.CTX_SIZE = "65536";
  fs.values = { ...fs.values, context: "65536" };
  const adopted = sc.adopt("c2", { onlySet: false }, SP.doc);
  out.adopt = { adopted, key: sc.key, holds: sc.holds("c2"), base: [sc.edit.base.values?.context, sc.edit.base.config.CTX_SIZE], onlySet: sc.onlySet,
                dirty: [...sc.dirty(), ...sc.valuesDirty()], pending: sc.pending(),
                editorHome: fs.hostId(), oldHostEmpty: fs.hosts[CellSettings.ENGINE + "c1"]?.children.length,
                notHeld: sc.adopt("c5", {}, SP.doc), noKey: sc.adopt("", {}, SP.doc), keyAfter: sc.key };
  sc.setValue("parallel", "4", SP.doc);
  out.adoptDirty = sc.valuesDirty();
  await sc.fields("c2", SP.doc);
  out.release = { other: sc.release("c1"), mine: sc.release("c2"), key: sc.key, holds: sc.holds("c2"), editorHome: fs.hostId(),
                  again: sc.release("c2"), leave: await sc.leave("c2") };
  // A build on its fields adopted: what its fields say as values is asked, as at a filling here.
  fs.fill("c4");
  out.adoptDraft = [sc.adopt("c4", {}, SP.doc), adoptAsks];
}

// ── the handlers: the page's own clicks route by what they are and whose build they belong to ──
{
  const fs = fresh();
  const SP = page();
  const SC = SP.cell("c1");
  const sc = new CellSettings({ catalog: cat, aliases: ALIASES, admin: () => false });
  sc.bind(SP.doc, { form: fs, confirm });
  await sc.open("c1", SP.doc);
  const view = { dataset: { cellSettingsView: "c1" } };
  const inView = (extra) => { const e = { ...extra }; e.closest = (s) => (extra.match === s ? e : s === "[data-cell-settings-view]" ? view : null); return e; };
  fs.calls.length = 0;
  const puts = () => fs.calls.filter((c) => c[0] === "values").map((c) => c[1]);
  sc.onInput({ target: inView({ match: "[data-cell-settings-value]", tagName: "INPUT", value: "8192", dataset: { cellSettingsValue: "context" } }) }, SP.doc);
  // A list is a readonly field of the combo (#692): the choice reaches the tab as an input, the way a typed value does.
  const sel = inView({ match: "[data-cell-settings-value]", tagName: "INPUT", value: "q8_0", dataset: { cellSettingsValue: "kv-cache" } });
  sc.onInput({ target: sel }, SP.doc);
  sc.onChange({ target: sel }, SP.doc);
  out.onSelectInput = puts().length;
  out.onSelect = puts().map((one) => [one.context, one["kv-cache"]]);
  sc.onClick({ target: inView({ match: "[data-cell-settings-word]", dataset: { cellSettingsValue: "flash-attention", cellSettingsWord: "0" } }) }, SP.doc);
  out.onWord = puts().at(-1)?.["flash-attention"] ?? null;
  sc.onClick({ target: inView({ match: "[data-cell-settings-advice]", dataset: { cellSettingsAdvice: "temperature" } }) }, SP.doc);
  out.onAdvice = puts().at(-1)?.temperature ?? null;
  out.onPicker = [sc.onClick({ target: inView({ match: "[data-cell-settings-picker]", dataset: { cellSettingsPicker: "c1" } }) }, SP.doc), sc.picking];
  const pick = inView({ match: "[data-cell-settings-pick]", dataset: { cellSettingsPick: "E2" } });
  out.onPick = [sc.onClick({ target: pick }, SP.doc), sc.trial];
  out.onCancel = [sc.onClick({ target: inView({ match: "[data-cell-settings-trial-cancel]", dataset: { cellSettingsTrialCancel: "c1" } }) }, SP.doc), sc.trial];
  sc.onClick({ target: pick }, SP.doc);
  out.onTake = [sc.onClick({ target: inView({ match: "[data-cell-settings-take]", dataset: { cellSettingsTake: "E2" } }) }, SP.doc), fs.calls.filter((c) => c[0] === "pick")];
  sc.discard();
  fs.calls.length = 0;
  const elsewhere = { dataset: { cellSettingsView: "c9" } };
  const foreign = (match, dataset, extra = {}) => { const el = { dataset, ...extra, closest: (s) => (s === "[data-cell-settings-view]" ? elsewhere : null) };
    return { closest: (s) => (s === match ? el : null) }; };
  sc.onInput({ target: foreign("[data-cell-settings-value]", { cellSettingsValue: "context" }, { tagName: "INPUT", value: "1" }) }, SP.doc);
  out.foreign = [fs.calls.length, sc.onClick({ target: foreign("[data-cell-settings-pick]", { cellSettingsPick: "E5" }) }, SP.doc),
                 sc.onClick({ target: foreign("[data-cell-settings-advice]", { cellSettingsAdvice: "temperature" }) }, SP.doc), fs.calls.length];
  out.onOnly = [sc.onChange({ target: inView({ match: "[data-cell-settings-only]", checked: false }) }, SP.doc), sc.onlySet];
  sc.onlySet = true;
  out.onAll = [sc.onClick({ target: inView({ match: "[data-cell-settings-all]" }) }, SP.doc), sc.onlySet];
  sc.onlySet = true;
  const win = (key, edits = true) => ({ dataset: { cellId: key }, hasAttribute: (a) => a === "data-cell-edits" && edits });
  const tab = (key, edits = true) => ({ closest: (s) => (s === '[data-build-step="params"]' ? { closest: (x) => (x === "[data-cell-details-live]" ? win(key, edits) : null) } : null) });
  sc.setValue("parallel", "9", SP.doc);
  fs.calls.length = 0;
  out.tabOther = [sc.onClick({ target: tab("c2") }, SP.doc), fs.calls.filter((c) => c[0] === "fill").length];
  sc.discard();
  // An engine ID of the same engine is tried first (#650): taken, it is a change not applied.
  sc.pickId("E5", SP.doc);
  sc.takeId("E5", SP.doc);
  fs.calls.length = 0;
  out.tabOtherId = [sc.onClick({ target: tab("c2") }, SP.doc), fs.calls.filter((c) => c[0] === "fill").length];
  sc.discard();
  fs.calls.length = 0;
  out.tabFree = [await sc.onClick({ target: tab("c2") }, SP.doc), fs.calls.filter((c) => c[0] === "fill").map((c) => [c[1]]), sc.key];
  out.tabNoEditor = [sc.onClick({ target: tab("c1", false) }, SP.doc),
    sc.onClick({ target: { closest: (s) => (s === '[data-build-step="params"]' ? { closest: () => null } : null) } }, SP.doc)];
  out.clickElse = sc.onClick({ target: { closest: () => null } }, SP.doc);
  sc.setValue("parallel", "9", SP.doc);
  fs.fill("c3");
  out.dialogOther = [sc.key, sc.holds("c2"), sc.dirty(), sc.pending(), /data-cell-settings-only/.test(SC.view._outer)];
  out.noEditors = ["groups", "fieldHtml", "bodyHtml", "firstGroup", "note", "onLeave", "addParameter", "setMeaning", "removeMeaning", "meaningsHtml", "layers"]
    .map((name) => typeof sc[name]);
}

// ── the engine ID read from the board: the build's own while its engine is the ID's, else the first of the build's engine ──
{
  const sn = new CellSettings({ catalog: cat, aliases: new Aliases(ANSWER), admin: () => false });
  const number = (engine, engineId) => { sn.html("n1", { editable: true, engine, engineId, config: { RUNNER: engine } }); return sn.numberOf("n1"); };
  out.numberOf = [number("llama-server", "E5"), number("llama-server", "E2"), number("llama-server", null), number("vllm", null), number("custom", null),
                  number("llama-server", "E9")];
}

// ── #557: a Qwen4 build's stored config is read without what the build neither reads nor refuses ──
{
  const { readFileSync } = await import("node:fs");
  const read = (path) => JSON.parse(readFileSync(root + "/../../" + path, "utf8"));
  const registry = read("contract/controller.json").runners;
  const BUILD = read("scripts/fixtures/strata-qwen4-places.json").sets.compact.find((path) => path.endsWith(".strata"));
  const PACK = read("contract/runner_lines.json").lines.find((line) => line.runner === "strata").config.MODEL_FILE;
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => registry;
  // The config the tab keeps of what the board drew: the second half and the readers of the model and the place read it.
  const listed = (model, reserve) => {
    const cell = new CellSettings({ catalog: cat, aliases: new Aliases(ANSWER), admin: () => true });
    cell.html("c8", { editable: true, engine: "strata", engineId: "E4", config: { RUNNER: "strata", MODEL_FILE: model, STRATA_KV: "int8",
      STRATA_DRAFT_VOCAB: "cyrillic", STRATA_VRAM_RESERVE_MIB: reserve } });
    return Object.keys(cell.configOf("c8")).filter((field) => field.startsWith("STRATA_")).sort();
  };
  out.buildList = { build: listed(BUILD, "0"), refused: listed(BUILD, "2048"), pack: listed(PACK, "0") };
  globalThis.__stubReturns["llama-edit.runnerRegistry"] = () => REGISTRY;
}
// The form supplies a wait only at filling. A later board refresh cannot grant this edit the new version.
{
  const F = new Form({ c00000012: {}, c1: SAVED.c1 }, { c00000012: null, c1: { context: "4096" } });
  const Q = page();
  Q.cell("c00000012");
  Q.cell("c1");
  const sent = [], drafts = [];
  const submit = async (condition) => {
    sent.push([F.cellId(), F.engineId(), F.read().MODEL_FILE, F.valuesNow(), condition]);
    return false;
  };
  F.saveRecovery = submit;
  const tab = new CellSettings({ catalog: cat, aliases: ALIASES, draft: (id) => { drafts.push(id); return Promise.resolve({ reasons: [], error: "no build" }); },
    basis: () => Promise.resolve("values"), line: () => new Promise(() => {}) });
  tab.bind(Q.doc, { form: F, confirm });
  F.held.startRefusal = { key: "buildAdoptRefused", version: "first", error: "private" };
  await tab.open("c00000012", Q.doc);
  const initial = [tab.numberOf("c00000012"), F.valuesNow(), tab.engineIdHtml("c00000012", tab.reading("c00000012")).includes(" disabled"),
                   await tab.apply(Q.doc)];
  const choose = () => {
    tab.pickId("E1", Q.doc);
    const trial = tab.trial;
    tab.takeId("E1", Q.doc);
    return [trial, F.valuesNow(), tab.valuesHtml("c00000012").includes('data-cell-settings-value="context"')];
  };
  const picked = choose();
  F.fields.MODEL_FILE = "m/model.gguf";
  const empty = await tab.apply(Q.doc);
  tab.setValue("context", "4096", Q.doc);
  const cancel = [tab.discard(), F.valuesNow(), F.engineId(), F.fields.MODEL_FILE ?? null];
  choose();
  tab.setValue("context", "2048", Q.doc);
  const missingModel = await tab.apply(Q.doc);
  F.fields.MODEL_FILE = "m/model.gguf";
  tab.sync(Q.doc);
  delete F.saveRecovery;
  const noSender = await tab.apply(Q.doc);
  F.held.startRefusal.version = "later";
  F.held.hostId = "later-host";
  tab.paint(Q.doc);
  F.saveRecovery = submit;
  const failed = await tab.apply(Q.doc);
  await Promise.resolve();
  out.recovery = { initial, picked, empty, cancel, missingModel, noSender, failed, sent, drafts, retained: F.valuesNow(),
                   ordinary: F.calls.filter(([method]) => method === "save").length };
  F.saveRecovery = async (condition) => {
    out.recovery.confirmed = [F.cellId(), F.engineId(), F.read().MODEL_FILE, F.valuesNow(), condition];
    F.emit("saved", BuildEdit.readBy(F), F.key);
    return true;
  };
  out.recovery.applied = [await tab.apply(Q.doc), tab.pending()];
  F.held.startRefusal = { key: "buildAdoptRefused" };
  tab.discard();
  choose();
  F.fields.MODEL_FILE = "m/model.gguf";
  tab.setValue("context", "8192", Q.doc);
  out.recovery.missingVersion = await tab.apply(Q.doc);
  tab.release("c00000012");
  F.held.startRefusal = null;
  await tab.open("c1", Q.doc);
  out.recovery.next = await tab.apply(Q.doc);
}
// Issue #652: settings saved over a running process say so where «Apply» was pressed, for as long as that process runs. The form is this test's; its
// save tells what the controller took, as the real one does (remote-cells.js submitRemoteLlamaStart). `saw`: what stands in the bar's slot — the
// words, the buttons —, and how many times it was drawn since.
{
  const { SettingsRun } = await import(pathToFileURL(root + "/settings-run.js").href);
  const st = await import(pathToFileURL(root + "/state.js").href);
  const Q = page(), slot = Q.cell("c1").foot, F = new Form(structuredClone(SAVED), { c1: { context: "32768", parallel: "2" }, c2: { threads: "8" } });
  slot.dataset.running = "1";
  const run = { phase: "running", pid: 41, startedAt: 1000 };
  const rowOfBoard = (key) => ({ clientId: "h1", cellId: key, ...(key === "c1" ? run : { phase: "stopped", pid: null }), slotConfig: F.saved[key], slotValues: F.savedValues[key], engineId: KEPT_ON[key] });
  globalThis.__stubReturns["remote-cells.boardCell"] = (key) => (key in SAVED ? rowOfBoard(key) : null);
  F.duringSave = async () => { SettingsRun.saved(F.key, { config: F.read(), values: F.valuesNow(), engineId: F.engineId() }); };
  const tab = new CellSettings({ catalog: new Catalog({ meanings: DICT }), aliases: new Aliases(ANSWER), line: async () => null, draft: async () => null });
  tab.bind(Q.doc, { form: F, confirm: async () => true });
  F.onWrite = () => tab.sync(Q.doc);
  const reads = () => { st.setTopology({ nodes: [{ id: "h1", servers: [rowOfBoard("c1"), rowOfBoard("c2")] }] }); tab.followBoard(Q.doc); };
  const drawn = () => Q.paints['[data-cell-window-foot="c1"] |inner'] || 0;
  let before = 0;
  const saw = () => {
    const html = slot.innerHTML, times = drawn() - before;
    before = drawn();
    return { words: (html.match(/class="cw-dirty-text"[^>]*>([^<]*)</) || [])[1] ?? "", buttons: [...html.matchAll(/<button[^>]*>([^<]*)</g)].map((m) => m[1]),
             hook: (html.match(/data-t="([^"]+)" data-t-id="c1" data-t-state="([^"]+)"/) || []).slice(1), role: (html.match(/role="([^"]+)"/) || [])[1] ?? "", times };
  };
  reads();
  await tab.open("c1", Q.doc);
  reads();
  const seen = out.savedOver = { opened: saw() };
  tab.setValue("context", "8192", Q.doc);
  seen.changed = saw();
  reads();
  seen.changedAndRead = saw();
  await tab.apply(Q.doc);
  seen.applied = saw();
  reads(); reads();
  seen.read = saw();
  tab.setValue("context", "4096", Q.doc);
  seen.changedAgain = saw();
  tab.discard();
  seen.discarded = saw();
  await tab.open("c2", Q.doc);
  reads();
  seen.another = [saw(), tab.footHtml("c1", { running: true }) !== "", tab.footHtml("c2", { running: true })];
  await tab.open("c1", Q.doc);
  seen.cameBack = saw();
  tab.setValue("context", "32768", Q.doc);
  await tab.apply(Q.doc);
  seen.broughtBack = saw();
  tab.setValue("context", "8192", Q.doc);
  await tab.apply(Q.doc);
  reads();
  seen.appliedAgain = saw();
  Object.assign(run, { pid: 42, startedAt: 2000 });
  reads();
  seen.restarted = saw();
  Object.assign(run, { phase: "stopped", pid: null, startedAt: null });
  reads();
  tab.setValue("context", "2048", Q.doc);
  await tab.apply(Q.doc);
  reads();
  seen.stands = saw();
  delete globalThis.__stubReturns["remote-cells.boardCell"];
  st.setTopology(null);
  // A browser hands the slot's HTML back in its own spelling: an apostrophe of a name as itself, not as the entity it was written by.
  const { SettingsBar } = await import(pathToFileURL(root + "/settings-bar.js").href);
  const own = SettingsBar.html("c1", ["Model's window"], { running: true }), asBrowser = own.replaceAll("&#39;", "'");
  const bar = { innerHTML: asBrowser, querySelector: (one) => (bar.innerHTML.includes(one.slice(1, -1)) ? {} : null) };
  SettingsBar.follow(Q.doc, bar, own);
  seen.spelled = [own !== asBrowser, bar.innerHTML === asBrowser];
}
out.arity = ARITY;

""" + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js cell-settings: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_cell_settings.tmp.mjs"
    llama_roles = next(row for row in Contract.table("controller")["runners"] if row["id"] == "llama-server")["roleFields"]
    seamless_roles = next(row for row in Contract.table("controller")["runners"] if row["id"] == "seamless")["roleFields"]
    probe.write_text(PROBE.replace("__TABLE__", json.dumps(TABLE)).replace("__ON_E5__", json.dumps(ON_E5))
                     .replace("__SERVICE__", json.dumps(SERVICE)).replace("__LLAMA_ROLES__", json.dumps(llama_roles))
                     .replace("__SEAMLESS_ROLES__", json.dumps(seamless_roles)), encoding="utf-8")
    try:
        env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin",
               "JS_STUBS": "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js cell-settings: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    en = got["en"]
    check(got["recovery"] == {
        "initial": ["", None, False, False], "picked": ["E1", None, True], "empty": False,
        "cancel": [True, None, "", None], "missingModel": False, "noSender": False, "failed": False,
        "sent": [["c00000012", "E1", "m/model.gguf", {"context": "2048"}, {"id": "c00000012", "hostId": "h1", "version": "first"}]],
        "confirmed": ["c00000012", "E1", "m/model.gguf", {"context": "2048"}, {"id": "c00000012", "hostId": "h1", "version": "first"}],
        "applied": [True, False], "drafts": [], "retained": {"context": "2048"}, "ordinary": 0, "missingVersion": False, "next": True,
    }, f"recovery: {got['recovery']}")

    e1 = on("E1")
    e1_ids = [alias["id"] for alias in e1]
    names = {alias["id"]: alias["name"] for alias in TABLE["aliases"]}
    refused_line = "→ " + esc(en["bvNothing"].replace("{why}", en["bvValueRefused"]))

    def expected_state(alias_id):
        if alias_id in C1_SET:
            return "set"
        return "refused" if alias_id == "top-p" else "empty"

    print("вкладка без формы: значения сборки словами, по алиасам айдишника:")
    ub = got["unbound"]
    check(ub["notEditable"] == "" and ub["foot"] == "" and ub["open"] is False and ub["fields"] is False and ub["saveSet"] is False
          and ub["pick"] is False and ub["take"] is False and ub["value"] is False,
          "negative: настраивать нельзя — ни вкладки, ни подвала; без формы нечем ни открыть, ни позвать поля, ни сохранить набор, "
          "ни выбрать айдишник, ни взять совет, ни записать значение")
    idle = got["idle"]
    check(idle["view"] == "idle" and idle["controls"] == 0,
          "idle: значения словами и ни одного контрола — писать некому (форма держит другую сборку или её нет)")
    check(idle["eid"] == {"state": "closed", "disabled": True, "label": ["E1", "llama.cpp v1.1.0 · " + en["bvIdRulePackage"]],
                          "counts": f"{len(e1)} aliases have commands on E1. Set: {len(C1_SET)}, model advice: 2.", "link": True},
          "строка айдишника: E1, его движок, версия и правило версии (#650: «версия пакета»), сколько алиасов с командой, сколько задано, "
          "сколько советов; ссылка на /engines; "
          f"выбор закрыт, пока форма не держит сборку (получено {idle['eid']})")
    check(idle["lead"] == esc(en["bvLead"].replace("{id}", "E1")), "ведущая строка называет айдишник сборки")
    check([row[0] for row in idle["rows"]] == e1_ids,
          f"строки — все {len(e1)} алиасов с командой на E1, по группам и местам страницы /params (порядок таблицы контроллера)")
    wrong = [(alias_id, st) for alias_id, st in idle["rows"] if st != expected_state(alias_id)]
    check(not wrong,
          "состояние строки — по значениям сборки (#651 шаг 5): шесть заданы — среди них эксперты в ОЗУ, значения размещения; "
          "top-p 1.5 — отказ шаблона; прочие пусты, и LoRA тоже — значение алиаса без поля сборка держит, как любое"
          + (f"; negative: не так — {wrong[:5]}" if wrong else "; negative: одна строка не в своём состоянии — пин краснеет"))
    check(idle["words"] == {"context": "32768", "flash-attention": esc(en["bvOn"]), "kv-cache": "f16", "all-experts-in-ram": esc(en["bvOff"]),
                            "expert-layers-in-ram": "12", "top-p": "1.5", "temperature": esc(en["bvUnset"])},
          "значения словами: число, «вкл»/«выкл» переключателя, слово списка; у отказа — его слово (1.5), а не пусто; нет значения — "
          "«не задано»; negative: окно — 32768 из значений, а не 4096, которое ход оставил в полях сборки "
          f"(получено {idle['words']})")
    check(idle["lines"] == {"context": "→ --ctx-size 32768", "threads": "→ --threads 12 — " + esc(en["bvPlaceThreads"]),
                            "temperature": "→ " + en["bvNothing"].replace("{why}", en["bvNoValue"]),
                            "all-experts-in-ram": "→ " + en["bvNothing"].replace("{why}", en["bvOffEmpty"]),
                            "flash-attention": "→ --flash-attn on", "kv-cache": "→ --cache-type-k f16 --cache-type-v f16",
                            "lora-adapter": "→ " + en["bvNothing"].replace("{why}", en["bvNoValue"]),
                            "top-p": refused_line},
          "что команда пишет в строку: слова по шаблону команды; потоки не заданы — потоки места, так и сказано; "
          "нет значения — «ничего» и почему; «выкл» с пустой командой — «ничего: команда «выкл» пустая»; у отказа (top-p 1.5) — "
          f"«ничего: шаблон не берёт это значение»: такое значение контроллер не сохранит и не запустит (получено {idle['lines']})")
    def command_words(alias_id, eid="E1"):
        cmd = next(a for a in TABLE["aliases"] if a["id"] == alias_id)["commands"][eid]
        if "on" in cmd or "off" in cmd:
            side = lambda words: " ".join(words) if words else en["bvCommandNone"]
            return f'{en["bvOn"]} {side(cmd.get("on") or [])} · {en["bvOff"]} {side(cmd.get("off") or [])}'
        return " ".join(cmd.get("words") or [])
    want_commands = {k: esc(command_words(k)) for k in ("context", "temperature", "all-experts-in-ram", "flash-attention", "kv-cache")}
    check(idle["commands"] == want_commands and "{v}" in idle["commands"]["temperature"] and en["bvCommandNone"] in idle["commands"]["all-experts-in-ram"],
          "#650: рядом с полем — команда алиаса (--ctx-size {v}); у переключателя — обе команды, пустая названа «ничего»; "
          f"у пустого поля — тоже его команда, а под ней почему флага нет (получено {idle['commands']})")
    check(idle["hints"] == {"top-p": [True, esc(en["bvOutOfRange"].replace("{min}", "0").replace("{max}", "1"))],
                            "context": [False, "Whole number · 0–10485760"], "kv-cache": [False, "List · 3 choices on E1"],
                            "flash-attention": [False, en["bvHintSwitch"]]},
          f"под значением — что берёт шаблон; у отказа — почему, с пометкой warn (получено {idle['hints']})")
    check(idle["lora"] == ["empty", esc(en["bvUnset"])],
          "алиас без поля сборки (LoRA) — обычная строка: значения нет, сказано «не задано»; negative: прежняя строка «ни одно поле "
          "не держит» ушла вместе с полями")
    check(idle["note"] is None, "сборка на значениях — без заметки о полях")
    check(idle["advice"] == {"temperature": [False, esc(en["bvAdvice"].replace("{v}", "0.7"))],
                             "topP": [False, esc(en["bvAdvice"].replace("{v}", "0.8"))], "take": False},
          "совет модели лёг в алиасы по флагу: температура и top-p; кнопки «Взять» нет, пока форма не держит сборку")
    check(idle["unplaced"] == [esc(en["bvAdviceUnplaced"] + " " + en["bvAdviceNone"].replace("{words}", "--made-up 1")
                                   .replace("{id}", "E1").replace("{flag}", "--made-up"))],
          f"совет без алиаса назван и ведёт на /params, а не пропал молча (получено {idle['unplaced']})")
    groups = []
    for alias in e1:
        if not groups or groups[-1][0] != alias["group"]:
            groups.append([alias["group"], 0, 0])
        groups[-1][2] += 1
        groups[-1][1] += alias["id"] in C1_SET
    check([[g[0], g[2]] for g in idle["groups"]] == [[g[0], f"{g[1]} of {g[2]}"] for g in groups] and all(g[1] for g in idle["groups"]),
          "группы — в порядке /params, у каждой имя и «задано из»")
    check(idle["top"] is False and idle["open"] is True and idle["add"] is False and idle["saveSet"] is False and idle["line"] is False,
          "idle: без поиска, с «Править здесь», без «+ Добавить алиас», «Сохранить как набор…» и строки запуска")
    check(idle["fieldsBtn"] == {"state": "idle", "pressed": "false", "words": esc(en["bvFieldsOpen"]).replace("[[right|]]", "⟦right⟧")},
          "одна кнопка второй половины: idle, не нажата, «Служебные поля и поля сборки ▸»")
    check(idle["host"] == {"state": "idle", "hook": True}, "хост редактора пуст и помечен (cell-settings-fields-host idle)")
    check(idle["hide"] == [".cell-kind-row"] and idle["shown"] == sorted(SERVICE),
          "#651 шаг 5, P5: сборка на значениях — вторая половина показывает только служебные поля айдишника (serviceFields контроллера): "
          "ни полей алиасов, ни полей, которых старт сборки на значениях не читает; вкладок раннера нет; "
          f"negative: EXTRA_ARGS и MODEL_FILE в них (получено {idle['hide']}, {idle['shown']})")
    check(idle["provenance"], "строка о наборе запуска — на месте")
    check(idle["changed"] == ["B"], "разница двух чтений формы — по полям; пустое и отсутствующее — одно и то же")

    print("сборка на полях и движок на полях (#651 шаг 5):")
    of = got["onFields"]
    check(of["states"] == ["unheld"] and of["words"] == ["—", "—"] and of["controls"] == 0 and of["open"]
          and of["counts"] == f"{len(e1)} aliases have commands on E1. Set: 0, model advice: 0.",
          "сборка движка, что стартует из значений, но ещё на полях: ни одна строка не держит значения — прочерк; "
          "negative: THREADS 8 и TOP_P 1.5 её полей не читаются значениями; «Править здесь» на месте")
    check(of["note"] == {"state": "fields", "words": [esc(en["bvOnFields"])], "buttons": []},
          f"заметка над строками: сборка стартует по полям, «Править здесь» покажет почему (получено {of['note']})")
    check(of["hide"] == [".cell-kind-row"] and of["shown"] == sorted(SERVICE),
          "#651 шаг 5.4c, R3: сборка на полях на айдишнике, что стартует из значений, — вторая половина показывает ей только "
          "служебные поля, как сборке на значениях; её значения — черновик в первой половине, выход — «Перевести сборку на эти "
          f"значения» (получено {of['hide']}, {of['shown']})")
    ef = got["engineFields"]
    check(ef["rows"] == [["target-language", "unheld"]] and ef["word"] == "—"
          and ef["note"] == {"state": "engine", "words": [esc(en["bvEngineFields"].replace("{engine}", "seamless"))], "buttons": []},
          "движок, что стартует по полям (fromCommands false): строки без значений, заметка называет движок; "
          f"negative: не «на полях, переведите» — переводить некуда (получено {ef})")
    check(ef["hide"] == [".cell-kind-row"] and ef["shown"] is None and ef["carried"] == ["SEAMLESS_TGT_LANG"] and ef["hides"] is False,
          "#651 шаг 5.4c, R3, negative: айдишник, что стартует по полям, служебных полей не называет — вторая половина показывает "
          "все поля сборки, и поле роли, которую держит алиас (язык перевода, SEAMLESS_TGT_LANG), тоже — и в правиле слоя, и в "
          "счёте фильтра «только заданные» (CellSettings.hides): другого места для её настроек нет "
          f"(получено {ef['hide']}, {ef['shown']}, {ef['carried']}, {ef['hides']})")
    fl = got["fieldsLine"]
    check(fl["asked"] == 1 and fl["words"] == [["service", "llama-server"], ["alias", "--ctx-size"], ["alias", "8192"], ["build", "--temp"],
                                                ["build", "0.7"], ["alias", "--threads"], ["alias", "8"], ["own", "--foo"], ["own", "1"]],
          "#651 шаг 5.4c, R0: строка сборки на полях красит слово поля роли (окно, потоки) как слово алиаса — по строке реестра движка; "
          "negative: слово поля алиаса без роли (температура) — поле сборки, хотя контроллер называет алиасу поле TEMPERATURE "
          f"(получено {fl})")

    print("сборки других движков и без модели (issue #195: вкладка у всякой настраиваемой сборки):")
    o = got["others"]
    e2 = on("E2")
    check(o["vllm"]["lead"] == esc(en["bvLead"].replace("{id}", "E2")) and [r[0] for r in o["vllm"]["rows"]] == [a["id"] for a in e2]
          and dict(o["vllm"]["rows"]).get("context") == "set" and dict(o["vllm"]["rows"]).get("gpu-memory") == "set" and not o["vllm"]["advice"],
          "vLLM на E2: строки его алиасов, окно и доля памяти — из значений сборки; советов нет — таблицы умолчаний советуют llama.cpp")
    check(o["command"]["rows"] == [] and o["command"]["label"] == "—" and o["command"]["hide"] is None
          and o["command"]["lead"] == esc(en["cwSetLead"]) and o["command"]["empty"] == esc(en["bvNoIds"].replace("{engine}", "custom")),
          "своя команда — без айдишника: строк нет, это сказано словами, вкладки раннера не прячутся — это её путь к движку")
    check(all(o[k]["open"] and o[k]["fields"] and o[k]["host"] for k in ("command", "vllm", "reserved")),
          "у всякой: «Править здесь», кнопка второй половины и хост, куда встаёт один редактор")
    check(o["reserved"]["lead"] == esc(en["bvLead"].replace("{id}", "E1")) and all(st == "empty" for _, st in o["reserved"]["rows"])
          and len(o["reserved"]["rows"]) == len(e1),
          "сборка без модели и без айдишника на доске — на первом айдишнике своего движка (E1), все строки пусты")
    check(o["window"] == {"context": "→ --ctx-size 262144 — " + esc(en["bvModelWindow"]), "threads": "→ " + en["bvNothing"].replace("{why}", en["bvNoValue"])},
          "окно не задано — окно модели из её файла, так и сказано; negative: без потоков места потоки не выдуманы")

    bare = got["bareId"]
    check(bare["rows"] == 0 and bare["empty"] == esc(en["bvNoAliases"].replace("{id}", "E7"))
          and bare["unplaced"] == [esc(en["bvAdviceUnplaced"] + " " + en["bvAdviceNone"].replace("{words}", w).replace("{id}", "E7").replace("{flag}", w.split()[0]))
                                   for w in ("--temp 0.7", "--top-p 0.8", "--made-up 1")],
          "#650: у айдишника llama.cpp без единой команды советы модели названы не записанными, а не пропали вместе со строками "
          f"(получено {bare})")

    print("полнота единственного редактора, что вкладка зовёт (issue #195):")
    node = editor_node((ROOT / "static" / "index.html").read_text(encoding="utf-8"))
    missing = [name for marker, name in EDITOR_BLOCKS.items() if marker not in node]
    check(node != "" and not missing,
          "всё, что открывал диалог, живёт в одном узле #cellEditor, который вкладка ставит себе"
          + (f"; negative: вне узла осталось — {', '.join(missing)}" if missing
             else "; negative: блок, вынесенный из узла, до вкладки не доедет — пин краснеет"))

    print("алиасы не прочитаны:")
    au = got["aliasesUnread"]
    check(au == {"reading": True, "eid": False, "unread": True, "retry": True, "rows": 0},
          "читаются — так и сказано; не прочитаны — сказано и дана попытка ещё раз; negative: не пустая вкладка и не строки из ничего")
    check(got["aliasesRetried"] == {"reads": [False, True], "rows": len(e1)}, "попытка ещё раз читает заново — и строки приходят")

    print("строка о наборе, из которого запустили сборку (issue #205):")
    pv = got["provenance"]
    check(pv["absent"]["line"][0] == "absent" and pv["absent"]["honest"],
          "поля нет — прежняя честная строка (cwSetProvenance, data-t-state absent)")
    check(pv["named"]["line"][0] == "named" and pv["named"]["words"] and pv["named"]["liveName"]
          and not pv["named"]["storedName"] and not pv["named"]["honest"],
          "набор разрешается по id — назван живым именем и моментом взятия; negative: «конфиг не хранит» не говорит")
    check(pv["gone"] == {"line": [], "honest": False, "name": False, "hook": False},
          "набор удалён — о наборе ни слова; negative: «конфиг не хранит» не говорит — это была бы ложь")
    check(pv["renamed"]["line"][0] == "named" and "Renamed set" in pv["renamed"]["line"][1] and not pv["renamed"]["old"],
          "переименование набора метку не ломает: id тот же, имя — из живого набора")
    check(pv["noname"][0] == "named" and "window 4k" in pv["noname"][1], f"набор без имени назван значениями (получено {pv['noname']})")
    check(pv["timeless"][0] == "named" and en["lastStopUnknown"] in pv["timeless"][1],
          f"момент взятия нечитаем — сказано «неизвестно» (получено {pv['timeless']})")
    check(pv["kept"] and pv["cleared"][0] == "absent", "перерисовка вкладки хранит метку доски; доска без метки — её нет")
    check(pv["rule"] == ["absent", "named", "gone", "gone"], "правило трёх состояний — значениями")

    print("открытие:")
    check(got["bound"] == {"listeners": {"filled": 1, "saved": 1, "moved": 1, "answered": 1}, "doc": ["click", "click", "keydown", "mousedown", "click", "input", "change"], "editor": True},
          "bind: вкладка слышит «заполнена», «сохранена», «переехал», «ответили»; слушатели страницы — один раз (negative: второй bind не добавляет)")
    check(got["noKeeper"] == ["undefined", "undefined"], "negative: хранитель правок диалога ушёл вместе с диалогом — вопрос задаёт вкладка")
    check(got["readState"] == {"reads": [False, True], "data": True},
          "наборы запуска читаются одним чтением, пока читаются; negative: ensureDictionary(fresh) перечитывает")
    check(got["open"] is True and got["openFill"] == [["fill", "c1"]], "открыть — заполнить форму по ключу сборки, одним ключом")
    oh = got["openHtml"]
    check(oh["view"] == "open" and oh["top"] and oh["query"] and oh["onlyWords"] == en["bvOnly"].replace("{n}", "8").replace("{total}", str(len(e1))),
          "открыто: поиск и «только заданные или с советом» — 6 значений и 2 совета из всех строк")
    check(oh["eid"] == {"state": "closed", "disabled": False}, "форма держит сборку — айдишник можно выбрать")
    check(oh["context"] == ["32768", True] and oh["topP"] == ["1.5", [True, esc(en["bvOutOfRange"].replace("{min}", "0").replace("{max}", "1"))]],
          "число — полем ввода с цифровой клавиатурой; отказанное слово стоит в поле, под ним — почему")
    check(oh["flash"] == [["1", True, en["bvOn"]], ["0", False, en["bvOff"]], ["", False, en["bvUnset"]]],
          "переключатель — сегментами «вкл / выкл / не задано», нажат тот, что сказан (#651 шаг 5: значение может не быть задано — "
          "команда тогда не пишет флага; поля, которое форма пишет всегда, больше нет)")
    check(oh["kv"] == [["", False], ["f16", True], ["q8_0", False], ["q4_0", False]],
          "список — комбо из слов команды на E1 (role=option), со словом «не задано»; выбран тот, что сказан")
    check(oh["lora"] == ["", "empty"], "алиас без поля сборки (LoRA) получает поле ввода, пустое: значение сборка держит, как любое")
    check(oh["draft"] == [0, None], "negative: сборка на значениях не спрашивает черновика и не рисует заметки")
    check(oh["take"] == ["top-p", "temperature"] or oh["take"] == ["temperature", "top-p"],
          "«Взять» — у советов, что расходятся со значением: температура, top-p")
    check(oh["star"] is False, "зритель не получает кнопку избранного")
    check(oh["actions"] == {"add": False, "saveSet": False, "fields": True},
          "не админ: ни «+ Добавить алиас», ни «Сохранить как набор…»; кнопка второй половины — есть")
    check(oh["hide"] == [".cell-kind-row"] and oh["shown"] == sorted(SERVICE) and oh["foot"] == "",
          "вторая половина показывает только служебные поля айдишника; правок нет — подвал пуст")

    print("поля панелей раннеров прячутся по имени (#651 шаг 5, P5):")
    panel = PanelFields.of(ROOT / "static" / "index.html")
    unnamed = [(name, word) for name, word in panel if word != name]
    check(len(panel) >= 20 and not unnamed,
          "каждое поле панелей vLLM, Strata, Basalt и GR00T стоит в элементе со своим data-field: правило вкладки прячет его у сборки "
          f"на значениях, если поля нет в serviceFields (полей {len(panel)}, без своего имени: {unnamed})")
    box = {}
    for selector, said in CssRules.rules((ROOT / "static" / "css" / "form.css").read_text(encoding="utf-8")):
        if selector == ".runner-field":
            box.update(said)
    check(box == {"display": "contents"},
          "элемент `.runner-field`, что называет поле панели, не занимает места (display: contents): панель раскладывает подписи и "
          f"поля, как до него (получено {box})")

    print("строка запуска по источникам:")
    check(got["lineAsking"] == "asking" and got["lineAsked"] == [["h1", "E1", "32768", "4096"]],
          "форма заполнена — строку спросили один раз, у машины формы, с айдишником движка, на котором сборка стартует, и со "
          "значениями сборки (окно 32768) рядом с её полями (CTX_SIZE 4096 они везут как есть, строку делают значения); "
          "пока спрашивают — так и сказано")
    ln = got["line"]
    check(ln["state"] == "ready" and ln["words"] == [["service", "/opt/llama/llama-server"], ["service", "--model"], ["service", "/models/m/model.gguf"],
                                                     ["service", "--n-gpu-layers"], ["service", "99"],
                                                     ["alias", "--ctx-size"], ["alias", "32768"], ["build", "--threads"], ["build", "12"],
                                                     ["alias", "--parallel"], ["alias", "2"], ["own", "--foo"], ["own", "1"]],
          "каждое слово строки — по источнику, который назвал контроллер (sources): служебная часть, команды алиасов, поля сборки "
          "(потоки места), свои слова сборки")
    check(ln["legend"] == [["service", esc(en["bvLineService"])], ["build", esc(en["bvLineBuild"])], ["alias", esc(en["bvLineAlias"])], ["own", esc(en["bvLineOwn"])]],
          "легенда называет четыре источника")
    check(got["lineSeq"] == {"asked": ["3", "4"], "words": [["service", "llama-server"], ["alias", "--parallel"], ["alias", "4"]]},
          "negative: ответ на старый вопрос пришёл после нового — не нарисован; строка — последней правки")
    check(got["lineKept"] == {"state": "asking", "words": [["service", "llama-server"], ["alias", "--parallel"], ["alias", "4"]]}
          and got["lineBurst"] == [1, "2"],
          "пока спрашивают — прежние слова стоят, помечены asking; две правки подряд — один вопрос, с последним значением")
    check(got["lineRefused"] == {"state": "refused", "words": [], "text": True, "none": False},
          "negative: контроллер отказал строке — блок говорит его словами, тот же отказ, что встретит старт; "
          "старые слова не выдаются за новые")
    check(got["lineNone"] == {"state": "none", "words": [], "text": True},
          "контроллер не построил строку (модели нет) — так и сказано")
    check(got["lineUnavailable"] == {"state": "unavailable", "words": [], "text": True},
          "контроллер не ответил — так и сказано, а не «выберите модель»")
    check(got["lineKeyed"] == {"state": "refused", "words": [], "text": True, "english": False} and got["lineKeyedRu"] is True,
          "Ревью, находка о словах отказа (!1149): отказ с ключом вкладка говорит словами страницы на языке читателя, после смены "
          f"языка — на новом; negative: английская фраза контроллера не показана (получено {got['lineKeyed']}, ru {got['lineKeyedRu']})")

    print("поиск и «только заданные или с советом» — классами, не перерисовкой:")
    ff = got["filterFound"]
    check(ff["temperature"] == {"cws-off": False, "cws-found": True} and ff["context"] == {"cws-off": True, "cws-found": False}
          and ff["groups"] == [True, False, True],
          "поиск по команде (--temp) находит алиас и помечает; группа без найденных строк гаснет")
    more_words = en["bvFieldsMore"].replace("{n, plural, one {# more field} other {# more fields}}", "2 more fields")
    check(ff["extra"] is False and ff["key"] is True and ff["cors"] is True and ff["ctx"] is False and ff["found"] is False
          and ff["mmap"] is True and ff["editorGroups"] == [True, True, False, True] and ff["more"] == [False, more_words],
          "#650: вторая половина стоит одна, без поиска: поиск её полей не гасит; «только заданные» гасит пустые поля, но не свои слова сборки; "
          "группа редактора без видимых полей гаснет (и та, где только поля алиасов или поля вне служебных); под полями — сколько "
          "погашено: два, а не поле спрятанной панели, не поле алиаса и не поле, которого старт сборки на значениях не читает (MMAP) "
          f"(получено {ff})")
    fv = got["filterValue"]
    check(fv["context"] == {"cws-off": False, "cws-found": True} and fv["temperature"]["cws-off"] is True,
          "поиск находит строку и по значению (32768)")
    fs = got["filterSet"]
    check(fs["context"]["cws-off"] is False and fs["temperature"]["cws-off"] is False and fs["threads"]["cws-off"] is True
          and fs["groups"] == [False, False, True] and fs["extra"] is False and fs["key"] is True and fs["more"] == [False, more_words],
          "без поиска: заданная и с советом — видны, без значения и совета — погашена с группой; поле второй половины без слова — погашено")
    fa = got["filterAll"]
    check(not any(fa[k]["cws-off"] for k in ("context", "temperature", "threads")) and fa["groups"] == [False, False, False]
          and fa["extra"] is False and fa["key"] is False and fa["cors"] is False and fa["editorGroups"] == [False, True, False, True]
          and fa["more"][0] is True,
          "«только заданные» снято — видно всё; строки «ещё N полей» нет; negative: группа, где только поля алиасов или поля вне "
          f"служебных, так и погашена (получено {fa})")
    fo = got["filterOnFields"]
    one_more = en["bvFieldsMore"].replace("{n, plural, one {# more field} other {# more fields}}", "1 more field")
    check(fo == {"parallel": False, "topK": True, "mmap": True, "key": True, "editorGroups": [True, True], "more": [False, one_more]},
          "#651 шаг 5.4c, R3: сборка на полях на айдишнике, что стартует из значений, — вторая половина показывает ей только "
          "служебные поля, как сборке на значениях: группа поля алиаса со словом гаснет, «ещё N полей» считает только пустое "
          "служебное поле (API_KEY); negative: поле вне служебных (MMAP) спрятано и не посчитано — до R3 оно было полем этой "
          f"половины (получено {fo})")
    check(got["filterPaints"] == 0, "negative: фильтр не перерисовывает строки")
    check(got["filterRefused"] == [False, True],
          "слово, которого шаблон не берёт, видно и при «только заданные», даже без совета: «Применить» ждёт, пока его исправят; "
          "стёрто — строка без значения и совета гаснет")
    df = got["drawnFilter"]
    said_rows = C1_SET | {"top-p", "temperature"}
    check(set(df["set"]["rows"]) == said_rows and df["set"]["found"] == [] and df["set"]["all"] > len(said_rows) and set(df["set"]["groups"]) < set(df["every"]["groups"]),
          "#750, ошибка 2: сама разметка блока говорит, какие строки видны с галочкой «Только заданные и с советом»: заданные и с советом, пустые группы погашены "
          f"(получено {df['set']})")
    check(df["command"]["rows"] == df["command"]["found"] == ["temperature"] and len(df["command"]["groups"]) == 1 and df["value"]["rows"] == ["context"]
          and df["none"]["rows"] == [] and df["none"]["groups"] == [],
          f"и поиск — по команде и по значению, с отметкой найденного; negative: слово, которого нет нигде, не оставляет ни строк, ни групп (получено {df['command']}, {df['value']}, {df['none']})")
    check(len(df["every"]["rows"]) == df["every"]["all"] == len(df["idle"]["rows"]) and len(df["other"]["rows"]) == df["other"]["all"] and df["other"]["found"] == [],
          "negative: без галочки, у сборки, которую форма не держит, и рядом с чужим поиском — все строки")
    check(set(df["erased"]["rows"]) == said_rows and set(df["typed"]["rows"]) == said_rows and df["saved"] is True and set(df["applied"]["rows"]) == said_rows - {"context"},
          "число стёрли, чтобы набрать другое: строка не уходит из-под каретки; negative: пустое значение применено — строка больше не заданная "
          f"(получено {df['erased']['rows']}, после «Применить» {df['applied']['rows']})")
    check(got["filterCaret"] == [[False, True], [True, False], [True, True], [True, False], [True, True]],
          "строка, в которой стоит каретка, не гаснет — ни у значений, ни у служебных полей; стёртое поле, которое было сохранено, видно, пока это не применили; "
          f"negative: без каретки и без правки пустые строки погашены (получено {got['filterCaret']})")
    check(got["filterShowAll"] == [True, False, False, False, True],
          "#650: «Показать все» снимает «только заданные»: погашенные поля второй половины снова стоят, строки «ещё N полей» нет")

    print("значение записано:")
    a = got["afterSet"]
    check(got["setContext"] is True and a["puts"] == ["8192"] and a["field"] == "4096" and a["row"] == "changed" and a["words"] == "→ --ctx-size 8192",
          "значение — в значения формы, её рукой (putValues); строка — changed, команда пишет новое; negative: поле CTX_SIZE не тронуто")
    check(a["dirty"] == [] and a["values"] == ["context"] and f'{esc(en["cwDirtyText"].replace("{fields}", "Context window"))}</span>' in a["foot"]
          and 'data-cell-window-discard="c1"' in a["foot"] and 'data-cell-window-apply="c1"' in a["foot"],
          "подвал называет алиас по имени, а не поле, и даёт «Отменить» и «Применить»")
    check(a["writes"] == 1 and a["paints"] == 1 and a["focus"] == [1, [4, 4]],
          "одна запись — одна перерисовка строк; слушатель формы не рисует второй раз; поле ввода и каретка возвращены руке")
    check(got["inSight"] == {"seen": [1, 2, 2, 2], "moved": [], "how": {"block": "nearest"}, "bar": ""},
          "#652: полоса встала — поле под рукой остаётся на виду, и нажатие на само поле под полосой его открывает; negative: нажали «▾» другой строки "
          f"или звезду, клавиатура не в списке, полосы нет — ничего не двигается (получено {got['inSight']})")
    check(got["back"] == {"dirty": [], "values": [], "foot": ""}, "вернул как было — правок нет, подвал пуст")
    says = lambda words, live=True: {"tip": words, "words": words, "buttons": [["Discard", live], ["Apply", live]]}  # noqa: E731
    check(got["barSays"] == [says("Not applied: a&lt;1&gt;, b, c, d and 2 more. The assembly runs with its old settings until it restarts."),
                             says("Not applied: a, b, c, d."), says("Not applied: a.", live=False), ""],
          "#652: полоса называет 4 изменённых имени и сколько ещё, целиком и в подсказке; у работающей сборки — что до перезапуска та держит прежние "
          f"настройки; кнопки названы словами и закрыты, пока идёт запись; negative: ничего не изменено — полосы нет (получено {got['barSays']})")
    print("сохранено поверх работающего процесса (#652):")
    so = got["savedOver"]
    nothing = lambda times=0: {"words": "", "buttons": [], "hook": [], "role": "", "times": times}  # noqa: E731
    line = lambda times=0: {"words": en["savedAfterRestart"], "buttons": [], "hook": ["cell-window-saved", "savedAfterRestart"], "role": "status", "times": times}  # noqa: E731
    bar = lambda times=0: {"words": "Not applied: Context window. " + en["cwDirtyRunning"], "buttons": ["Discard", "Apply"], "hook": ["cell-window-dirty", "dirty"],  # noqa: E731
                           "role": "status", "times": times}
    still = lambda said: {**said, "times": 0}  # noqa: E731
    check(so["opened"]["words"] == "" and still(so["changed"]) == bar(), f"открыта — в полосе ничего; изменено — «Не применено» и две кнопки (получено {so['opened']}, {so['changed']})")
    check(so["changedAndRead"] == bar(), "чтение доски полосу с кнопками не перерисовывает: кнопка под клавиатурой остаётся той же (получено "
          f"{so['changedAndRead']})")
    check(so["spelled"] == [True, True], "имя с апострофом браузер отдаёт в своём написании: чтение доски и тогда не перерисовывает полосу с кнопками (получено "
          f"{so['spelled']})")
    check(still(so["applied"]) == line(), f"применено над работающим процессом: в той же полосе — «{en['savedAfterRestart']}», кнопок нет (получено {so['applied']})")
    check(so["read"] == line(), f"доска прочитана ещё два раза, процесс тот же: строка стоит и не перерисована (получено {so['read']})")
    check(still(so["changedAgain"]) == bar() and still(so["discarded"]) == line(), "снова изменено — строка уступает место «Не применено» с кнопками; «Отменить» — строка "
          f"вернулась (получено {so['changedAgain']}, {so['discarded']})")
    check(still(so["another"][0]) == line() and so["another"][1:] == [True, ""] and still(so["cameBack"]) == line(),
          f"выбрана другая сборка и снова эта — строка стоит; negative: у другой сборки строки нет (получено {so['another']}, {so['cameBack']})")
    check(still(so["broughtBack"]) == nothing(), f"прежние значения процесса возвращены и применены: строки нет (получено {so['broughtBack']})")
    check(still(so["appliedAgain"]) == line() and still(so["restarted"]) == nothing(), "процесс сменился — чтение доски строку убрало (получено "
          f"{so['appliedAgain']}, {so['restarted']})")
    check(still(so["stands"]) == nothing(), f"negative: применено, когда модель стоит, — о перезапуске ни слова (получено {so['stands']})")
    check(got["space"] == ["chatml ", "chatml", [7, 7], "chatml"] and got["spaceBack"] == [],
          "пробел перед следующим словом остаётся в поле: значение читается без пробелов по краям, а поле, в котором печатают, "
          "получает набранный текст и каретку назад")
    check(got["spaceOther"] == ["llama3", "llama3"],
          "negative: значение, которое записала другая рука, нарисовано как есть — набранный текст его не закрывает")
    ty = got["typing"]
    check(ty[0] == ["refused", "-", [True, esc(en["bvNotNumber"])], refused_line]
          and ty[1] == ["changed", "-1", [False, "Whole number · -2–10485760"], "→ --predict -1"],
          "набирают «-1»: на «-» строка — отказ, «-» стоит в поле и рука печатает дальше, в строку не пишется ничего; «-1» — значение, "
          "команда пишет --predict -1")
    check(got["typingBack"] == [], "поле стёрто — правок нет")
    sl = got["switchList"]
    check(sl["said"] == [False, "q8_0"] and sl["values"] == ["flash-attention", "kv-cache"] and sl["names"] == ["Flash attention", "KV cache type"],
          "переключатель пишет значение false, список — своё слово; подвал называет два алиаса")
    nothing = "→ " + en["bvNothing"].replace("{why}", en["bvNoValue"])
    check(got["switchUnset"] == [True, False, "empty", nothing, ["1", "0", ""], ["1", "0", ""]],
          "«не задано» у всякого переключателя снимает значение: строка пуста, команда ничего не пишет (#651 шаг 5); "
          "negative: прежде флажок, который форма пишет всегда, не давал «не задано»")
    check(got["promptCache"] == [True, "→ --cache-prompt", False, "empty", nothing],
          "переключатель «вкл» пишет true и свой флаг; «не задано» убирает значение")
    check(got["switchBack"] == [], "вернул как было — правок нет")
    check(got["lora"] == [True, "a.gguf", "changed", "→ --lora a.gguf"],
          "значение алиаса, которого не держало ни одно поле (LoRA), пишется, как любое; negative: прежде строка его не принимала")
    ad = got["advice"]
    check(ad["take"] is True and ad["value"] == "0.7" and ad["row"] == ["changed", [True, "⟦done⟧ " + esc(en["bvAdvice"].replace("{v}", "0.7"))]],
          "«Взять» пишет совет значением; строка говорит, что совет и есть её значение")
    check(ad["none"] == [False, False] and ad["back"] == [], "negative: у строки без совета «Взять» ничего не пишет")
    check(got["noField"] == 0, "negative: ни одна правка вкладки не пишет поля формы — только её значения")

    print("айдишник движка: выбор, проба, взятие:")
    pk = got["picker"]
    n_on = {eid: len(on(eid)) for eid in ("E1", "E2", "E3", "E4")}
    novers = esc(en["engineIdsNoVersion"])
    counted = lambda n: esc(f"{n} alias{'' if n == 1 else 'es'} with a command")  # noqa: E731
    check(pk["opened"] is True and pk["state"] == "open" and pk["grid"] == "settings:c1"
          and pk["pills"] == [["all", True, "All", 5], ["fit", False, "Fitting", 0], ["host", False, "On h1", 2]],
          "issue #720: выбор открыт — сетка айдишников, как в окне сборки: поиск и три фильтра с числами; «На h1» — машина сборки "
          f"(получено {pk['pills']})")
    check(pk["tiles"] == [["llama-server", "llama.cpp", "open", "", ["E5", "E1"]], ["vllm", "vLLM", "open", "", ["E2"]],
                          ["basalt", "Basalt", "open", "", ["E3"]], ["strata", "strata", "open", "", ["E4"]]] and pk["menus"] == 0,
          "issue #748: те же плитки, что в новой сборке: движок и его айдишники, новая версия первой; первыми — движки, чья версия есть на "
          "машине сборки; negative: Basalt и Strata, которых правило формы не пускает к этому файлу, предлагаются — отказа по файлу нет (#720); "
          "айдишник без движка (E6) не нарисован; меню «⋯» у плиток здесь нет. Strata названа по id: строка реестра теста старая, без labelKey "
          f"(получено {pk['tiles']}, {pk['menus']})")
    check(pk["cards"] == [["E5", "offered", False, ["E5", "· probe", "b9000", "5"], f"E5 · probe · llama.cpp b9000 · {counted(5)}", ""],
                          ["E1", "current", False, ["E1", "v1.1.0", str(n_on["E1"]), en["bvIdNow"]], f"E1 · llama.cpp v1.1.0 · {counted(n_on['E1'])} · {en['bvIdNow']}", ""],
                          ["E2", "offered", False, ["E2", novers, str(n_on["E2"])], f"E2 · vLLM {novers} · {counted(n_on['E2'])}", ""],
                          ["E3", "offered", False, ["E3", novers, str(n_on["E3"])], f"E3 · Basalt {novers} · {counted(n_on['E3'])}", ""],
                          ["E4", "offered", False, ["E4", novers, str(n_on["E4"])], f"E4 · strata {novers} · {counted(n_on['E4'])}", ""]],
          "на кнопке: айдишник, версия, серое число алиасов с командой, у нынешнего — «сейчас»; читалке экрана число названо словами; "
          f"negative: слов «не отмечен» и «можно выбрать и попробовать» нет — отметки ещё не прочитаны, выбрать можно любой (получено {pk['cards']})")
    check(pk["legend"] == ["12", counted(12).removeprefix("12 "), "⟦done⟧ " + en["fitAuto"], en["engineIdsMissingOn"].replace("{machines}", "h1")],
          f"справа от фильтров — что значат серое число, галочка и пунктир (получено {pk['legend']})")
    check(pk["refused"] == [False, False, 0], "negative: айдишник без движка и несуществующий айдишник не выбираются")
    check(pk["current"] == [True, False, "", 0], "айдишник, на котором сборка, закрывает выбор: ни пробы, ни смены")
    check(pk["sameTried"] == {"tried": True, "trial": "E5", "calls": 0, "idChanged": False},
          "#650: айдишник того же движка — сначала проба, как любой другой (макет 3: E1 → E2, оба llama.cpp); negative: форма не тронута, "
          f"айдишник не сменён (получено {pk['sameTried']})")
    look = esc(en["bvTrialUnknown"].replace("{block}", en["bvLineHead"]))
    check(pk["sameUnknown"] == {"state": "unknown", "words": [esc(en["bvTrialHead"].replace("{id}", "E5")), look]},
          "#650 круг 3: пока контроллер не сказал, на чём сохранение на E5 оставит сборку, проба строку не обещает — говорит, где её "
          f"проверить после выбора, блоком, как он подписан на экране; negative: круг 2 сразу обещал строку из команд E5 (получено {pk['sameUnknown']})")
    c1_taken_e5 = sorted(C1_SET)
    check(pk["sameAsk"] == {"asks": 1, "engineId": "E5", "values": c1_taken_e5, "runner": "llama-server"},
          "режим спрошен у контроллера один раз — на пробу E5, с её айдишником и значениями, которые оставит «Взять E5»: все, кроме "
          "top-p 1.5 — его шаблон не берёт; negative: нынешний айдишник и не предложенные не спрашивают ничего "
          f"(получено {pk['sameAsk']})")
    lost = [a for a in on("E1") if a["id"] in C1_SET and a["id"] not in ON_E5]
    lost_words = {"all-experts-in-ram": en["bvOff"], "expert-layers-in-ram": "12"}
    want_same = [esc(en["bvTrialHead"].replace("{id}", "E5")), esc(en["bvTrialLine"].replace("{id}", "E5")),
                 f"{len(lost)} set aliases have no command on E5. Their values stay in the assembly but leave the line:",
                 *[esc(f"{a['name']} — {lost_words[a['id']]}") for a in lost],
                 f"E5 does not take 1 value: {names['top-p']} (1.5). “Take E5” leaves it out of the assembly.",
                 *[esc(en["bvAdviceUnplaced"] + " " + en["bvAdviceNone"].replace("{words}", w).replace("{id}", "E5").replace("{flag}", w.split()[0]))
                   for w in ("--temp 0.7", "--top-p 0.8", "--made-up 1")],
                 esc(en["bvTrialRunning"].replace("{id}", "E5"))]
    check(len(lost) == 2 and pk["sameState"] == "values" and pk["sameWords"] == want_same,
          "E1 → E5 на значениях: проба обещает строку из команд E5; заданные алиасы без команды на E5 названы каждый со значением "
          "(«… — выкл», «… — 12») — остаются в сборке, уходят из строки; значение, которого E5 не берёт (top-p 1.5), названо — «Взять» "
          "его не оставит; советы, что E5 не запишет, и что работающая возьмёт со следующего старта "
          f"(получено {pk['sameState']}, {pk['sameWords']})")
    check(pk["sameAbove"] and pk["sameButtons"] == [True, True]
          and pk["sameMarked"] == {"trial": ["E5"], "now": ["E1"], "words": [["E5", "offered", en["bvIdTrial"], en["bvIdTrial"]], ["E1", "current", en["bvIdNow"], en["bvIdNow"]]]},
          "предупреждение и кнопки «Взять E5» и «Отмена» стоят над сеткой — видны сразу; в сетке E5 назван пробой, E1 — нынешним, глазу и читалке экрана "
          f"(получено {pk['sameMarked']})")
    sm = pk["same"]
    c1_values = {"context": "32768", "parallel": "2", "flash-attention": True, "kv-cache": "f16", "all-experts-in-ram": False, "expert-layers-in-ram": "12"}
    check(sm["took"] is True and sm["calls"] == [["pick", "E5", "llama-server"], ["values", c1_values]] and sm["picking"] is False
          and sm["dirty"] == [] and sm["values"] == ["top-p"] and sm["idChanged"] is True
          and f'{esc(en["cwDirtyText"].replace("{fields}", en["bvEngineId"] + " E5, " + names["top-p"]))}</span>' in sm["foot"],
          "«Взять E5»: айдишник взят, значения остались при алиасах — кроме top-p 1.5, которого E5 не берёт; поля не тронуты; подвал "
          f"называет айдишник и ушедшее значение и даёт «Применить» (получено {sm})")
    e5 = pk["onE5"]
    e5_rows = [a["id"] for a in on("E1") if a["id"] in ON_E5]
    check(e5["rows"] == e5_rows and e5["counts"] == "5 aliases have commands on E5. Set: 4, model advice: 0."
          and e5["label"] == ["E5", "· probe", "llama.cpp b9000 · " + en["bvIdRuleExact"]],
          "вкладка читает новый айдишник: его пять алиасов по группам и местам, счёт, имя айдишника")
    check(len(e5["unplaced"]) == 3 and all("no alias on E5" in line for line in e5["unplaced"]),
          "на E5 нет алиасов с --temp и --top-p: все три совета названы не записанными")
    check(e5["hide"] == [".cell-kind-row"] and e5["shown"] == sorted(f for f in SERVICE if f != "CORS_ORIGINS"),
          f"вторая половина показывает служебные поля E5, а не E1: CORS_ORIGINS ушло (получено {e5['hide']}, {e5['shown']})")
    check(pk["leave"] is False, "смена айдишника не применена — уйти к другой сборке можно только со слова оператора")
    check(pk["e2Ask"] == {"engineId": "E2", "values": ["all-experts-in-ram", "context", "expert-layers-in-ram", "flash-attention", "parallel"],
                          "runner": "vllm"},
          "режим пробы E2 спрошен на том, что оставит «Взять E2»: раннер, который запишет выбор (CellForm.readAs, заметка 18165), и "
          "значения без f16 — его список команды E2 не берёт; значения алиасов без команды на E2 остаются при алиасах "
          f"(получено {pk['e2Ask']})")
    check(pk["trial"] is True and pk["trialState"] == "values" and pk["trialWords"] == [
        esc(en["bvTrialHead"].replace("{id}", "E2")), esc(en["bvTrialLine"].replace("{id}", "E2")),
        "1 set alias has no command on E2. Its value stays in the assembly but leaves the line:",
        esc("Flash attention — " + en["bvOn"]),
        "E2 does not take 1 value: KV cache type (f16). “Take E2” leaves it out of the assembly.",
        esc(en["bvTrialRunning"].replace("{id}", "E2"))] and pk["trialButtons"] == [True, True, 1],
          "другой движок на значениях (движок перешёл, значения не пусты, строки сходятся) — слова макета: строка из команд E2, что уйдёт "
          "из строки — со значением (у Flash attention нет команды на E2), чего команды E2 не берут (f16 не из их списка), и работающая "
          f"возьмёт со следующего старта (получено {pk['trialState']}, {pk['trialWords']})")
    check(pk["cancelled"] == ["", False], "«Отмена» убирает пробу")
    tk = pk["taken"]
    on_e2 = {key: value for key, value in c1_values.items() if key != "kv-cache"}
    check(tk["took"] is True and tk["calls"] == [["pick", "E2", "vllm"], ["values", on_e2]]
          and tk["runner"] == "vllm" and tk["names"] == [en["bvEngineId"] + " E2", names["kv-cache"], names["top-p"]],
          "«Взять E2»: раннер формы идёт за движком, значения остаются при алиасах; f16 не остался — его E2 не берёт; подвал называет "
          f"айдишник и ушедшие значения, а не RUNNER (получено {tk})")
    check(tk["rows"] == n_on["E2"] and tk["lead"] == esc(en["bvLead"].replace("{id}", "E2")),
          "вкладка читает E2, и ведущая строка называет его — negative: перерисовка слоёв без ведущей строки оставила бы E1")
    check(pk["discarded"] == {"id": "E1", "runner": "llama-server", "values": {**c1_values, "top-p": "1.5"}, "pending": False, "foot": "", "picking": False},
          "«Отменить» возвращает сохранённый айдишник, движок, поля и значения")
    check(pk["lateAnswer"] == ["", None, False],
          "ответ на пробу, которую кончило «Взять», отброшен: проба не вернулась; negative: без счёта спрашиваний он нарисовал бы её снова")
    un = pk["unknown"]
    check(un["two"] and un["stale"] == {"trial": "E2", "state": "unknown"},
          "ответ на пробу E5, которую сменила проба E2, отброшен: E2 не говорит чужого режима")
    off_e2 = len(C1_SET - {a["id"] for a in on("E2")})
    check(off_e2 == 3 and un["state"] == "unknown"
          and un["words"] == [esc(en["bvTrialHead"].replace("{id}", "E2")), look, f"{off_e2} set aliases have no command on E2:"]
          and un["buttons"] == [True, True],
          "контроллер не ответил — проба говорит, где проверить строку после выбора; список алиасов без команды и обе кнопки на месте "
          f"(получено {un})")
    us = pk["unsaid"]
    check(us == {"asks": 0, "trial": "E2", "state": "unknown", "words": [esc(en["bvTrialHead"].replace("{id}", "E2")), look]},
          "выбор раннера, конфиг которого форма не скажет до выбора (старт пакета ставит свои поля), не спрошен: проба говорит, где "
          "проверить строку после выбора (заметка 18165); negative: спрошенный на полях прежнего раннера ответ мог обещать значения, "
          f"а сохранение — оставить поля (получено {us})")

    print("сетка айдишников в настройках сборки (#720, вариант Б владельца):")
    gr = got["grid"]
    order = [c[0] for c in gr["cards"]]
    check(gr["opened"] is True and gr["state"] == "read" and gr["before"] == ["E5", "E1", "E10", "E2", "E3", "E4"]
          and order == ["E4", "E2", "E5", "E1", "E10", "E3"],
          "отметки модели спрошены, когда выбор открыт; пока их нет — порядок таблицы, движки с версией на машине первыми; пришли — "
          f"сначала «запускалась», потом «отмечен», потом остальные (получено {gr['before']}, {order})")
    e4, e2, e5, e10 = gr["cards"][0], gr["cards"][1], gr["cards"][2], gr["cards"][4]
    day = e4[3][2].removeprefix("⟦done⟧ ")
    check(re.fullmatch(r"[\d./]+", day) and e4[4] == f"E4 · strata {novers} · {en['engineFactRan'].replace('{day}', day)} · {counted(n_on['E4'])}"
          and e2[3] == ["E2", novers, str(n_on["E2"])] and e2[4] == f"E2 · vLLM {novers} · LLM · {en['jobAsr']} · {en['fitManual']} · {counted(n_on['E2'])}" and f" · {en['fitNone']} · " in e5[4],
          "отметка: запускавшийся — галочка и день на кнопке и слова для читалки; отмеченный и не отмеченный — словами для читалки, на кнопке их "
          f"говорят рамка и звезда (получено {e4}, {e2}, {e5})")
    why = en["bvIdNoRunner"].replace("{engine}", "ghost")
    check(e10 == ["E10", "refused", True, ["E10", "v9", "0"], f"E10 · ghost v9 · {en['fitNone']} · {counted(0)} · {why}", ""] and gr["tiles"][3] == ["ghost", "ghost", "refused", why, ["E10"]],
          f"движка нет в реестре — айдишник закрыт, причина целиком в плитке и в подсказке (получено {e10}, {gr['tiles'][3]})")
    check([tile[3] for tile in gr["tiles"]] == ["", f"LLM · {en['jobAsr']}", "LLM", why, ""] and e2[5] == "\nLoads whole" and e5[5] == "",
          "справа в плитке — что движок умеет, словами каталога; заметка о движке — в подсказке айдишника с новой строки; negative: каталог о "
          f"движке не говорит — справа пусто (получено {gr['tiles']}, {e2[5]!r})")
    check(gr["pills"] == [["all", True, "All", 6], ["fit", False, "Fitting", 2], ["host", False, "On h1", 3]] and gr["empty"] is True,
          f"фильтры с числами; пустое состояние нарисовано скрытым — его показывает поиск на месте (получено {gr['pills']})")
    check(gr["stars"] == [["E4", "m", "off"], ["E2", "m", "off"], ["E5", "m", "on"], ["E1", "m", "on"], ["E10", "m", "on"], ["E3", "m", "on"]]
          and gr["lit"] == 2,
          f"звезда у каждого айдишника — для модели сборки (папка её файла, m); у отмеченных горит и снимает отметку (получено {gr['stars']})")
    check(gr["fit"] == [True, ["E4", "E2"], [["all", False, "All", 6], ["fit", True, "Fitting", 2], ["host", False, "On h1", 3]]]
          and gr["host"] == [True, ["E5", "E1", "E10"]] and gr["reset"] == [True, "all", ["E4", "E2", "E5", "E1", "E10", "E3"]],
          f"фильтры «Подходят» и «На h1» показывают свои айдишники; «Показать все» возвращает все (получено {gr['fit']}, {gr['host']}, {gr['reset']})")
    check(gr["search"] == ["basalt", None, "basalt"] and gr["found"] == ["E4", "E2", "E5", "E1", "E10"],
          "слово в поиске запомнено, и при следующей отрисовке скрыты айдишники, которых оно не находит; negative: поиск чужой сетки "
          f"(окна сборки) вкладка не слышит (получено {gr['search']}, {gr['found']})")
    st = gr["star"]
    check(st["pressed"] is True and st["held"] is True and st["trial"] == "" and st["picks"] == 0 and st["picksAfter"] == 0
          and st["posts"] == [["/api/model-fits", {"model": "m", "engineId": "E1", "fit": True}],
                              ["/api/model-fits", {"model": "m", "engineId": "E2", "fit": False}]]
          and st["order"] == ["E4", "E5", "E1", "E2", "E10", "E3"] and st["off"] is True and st["after"] == ["E4", "E5", "E1", "E10", "E2", "E3"],
          "звезда ставит отметку модели у контроллера, кнопка ждёт ответа, и ничего не выбрано: ни пробы, ни смены айдишника; сетка "
          f"перерисована — движок E1 среди отмеченных; снятая отметка возвращает E2 к остальным (получено {st})")
    check(gr["viewer"] == {"buttons": 0, "lit": 2, "press": False, "posts": 0},
          f"negative: зритель видит горящие звёзды отметок и нажать их не может (получено {gr['viewer']})")
    check(gr["tried"] == [True, "E3", True, False],
          "issue #720: Basalt, которого правило формы не пускает к этому файлу, выбирается в пробу, как любой айдишник; negative: движок, "
          f"которого нет в реестре, не выбирается (получено {gr['tried']})")
    nm = gr["noModel"]
    check(nm == {"order": ["E5", "E1", "E10", "E2", "E3", "E4"], "stars": 0, "lit": 0, "marked": 0, "said": 0,
                 "pills": [["all", True, "All", 6], ["fit", False, "Fitting", 0], ["host", False, "On h1", 3]]},
          "сборка без файла модели (15 из 91 на живом караване, 19.12.2026): ни отметок, ни звёзд, ни слов «не отмечен» или об ошибке — сначала "
          f"движки на машине (получено {nm})")
    check(gr["closed"] == [False, False], "выбор закрыт — сетки нет")
    own = gr["own"]
    check(own["card"][:4] == ["E10", "offered", False, ["E10", "v9", "0"]] and own["card"][4].endswith(f" · {en['machineBuildOwnWeights']}")
          and own["tile"] == ["ghost", "ghost", "open", en["engineTileOwnModel"], ["E10"]]
          and own["ignored"] == {"ok": True, "why": "", "ownModel": True} and own["plain"] == {"ok": True, "why": "", "ownModel": False},
          "движок своих весов (нет вкладки в редакторе или выбор файла ему не нужен) предложен: плитка говорит «модель своя», подсказка — теми же "
          "словами целиком, что в окне сборки; это не отказ; negative: обычный движок такого не говорит "
          f"(получено {own})")

    print("сборка на полях: черновик значений (#651 шаг 5):")
    reason = esc('TOP_P = "1.5": the template does not take it')
    take = [["data-cell-settings-draft-take", esc(en["bvDraftTake"])]]
    retry = [["data-cell-settings-draft-retry", esc(en["cloudTryAgain"])]]
    da = got["draftAsking"]
    check(da == {"asks": ["c4"], "note": {"state": "asking", "words": [esc(en["bvDraftAsking"])], "buttons": []}, "states": ["unheld"],
                 "line": [None], "pending": False},
          "форма держит сборку на полях — контроллер спрошен один раз, по её id, что её поля говорят значениями; пока спрашивают — так и "
          f"сказано; строку спросили без значений — у сборки их нет (получено {da})")
    dr = got["draftReady"]
    check(dr["note"] == {"state": "ready", "words": [esc(en["bvDraftReady"]), esc(en["bvDraftWhy"]), reason], "buttons": take}
          and dr["states"] == {"context": "draft", "parallel": "unheld", "threads": "draft", "top-p": "unheld"}
          and dr["words"] == ["8", "8192", "—"] and dr["controls"] == 0 and dr["take"] is False,
          "ответ — строки говорят значения полей словами, без контролов (draft), остальные — прочерк; заметка: чем сборка стартует, "
          f"почему караван оставил её на полях — словами контроллера, и кнопка перевода (получено {dr})")
    check(got["draftSetAsking"] == {"values": {}, "omitted": ["THREADS", "TOP_P"]}
          and got["draftSetReady"] == {"values": {"threads": "8", "context": "8192"}, "omitted": []},
          "#651 R3: «Сохранить как набор…» сборки на полях — пока черновик контроллера не прочитан, значений нет (страница не "
          "выдумывает их из полей), и названа каждая настройка сборки; черновик готов — набор берёт его значения; служебных полей "
          "у сборки нет, и поле, что перенос оставил (TOP_P), называет заметка черновика, а не список набора "
          f"(получено {got['draftSetAsking']}, {got['draftSetReady']})")
    check(dr["pending"] is False and dr["foot"] == "" and dr["set"] is False and dr["values"] is None,
          "negative: показанный черновик — ещё не правка: подвал пуст, значение в строку не пишется, у формы значений нет")
    dt = got["draftTaken"]
    check(dt["took"] is True and dt["values"] == {"threads": "8", "context": "8192"} and dt["input"] == "8192"
          and dt["states"] == {"context": "changed", "parallel": "empty", "threads": "changed", "top-p": "empty"}
          and dt["note"] == {"state": "taken", "words": [esc(en["bvDraftTaken"]), esc(en["bvDraftWhy"]), reason], "buttons": []}
          and dt["pending"] is True and f'{esc(en["cwDirtyText"].replace("{fields}", en["bvOntoValues"]))}</span>' in dt["foot"]
          and dt["again"] is False,
          "«Перевести сборку на эти значения» — значения в руках формы: строки правятся, заметка говорит, что «Применить» запустит "
          f"сборку из них, подвал называет перевод; negative: второе нажатие ничего не делает (получено {dt})")
    check(f'{esc(en["cwDirtyText"].replace("{fields}", en["bvOntoValues"]))}</span>' in got["draftEdited"]["foot"]
          and got["draftEdited"]["values"] == {"threads": "8", "context": "16384"},
          "правка после перевода — в значения; подвал всё так же называет перевод")
    dp = got["draftApplied"]
    check(dp == {"applied": True, "saved": {"threads": "8", "context": "16384"}, "fields": {"THREADS": "8", "TOP_P": "1.5", "RUNNER": "llama-server"},
                 "note": None, "states": {"context": "set", "parallel": "empty", "threads": "set", "top-p": "empty"}, "pending": False,
                 "foot": "", "asks": 1},
          "«Применить» отправляет значения, поля сборки — как были (из значений не пишется ни одно); заметки больше нет, строки — set; "
          f"negative: черновик заново не спрошен (получено {dp})")
    check(got["draftAgain"] == {"asks": ["c4", "c4"], "note": "asking", "values": None}
          and got["draftSame"] == {"state": "ready", "words": [esc(en["bvDraftReady"]), esc(en["bvDraftSame"])], "buttons": take},
          "сборка снова на полях — «Отменить» заполняет форму полями и спрашивает черновик заново; без причин заметка говорит, что "
          "караван переведёт её при следующем старте")
    check(got["draftDiscard"] == [True, True, None, False],
          "«Отменить» после перевода — сборка остаётся на полях: значений у формы нет, правок нет")
    check(got["draftLate"] == {"asks": 4, "note": "asking"},
          "negative: ответ на черновик, который отпустило новое заполнение, не нарисован")
    check(got["draftFailed"] == {"state": "failed", "words": [esc(en["bvDraftFailed"].replace("{error}", "the controller did not answer"))], "buttons": retry}
          and got["draftRetried"] == {"retried": True, "asks": 5, "note": "asking"}
          and got["draftError"] == {"state": "failed", "words": [esc(en["bvDraftFailed"].replace("{error}", "no model to build the line of"))], "buttons": retry},
          "контроллер не ответил — сказано, и «Попробовать снова» спрашивает заново; ответ с ошибкой строки — её словами; "
          "negative: не пустые строки вместо черновика")

    print("кнопка второй половины (шов #196):")
    fo = got["fieldsOpen"]
    check(got["fields"] is True and fo["host"] == "cws-engine-c1" and fo["open"] is True and fo["node"] == ["cellEditor"]
          and fo["moved"] == "open" and fo["btn"] == "⟦back⟧ " + esc(en["bvFieldsClose"].replace("{n}", str(len(e1)))),
          "кнопка позвала ЕДИНСТВЕННЫЙ редактор в хост вкладки; кнопка теперь ведёт назад к значениям алиасов")
    check(fo["half"] == "fields" and fo["drawn"] and fo["now"] and not fo["add"] and not fo["saveSet"],
          "#650 (макет 4): вторая половина стоит вместо первой — вкладка говорит «fields»; наверху «‹ Значения алиасов» и нажатая "
          "«Служебные поля и поля сборки ▾»; negative: ни «Добавить алиас», ни «Сохранить как набор…» — они у значений")
    fh = got["fieldsHome"]
    check(fh["again"] is True and fh["host"] == "cellEditorHome" and fh["left"] == [] and fh["open"] is False and fh["half"] == "values",
          "та же кнопка — редактор убран домой; negative: прежний хост пуст — двух редакторов быть не может")
    check(got["other"] == [True, "cellEditorHome", [], "idle", "open"],
          "другой сборке форма открылась, пока редактор стоял в первой вкладке: редактор ушёл домой, первая вкладка — idle")
    m = got["mounted"]
    check(got["mountedBefore"] is True and m == [True, "cws-engine-c1", "cws-engine-c1", 0],
          "доска перерисована и хост заменён — редактор вернулся в него же; #750: в поле, из которого человек уже вышел, каретка не возвращается "
          f"(получено {m})")
    check(got["mountedIdle"] is False, "negative: редактор не в этой вкладке — перерисовка ничего не двигает")

    print("«+ Добавить алиас» и «Сохранить как набор…»:")
    check(got["saveSetViewer"] == {"no": False, "reads": 0, "add": False},
          "negative: не админ — ни набора, ни ссылки на новый алиас")
    ss = got["saveSet"]
    check(ss["yes"] is True and ss["opened"] == 1 and ss["values"] == ss["taken"] and "threads" in ss["values"]
          and "slots" not in ss["values"] and ss["omitted"] == ["EXTRA_ARGS"] and ss["runner"] == "llama-server",
          "#651 шаг 5.4c: админ — набор сборки на значениях открывается с её значениями по ID алиаса, какими их берёт её айдишник, "
          "со своими словами отдельно и её движком; negative: поле PARALLEL, что оставил перенос, набор не читает "
          f"(получено {ss})")
    check(ss["add"] == esc(en["bvAddAlias"]) and ss["addOther"] is False,
          "«+ Добавить алиас» ведёт на /params; negative: у сборки, которую форма не держит, кнопки нет")

    print("другая рука, «Применить», «Отменить»:")
    check(got["sync"] == [True, ["CACHE_TYPE_K"], [], "empty", nothing,
                          True, ["kv-cache"], "changed", "→ --cache-type-k q8_0 --cache-type-v q8_0", False],
          "форма изменилась не вкладкой — вкладка перечитывает: поле — правка поля, а строка KV пуста, как была (поле значением не "
          "читается); значение — строка changed и её слова; negative: перемен нет — ничего не рисуется")
    ap = got["apply"]
    check(ap["results"] == [True, False] and ap["saves"] == 1, "«Применить» — один вызов save формы; negative: второе нажатие во время первого не сохраняет")
    check(ap["busyState"] == "busy", "пока сохраняется — подвал busy")
    check(ap["saved"] == "65536" and ap["base"] == "65536" and ap["values"] == ["parallel"]
          and ap["fields"] == {"THREADS": "8", "RUNNER": "llama-server"},
          "после — отправленные значения стали началом, поля ушли как есть; negative: значение, набранное во время сохранения, не "
          "применено")
    check(got["applyRefused"] == [False, ["parallel", "threads"], "dirty"], "negative: отказ — не применённое остаётся не применённым")
    check(got["applyValueRefused"] == [False, 0, f"The templates do not take the value of {names['top-p']}. Fix or clear it first."],
          "значение, которого шаблон не берёт, — «Применить» называет алиас до вопроса и ничего не сохраняет: контроллер отказал бы")
    check(got["discardGone"] == [False, ["parallel", "threads"]], "negative: сборки уже нет на доске — «Отменить» ничего не заполняет")
    d = got["discard"]
    check(d[0] is True and d[1] == [["fill", "c2"]] and d[2] == [] and d[3] == "", "форма снова заполнена сохранёнными настройками; подвал пуст")

    print("вопрос о правках, которые уйдут:")
    la = got["leaveAsk"]
    check(got["leaveNo"] is False and None not in la and la[0][0] == en["cwDirtyLeave"].replace("{cell}", "c2") and la[0][1] == {"danger": False}
          and la[1][0] == en["cwDirtyLeave"].replace("{cell}", "Hermes-4-70B"),
          "заполнить форму для другой сборки — только со слова оператора; сборка названа id или именем блока")
    check(got["openOtherNo"] == [False, "c2", 0, 1], "negative: отказался — ни заполнения, ни смены сборки")
    check(got["openOtherYes"] == [True, "c1", [["c1"]]], "согласился — форма заполнена для другой")
    check(got["reopen"] == [True, "c1"], "negative: форма уже держит сборку — второй раз не заполняется")
    check(got["openGone"] == [False, "c1", True], "negative: сборку, которой доска не показывает, форма не заполняет — вкладка держит прежнюю")

    print("звёзды и приём чужой формы:")
    st = got["stars"]
    check(st["held"] == [1, len(e1) - 1] and st["hook"] and st["order"] == ["response-length", "context"],
          "звёзды — по id алиаса, как на /params; отмеченный алиас стоит первым в своей группе")
    check(st["comment"] == [True, False], "комментарий оператора экранирован, под именем — его первая строка")
    check(st["viewer"] == [False, 1], "negative: зритель видит отмеченную звезду, но не кнопку")
    sc = got["starClick"]
    check(sc["now"] is True and sc["toggled"] == [["/api/param-favorites", {"id": "parallel", "starred": True}]]
          and sc["favs"] == ["response-length", "parallel"] and sc["foreign"] is None,
          "щелчок пишет одну звезду; negative: кнопка вне знакомой вкладки не пишет ничего")
    ad = got["adopt"]
    check(ad["adopted"] is True and ad["key"] == "c2" and ad["base"] == ["65536", "65536"] and ad["onlySet"] is False and ad["dirty"] == []
          and ad["pending"] is False,
          "форма, заполненная другой рукой (мастер сборки), правится здесь как есть — её слова и айдишник и есть начало")
    check(ad["editorHome"] == "cellEditorHome" and ad["oldHostEmpty"] == 0, "редактор из вкладки прежней сборки ушёл домой")
    check(ad["notHeld"] is False and ad["noKey"] is False and ad["keyAfter"] == "c2",
          "negative: сборку, которой форма не держит, и пустой ключ взять нельзя")
    check(got["adoptDirty"] == ["parallel"], "что набрано после — то и правки")
    check(got["adoptDraft"] == [True, ["c4"]], "принятая сборка на полях — черновик спрошен, как при заполнении здесь")
    rl = got["release"]
    check(rl == {"other": False, "mine": True, "key": "", "holds": False, "editorHome": "cellEditorHome", "again": False, "leave": True},
          "вкладка отпущена — редактор дома, правки ничьи; negative: чужую или уже отпущенную не отпускают")

    print("пояснения к значениям (#692):")
    nt = got["notes"]
    check(nt["kvCombo"] == [True, True, True, 4, 1, True],
          "список — комбо: поле только для чтения, listbox, 4 строки (не задано, f16, q8_0, q4_0), под выбранным f16 — его пояснение, у q8_0 пояснение в строке")
    check(nt["ctxCombo"] == [True, True, 2, True, True, True],
          "подсказки числа — комбо с вводом своего значения (поле не readonly), 2 строки и подпись «или введите своё»; окно сборки 32768 — под полем его пояснение; id поля прежний")
    check(nt["switchNote"] == [True, True], "под переключателем — пояснение выбранного значения («вкл — …»)")
    check(nt["plain"] == [True, True], "negative: алиас без пояснений — обычное поле, без комбо")
    print("обработчики:")
    check(got["onSelectInput"] == 2 and got["onSelect"] == [["8192", "f16"], ["8192", "q8_0"]],
          "поле ввода и список (поле комбо) пишут на input; negative: change ничего не пишет второй раз")
    check(got["onWord"] is False and got["onAdvice"] == "0.7",
          "сегмент переключателя несёт своё слово; «Взять» — совет своего алиаса")
    check(got["onPicker"] == [True, True] and got["onPick"] == [True, "E2"] and got["onCancel"] == [True, ""]
          and got["onTake"] == [True, [["pick", "E2", "vllm"]]],
          "кнопка айдишника открывает выбор; выбор другого движка — проба; «Отмена» и «Взять E2» — своими кнопками")
    check(got["foreign"] == [0, None, None, 0], "negative: контролы чужой вкладки не пишут в форму и не выбирают айдишник")
    check(got["onOnly"] == [False, False], "«только заданные» снимается")
    check(got["onAll"] == [True, False], "#650: «Показать все» под полями второй половины снимает «только заданные»")
    check(got["tabOther"] == [None, 0] and got["tabOtherId"] == [None, 0],
          "negative: узел «Настройки» другой сборки, пока здесь не применено поле или айдишник, — форма не заполняется")
    check(got["tabFree"] == [True, [["c2"]], "c2"], "узел «Настройки» сборки, чьи настройки правятся в блоке, — форма заполняется сразу")
    check(got["tabNoEditor"] == [None, None] and got["clickElse"] is None, "negative: узел без data-cell-edits, черновик и клик мимо — ничего")
    check(got["dialogOther"] == ["c2", False, [], False, False],
          "форма заполнена для третьей сборки другой рукой — правок вкладки больше нет; negative: терять нечего — не спрашивают")
    check(got["noEditors"] == ["undefined"] * 11,
          "двойники прежних вкладок удалены: ни групп диалога, ни своего поля, ни слоя смыслов с «+ добавить параметр» — "
          "одна правда о значении")

    print("айдишник с доски и сохранённый конфиг Qwen4 (#557):")
    check(got["numberOf"] == ["E5", "E1", "E1", "E2", "", "E1"],
          "айдишник с доски — пока его движок тот же; иначе первый айдишник движка сборки; у своей команды айдишника нет; "
          "negative: несуществующий не берётся")
    bl = got["buildList"]
    check(bl["build"] == ["STRATA_KV"],
          f"#557: вкладка держит конфиг сборки Qwen4 без словаря черновика и пустого резерва — сборка их не читает (получено {bl['build']})")
    check(bl["refused"] == ["STRATA_KV", "STRATA_VRAM_RESERVE_MIB"], f"#557: резерв, которому старт откажет, остаётся (получено {bl['refused']})")
    check(bl["pack"] == ["STRATA_DRAFT_VOCAB", "STRATA_KV", "STRATA_VRAM_RESERVE_MIB"],
          f"negative: у пакета Flash-Next — как было (получено {bl['pack']})")
    ar = got["arity"]
    check(len(ar) > 6 and all(n == 1 for k, n in ar if k == "holds") and all(n == 1 for k, n in ar if k == "fill"),
          "negative: форму спрашивают по одному ключу сборки — holds(ключ), fill(ключ): ни машины, ни порта, ни опций отдельно "
          f"(got {sorted(set(map(tuple, ar)))})")

    print()
    if _fail:
        print(f"js cell-settings FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print("js cell-settings OK: значения сборки по алиасам айдишника (не поля), черновик сборки на полях, совет модели, строка по "
          "источникам, выбор айдишника с пробой, вторая половина (один узел), «Применить», «Отменить», хранитель — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
