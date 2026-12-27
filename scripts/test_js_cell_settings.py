#!/usr/bin/env python3
"""The «Settings» step of a saved build (static/js/cell-settings.js, cell-settings-step.js, cell-lines.js), as a person has it on the page.

A build picks an engine ID, not an engine, and its settings are the aliases with a command on that ID (#650). It keeps their values by alias ID, and the
step edits those (#651): the form holds them (`valuesNow`, `putValues`), «Apply» saves them with the fields and the engine ID, and no field of an alias is
read or written here — a field a build on values still carries says nothing in its row. A build of an engine that starts from alias commands, still on its
fields, keeps none: the step asks the controller what its fields say as values (`GET /api/aliases/lines?cell=`), shows them with the reasons it stays, and
puts the build onto them at the person's word alone. Since #752 all of it stands as one table, a setting a row, over the launch command, and the service
fields — the one `#cellEditor` node, moved here by its press (`CellForm.mount`, #196) — in the table's place.

What a row, a field, a note, the table and the command look like is pinned by test_js_settings_step.py, for a saved build and for a new one alike. Here is
what the step makes of a saved build: what it reads of the board and of the form, what it asks of the controller, what its presses do, and how the step
stands whoever brought the person to it. The aliases are the controller's table (contract/build_values.json) with its four engine IDs, and IDs of this
test: E5, a second one of llama.cpp with five aliases; E6, of no engine; E7, of llama.cpp with no command at all; E8, of an engine that starts every
build by its fields. The page is a small one (_js_dom.mjs); the form, the board and the controller are this test's: what the controller is asked waits for
the test's answer.

Run: python3 scripts/test_js_cell_settings.py
"""
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _contract import Contract  # noqa: E402
from _css_rules import CssRules  # noqa: E402
from _js_pins import run as js_run  # noqa: E402

TABLE = Contract.table("build_values")
RUNNERS = {row["id"]: row for row in Contract.table("controller")["runners"]}
# The aliases of llama.cpp the test's second ID of it has a command for.
ON_E5 = ["context", "parallel", "flash-attention", "kv-cache", "threads"]
# The fields a build on values of a llama.cpp ID keeps beside its values, as the controller names them (`serviceFields`, ServiceFields::of), cut to the ones
# this test draws: the service fields stand alone in the second half of such a build.
SERVICE = ["MODEL_FILE", "EXTRA_ARGS", "API_KEY", "CORS_ORIGINS", "N_GPU_LAYERS", "DEVICE", "ALIAS", "ENV", "MEMORY_CEILING_GB"]


class Aliases:
    """The controller's table of aliases, read by the rules the page draws them by."""

    ORDER = {group["id"]: at for at, group in enumerate(TABLE["groups"])}
    NAMES = {alias["id"]: alias["name"] for alias in TABLE["aliases"]}
    LABELS = {group["id"]: group["label"] for group in TABLE["groups"]}
    # The first settings of «Главное», by their aliases in this table.
    MAIN = ["context", "parallel", "kv-cache", "temperature", "top-p", "top-k", "min-p"]

    @classmethod
    def on(cls, eid):
        """The aliases with a command on engine ID `eid`, in the order of the /params page: the groups in order, the places within."""
        rows = [alias for alias in TABLE["aliases"] if eid in alias["commands"]]
        return sorted(rows, key=lambda alias: (cls.ORDER.get(alias["group"], len(cls.ORDER)), alias.get("place") or 0))

    @classmethod
    def groups(cls, eid, out=()):
        """The groups under «Главное» on `eid`, each with the IDs of its rows; `out`: the IDs that stand elsewhere."""
        said = {}
        for alias in cls.on(eid):
            if alias["id"] not in out:
                said.setdefault(cls.LABELS[alias["group"]], []).append(alias["id"])
        return [[name, ids] for name, ids in said.items()]


class Editor:
    """The one editor node of the page (`#cellEditor`, static/index.html), which the step takes for the service fields (issue #195): a block left outside
    it does not come along."""

    BLOCKS = {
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
        'id="tr-cacheList"': "список кэша моделей",
        'id="tr-purgeCache"': "чистка кэша моделей",
        'id="tr-currentCmdline"': "текущая команда",
        'id="tr-previewCmdline"': "новая команда (превью)",
        'id="tr-asideVramBar"': "оценка памяти",
        "data-cws-more": "строка «ещё N полей»",
    }

    @classmethod
    def node(cls, markup):
        """The node whole, from its own div to its closing one by depth."""
        start = markup.find('<div id="cellEditor"')
        depth = 0
        for m in re.finditer(r"<div\b|</div>", markup[start:]) if start >= 0 else ():
            depth += 1 if m.group(0).startswith("<div") else -1
            if depth == 0:
                return markup[start:start + m.end()]
        return ""

    @classmethod
    def outside(cls, markup):
        """The blocks that are not in the node."""
        node = cls.node(markup)
        return [name for marker, name in cls.BLOCKS.items() if marker not in node]

    @staticmethod
    def copies(markup):
        """What the editor still has of the copies of a build's settings, which went whole (#772)."""
        return re.findall(r'id="(tr-backup\w*)"', markup)


class PanelFields(HTMLParser):
    """The fields of the runners' panels of the editor (static/index.html) that the second half can hide by name: each input of a panel with the field's
    name, and the `data-field` of the nearest element around it (itself included) — the rule of the tab hides a field by that word
    (`CellSettings.hideHtml`). A field of no such word stays in view whatever the rule says."""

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
    def of(cls, markup):
        parser = cls()
        parser.feed(markup)
        return parser.found


PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { readFileSync } from "node:fs";
import { setTimeout as later } from "node:timers";
import { pathToFileURL } from "node:url";
import { Page, seen } from "./_js_dom.mjs";
import { acts, bar, command as line, facts, groups, ids, read, says } from "./_js_settings_table.mjs";
const ROOT = process.env.JS_ROOT, j = (p) => import(pathToFileURL(ROOT + "/" + p).href);
const TABLE = __TABLE__, ON_E5 = __ON_E5__, SERVICE = __SERVICE__, LLAMA_ROLES = __LLAMA_ROLES__, SEAMLESS_ROLES = __SEAMLESS_ROLES__;

// The neighbours the tab asks, stubbed by the harness and answered here: the engines the caravan has, as `/api/state` gives them — the dictionary word of
// `labelKey`, a package's own name (`words.name`), a legacy row's label —, whether an engine takes the form's model (basalt does not, strata says why: the
// form's own rule, which the picker does not ask, #720), the library's model with its advice, and the board's row of a build.
const REGISTRY = [{ id: "llama-server", modelField: "MODEL_FILE", labelKey: "runnerLlama" }, { id: "vllm", labelKey: "runnerVllm" },
                  { id: "basalt", words: { name: { en: "Basalt" } } }, { id: "strata", label: "Strata" }];
const AVAILABLE = { basalt: { ok: false }, strata: { ok: false, reason: "needs a Strata pack" } };
const MODELS = new Map([["m/model.gguf", { path: "m/model.gguf", ggufMeta: { contextLength: 262144 }, advice: [["--temp", "0.7"], ["--top-p", "0.8"], ["--made-up", "1"]] }]]);
const STUBS = globalThis.__stubReturns = {};

const { CellSettings } = await j("cell-settings.js");
const { CellSettingsStep } = await j("cell-settings-step.js");
const { BuildEdit } = await j("build-edit.js");
const { CellLines } = await j("cell-lines.js");
const { AliasFavorites } = await j("alias-favorites.js");
const { ModelFitsReading } = await j("model-fits.js");
const { SavedRun } = await j("saved-run.js");
const { SettingsBar } = await j("settings-bar.js");
const { SettingsIdGrid } = await j("settings-id-grid.js");
const { SettingsRun } = await j("settings-run.js");
const { SETTINGS_FIT } = await j("settings-fit.js");
const { SETTINGS_HANDS } = await j("settings-hands.js");
const { ValueCombo } = await j("value-combo.js");
const { LastStop } = await j("last-stop.js");
const { CELL_DETAILS } = await j("cell-details-control.js");
const { CellNote, NOTE_DRAFTS } = await j("cell-note.js");
const { CellDetails } = await j("cell-details.js");
const { ServerDetail } = await j("server-detail.js");
const { LaunchKeys } = await j("launch-path.js");
const { NewCellDefaults } = await j("cell-defaults.js");
const { setLang } = await j("i18n.js");
const board = await j("state.js");

// The answer of GET /api/aliases: the controller's table and the IDs of this test. `version` is the rule of an ID, `resolvedVersion` the words of the version it
// resolves to — E2's resolves to none. The engines of the table start their builds from the commands of the aliases (`fromCommands`).
const llama = (number, more = {}) => ({ number, engine: "llama-server", name: "", version: { kind: "package" }, resolvedVersion: "v1.1.0", fromCommands: true, serviceFields: null, aliasFields: {}, ...more });
const ANSWER = {
  groups: TABLE.groups, roles: TABLE.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id })), unread: 0,
  aliases: [...TABLE.aliases.map((alias) => (ON_E5.includes(alias.id) ? { ...alias, commands: { ...alias.commands, E5: alias.commands.E1 } } : alias)),
            { id: "my-flag", name: "My flag", comment: "", group: TABLE.groups[0].id, place: 99, role: null, template: { type: "text" }, commands: { E6: { words: ["--my", "{v}"] } } }],
  engineIds: [...TABLE.engineIds.map((row) => ({ ...row, fromCommands: true, serviceFields: SERVICE, aliasFields: TABLE.aliasFields[row.number], reservedFlags: TABLE.reservedFlags[row.number],
                ...(row.number === "E1" ? { version: { kind: "package" }, resolvedVersion: "v1.1.0" } : {}), ...(row.number === "E2" ? { version: { kind: "package" } } : {}) })),
              llama("E5", { name: "probe", version: { kind: "exact" }, resolvedVersion: "b9000", serviceFields: SERVICE.filter((field) => field !== "CORS_ORIGINS"),
                            aliasFields: Object.fromEntries(ON_E5.map((id) => [id, TABLE.aliasFields.E1[id]])) }),
              { number: "E6", engine: "", name: "my flags", fromCommands: false, serviceFields: null, aliasFields: {} }],
};
const withId = (row, aliases = ANSWER.aliases) => ({ ...ANSWER, aliases, engineIds: [...ANSWER.engineIds, row] });

// The builds by their ids: their fields (`slotConfig`) and their values by alias ID (`slotValues`), as the board says them. c1 keeps seven values, one the
// template refuses (top-p 1.5 above its 1); its fields say the model, the place's threads and its own words — and a window of 4096 its move left there,
// which says nothing now. c2 keeps the threads; c3 none, so its window is the model's. c4 keeps no values: it starts by its fields.
const SAVED = {
  c1: { CTX_SIZE: "4096", EXTRA_ARGS: "--foo 1", MODEL_FILE: "m/model.gguf", PLACE_THREADS: "12", RUNNER: "llama-server" },
  c2: { THREADS: "8", RUNNER: "llama-server" },
  c3: { MODEL_FILE: "m/model.gguf", RUNNER: "llama-server" },
  c4: { THREADS: "8", TOP_P: "1.5", RUNNER: "llama-server" },
};
const VALUES = {
  c1: { context: "32768", parallel: "2", "flash-attention": true, "kv-cache": "f16", "all-experts-in-ram": false, "expert-layers-in-ram": "12", "top-p": "1.5" },
  c2: { threads: "8" }, c3: {}, c4: null,
};
const IDS = {};
const IDS_SAVED = { c1: "E1", c2: "E1", c3: null, c4: "E1" };

// The one editor of the page: groups of fields, one of a panel its runner put away, the runner's tabs and the note of the fields put away.
const field = (name) => `<label class="field" data-field="${name}"><input id="tr-${name}"></label>`;
const EDITOR = `<div id="cellEditor"><div class="cell-kind-row"></div><div class="advanced-group">${field("API_KEY")}${field("CORS_ORIGINS")}</div><div class="advanced-group">${field("CTX_SIZE")}</div>`
  + `<div class="advanced-group">${field("EXTRA_ARGS")}</div><div class="advanced-group">${field("MMAP")}</div><div hidden>${field("PKG_WORD")}</div>`
  + `<p data-cws-more hidden><span data-cws-more-words></span><button type="button" data-cell-settings-all></button></p></div>`;

class Catalog {
  constructor(data) { this.data = data; this.reads = []; this.kept = data; }
  read(fresh) { this.reads.push(!!fresh); return Promise.resolve(this.kept).then((data) => (this.data = data)); }
}

// A reader of the aliases, as build-values.js AliasCatalogReader: `data` is the answer once read; `reply` stands in for the next answer.
class AliasReader {
  constructor(answer, read) { this.answer = answer; this.data = read ? answer : null; this.reads = []; this.reply = null; }
  read(fresh) { this.reads.push(!!fresh); return (this.reply || Promise.resolve(this.answer)).then((data) => (this.data = data)); }
}

// The cell editor's form, as remote-cells.js CellForm answers. A build is held by its id alone; `asked` keeps how many words every question came with. The engine
// ID is the board's at a filling, and said while the runner is still that ID's; a pick moves the runner with it. The values are the board's at a filling, a
// copy; the tab puts them through the form's hand, heard by its listeners as an edit is. The form has no hand that writes a field for the tab: a tab that
// tried one would throw here.
class Form {
  constructor(saved, values, doc) {
    Object.assign(this, { saved, savedValues: values, doc, key: "", fields: {}, values: null, calls: [], asked: [], runnerId: "llama-server", eid: { number: "", runner: "" }, host: "cellEditorHome",
                          saves: true, duringSave: null, onWrite: null, held: null, unsaid: new Set(), listeners: { filled: [], saved: [], moved: [], answered: [] } });
  }
  holds(...a) { this.asked.push(["holds", a.length]); return !!this.key && this.key === String(a[0]); }
  fill(...a) {
    this.asked.push(["fill", a.length]);
    const key = String(a[0]);
    this.calls.push(["fill", key]);
    if (!(key in this.saved)) return false;
    Object.assign(this, { key, fields: { ...this.saved[key] }, values: this.savedValues[key] ? { ...this.savedValues[key] } : null, held: { hostId: "h1", ...this.held } });
    this.runnerId = this.fields.RUNNER || "llama-server";
    this.eid = { number: IDS[key] || "", runner: this.runnerId };
    this.emit("filled");
    return true;
  }
  read() { return { ...this.fields }; }
  readAs(runner) { return this.unsaid.has(runner) ? null : runner === this.runnerId ? this.read() : { ...this.read(), RUNNER: runner }; }
  valuesNow() { return this.values ? { ...this.values } : null; }
  putValues(next) { this.calls.push(["values", next ? { ...next } : null]); this.values = next ? { ...next } : null; this.onWrite?.(); return true; }
  set(name, word) { this.calls.push(["set", name, word]); this.fields[name] = word; this.onWrite?.(); return true; }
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
  mount(id) {
    const node = this.node ??= this.doc.getElementById("cellEditor"), host = this.doc.getElementById(id), left = this.host;
    this.calls.push(["mount", id]);
    if (!host) return false;
    if (node.parent !== host) host.appendChild(node);
    this.host = id;
    if (left !== id) this.emit("moved", id, left);
    return true;
  }
  hostId() { return this.host; }
  async save() {
    this.calls.push(["save"]);
    const sent = { config: this.read(), values: this.valuesNow(), engineId: this.engineId(), cacheModels: false };
    if (this.duringSave) await this.duringSave();
    if (!this.saves) return false;
    SettingsRun.saved(this.key, sent);
    this.saved[this.key] = sent.config;
    this.savedValues[this.key] = sent.values;
    this.emit("saved", sent, this.key);
    return true;
  }
  element() { return null; }
  on(kind, heard) { this.listeners[kind].push(heard); }
  emit(kind, ...said) { for (const heard of this.listeners[kind]) heard(...said); }
  of(kind) { return this.calls.filter(([name]) => name === kind); }
}

const NO_FITS = () => new ModelFitsReading({ get: async () => ({ ok: true, fits: {} }), post: async () => ({ ok: false, error: "not here" }) });
// A wait of the test's own: the page's timers do not hold the run (_js_globals.mjs).
const tick = () => new Promise((done) => later(done, 5));
/** The hands of the table hear one page at a time, as the browser has one. */
const letGo = () => Object.assign(SETTINGS_HANDS, { hosts: [], doc: null, due: null, lit: null, pressed: false, finger: false, thrown: false, touches: new Map() });

/** The step of one build on a page of its own, with the form, the board and the controller around it: what the controller is asked waits for the test's answer. */
class Desk {
  constructor({ saved = SAVED, values = VALUES, answer = ANSWER, read = true, sets = [], engines = [], admin = false, stars = null, fits = NO_FITS() } = {}) {
    Object.assign(this, { admin, yes: true, questions: [], lines: [], bases: [], drafts: [], shown: "", told: {}, run: {} });
    this.doc = new Page(`<div id="cellEditorHome">${EDITOR}</div><div class="launch-stage"><div data-step></div><div class="cw-foot" tabindex="-1" data-cell-window-foot="" data-running="" data-setting-foot></div></div><div id="toast"></div>`);
    this.form = new Form(structuredClone(saved), structuredClone(values), this.doc);
    this.catalog = new Catalog({ meanings: [], sets, engineCatalog: engines });
    this.catalog.favorites = stars;
    this.aliases = new AliasReader(answer, read);
    const waits = (kept, words) => (...said) => new Promise((resolve, reject) => kept.push({ ...Object.fromEntries(words.map((word, i) => [word, structuredClone(said[i])])), resolve, reject }));
    this.tab = new CellSettings({ catalog: this.catalog, aliases: this.aliases, admin: () => this.admin, fits, line: waits(this.lines, ["config", "hostId", "engineId", "values"]),
                                  basis: waits(this.bases, ["config", "engineId", "values"]), draft: waits(this.drafts, ["cellId"]) });
    this.tab.when = () => ({ lang: "en", now: Date.UTC(2026, 10, 20, 16, 0, 0), timeZone: "UTC" });
    STUBS["remote-cells.boardCell"] = (key) => this.row(key);
    globalThis.document = this.doc;
    letGo();
  }
  /** Build `key` on its step, taken by the form as the page does it. */
  static async at(key, given) { const desk = new Desk(given); desk.bind().show(key); await tick(); return desk; }

  bind() {
    this.tab.bind(this.doc, { form: this.form, confirm: (...said) => this.ask(...said), admin: () => this.admin, catalog: this.catalog, write: () => true });
    return this;
  }
  /** The window of a question: it takes the keyboard, and gives it back where it was (question-keys.js). */
  async ask(words, more = {}) {
    this.questions.push([words, more]);
    const { activeElement } = this.doc;
    this.doc.holds = null;
    activeElement.focus();
    return this.yes;
  }
  /** The board's row of a build; null for one the board does not have. */
  row(key) {
    const { saved, savedValues } = this.form;
    return key in saved ? { clientId: "h1", cellId: key, phase: "stopped", pid: null, slotConfig: saved[key], slotValues: savedValues[key], engineId: IDS[key] ?? null, ...this.run[key] } : null;
  }
  /** What the board tells the tab of a build: its row, and what the test says beside it. */
  tell(key, more = {}) {
    Object.assign(this.told[key] ??= {}, more);
    const row = this.row(key) || {};
    this.tab.tell(key, { engine: "llama-server", engineId: row.engineId, config: row.slotConfig, values: row.slotValues, ...this.told[key] });
  }
  /** The markup of the step of a build nobody put on the page. */
  idle(key, more) { this.tell(key, more); return new Page(this.tab.html(key)).body; }
  /** The board draws the page with the step of `key` in it, whole. */
  show(key = this.shown, more = {}) {
    this.shown = key;
    this.tell(key, more);
    const running = this.row(key)?.phase === "running", foot = this.doc.hit(".cw-foot"), keys = LaunchKeys.held(this.doc);
    this.doc.hit("[data-step]").innerHTML = this.tab.html(key);
    foot.dataset.cellWindowFoot = key;
    foot.dataset.running = running ? "1" : "";
    foot.innerHTML = this.tab.footHtml(key, { running });
    this.tab.mounted(this.doc);
    LaunchKeys.resume(this.doc, keys);
    return this;
  }
  /** The board is read, and the page not drawn: what is saved comes to the tab all the same. */
  read() {
    board.setTopology({ nodes: [{ id: "h1", servers: Object.keys(this.form.saved).map((key) => this.row(key)) }] });
    this.tab.followBoard(this.doc);
  }

  get room() { return this.doc.querySelector("[data-cell-settings-view]"); }
  get foot() { return this.doc.hit(".cw-foot"); }
  /** What the page told the person last, over everything. */
  get told_() { return seen(this.doc.hit("#toast")); }
  box(id) { const at = `[data-setting-row="${id}"]`; return this.doc.querySelector(`${at} .sf-box input`) || this.doc.querySelector(`${at} .vc-input`); }
  /** A person's typing in the field of a setting: the keyboard comes, and the field holds `word`. */
  type(id, word) { const box = this.box(id); box.focus(); box.value = word; this.doc.fire("input", { target: box }); return this; }
  /** The keyboard leaves the field it is in. */
  async away() { const box = this.doc.activeElement; this.doc.holds = null; this.doc.fire("focusout", { target: box, relatedTarget: null }); await tick(); await tick(); }
  press(selector) { const el = this.doc.hit(selector); el.focus(); this.doc.fire("click", { target: el }); return this; }
  word(id, word) { return this.press(`[data-cell-settings-value="${id}"][data-cell-settings-word="${word}"]`); }
  tab_(id) { return this.press(`[data-setting-tab="${id}"]`); }
  /** The last question the controller was asked for the command, answered. */
  async line(reply) { await tick(); this.lines.at(-1).resolve(reply); await tick(); return this; }
}

/** The step of a build with its details open, whose rows are the board's own (server-detail.js), and the page that hears its note typed and saved. */
class NoteDesk extends Desk {
  static ROUTE = "/api/topology/server-slot/note";
  static async at(notes) {
    const desk = new NoteDesk().bind();
    desk.doc.hit(".launch-stage").setAttribute("data-cell-details-live", "");
    for (const words of [NOTE_DRAFTS.typed, NOTE_DRAFTS.last]) words.clear();
    globalThis.__fetchCalls.length = 0;
    globalThis.__fetchReply = { [NoteDesk.ROUTE]: ({ body }) => ({ ok: true, ...JSON.parse(body) }) };
    CELL_DETAILS.bound = false;
    CELL_DETAILS.bind(desk.doc);
    desk.reads(notes);
    desk.show("c1");
    await tick();
    return desk.fold();
  }
  tell(key, more) { super.tell(key, { details: ServerDetail.rows(key), ...more }); }
  /** The board is read, and says these notes; the page is not drawn of it, as while a caret stands in a field of it. */
  reads(notes) {
    board.setTopology({ nodes: [{ id: "h1", servers: Object.keys(this.form.saved).map((key) => this.row(key)) }], cellNotes: notes });
    CELL_DETAILS.followNote(this.doc);
    return this;
  }
  fold() { return this.press('[data-setting-fold="details"]'); }
  get field() { return this.doc.querySelector(".nsd-note-input"); }
  writes(text) { this.doc.type(".nsd-note-input", text); return this; }
  get sent() { return globalThis.__fetchCalls.map(({ path, body }) => [path === NoteDesk.ROUTE, JSON.parse(body)]); }
  /** What the row of the note says: its name, whether it is coloured as a setting that was changed, the words in the field and what stands under it. */
  get note() {
    const row = this.room.querySelector('[data-in-place="note"]'), now = row?.querySelector("[data-saved-now]");
    return row && [seen(row.querySelector("dt")), row.classes.includes("is-changed"), this.field.value, now ? seen(now) : null];
  }
}

/** The rule of the second half: the fields it leaves in sight (null: all of them), and whether the runner's tabs are away. */
const hides = (at) => {
  const css = seen(at.querySelector("style"));
  const rule = css.split(",").find((one) => one.includes(":not("));
  return { only: rule ? [...rule.matchAll(/:not\(\[data-field="([^"]+)"\]\)/g)].map((m) => m[1]).sort() : null, whole: !rule || /^#\S+ \[data-field\]:not\(/.test(rule), tabs: css.includes(".cell-kind-row") };
};
/** The list of the engine IDs, open over the table: its tiles — an engine each, its state, what stands beside its name, its IDs —, its filters with their counts and the one that is on, its stars
 *  with what a press of each does, the IDs its search has put away, and one ID with its own words, its name for a screen reader and whether it is shut. */
const tiles = (at) => at.querySelectorAll(".engine-tile").map((one) => [one.dataset.tId, seen(one.querySelector(".engine-tile-name b")), one.dataset.tState, seen(one.querySelector(".engine-tile-said")), one.querySelectorAll("[data-cell-settings-pick]").map((id) => id.dataset.cellSettingsPick)]);
const order = (at) => at.querySelectorAll("[data-cell-settings-pick]").map((one) => one.dataset.cellSettingsPick);
const filters = (at) => at.querySelectorAll("[data-fit-filter]").map((one) => `${seen(one)}${one.getAttribute("aria-pressed") === "true" ? " (on)" : ""}`);
const marks = (at) => at.querySelectorAll("[data-fit-set]").map((one) => `${one.dataset.fitSet} ${one.dataset.fitTo}`);
const hiddenIds = (at) => at.querySelectorAll(".engine-version-box").filter((one) => one.hidden).map((one) => one.querySelector("[data-cell-settings-pick]").dataset.cellSettingsPick);
const idOf = (at, id) => { const one = at.hit(`[data-cell-settings-pick="${id}"]`); return { state: one.dataset.tState, words: seen(one), called: one.getAttribute("aria-label"), shut: one.disabled }; };
/** What taking the ID tried would change, as it is said before it is taken; null while none is tried. */
const trial = (at) => { const one = at.querySelector(".cws-trial"); return one && { state: one.dataset.tState, words: one.querySelectorAll(":is(p, li)").map(seen), presses: one.querySelectorAll("button").map(seen) }; };

const reset = () => {
  for (const key of Object.keys(IDS)) delete IDS[key];
  Object.assign(IDS, IDS_SAVED);
  Object.assign(STUBS, { "llama-edit.runnerRegistry": () => REGISTRY, "llama-edit.runnerAvailability": (runner) => AVAILABLE[runner.id] || { ok: true }, "llama-edit.usesLlamaConfig": (engine) => engine === "llama-server",
                         "form.modelsByPath": () => MODELS, "remote-cells.boardCell": () => null });
  board.setTopology(null);
  SavedRun.seen.clear(); SettingsRun.kept.clear(); SETTINGS_FIT.lists.clear();
  letGo();
  ValueCombo.state = { id: "", active: -1 };
  CellLines.WAIT = 0;
};
"""


def pin(name, expr, expected, message):
    return name, "", expr, json.dumps(expected, ensure_ascii=False), message


def flow(body):
    """A pin's body that waits for the page."""
    return f"await (async () => {{ {body} }})()"


def one(body):
    return f"(() => {{ {body} }})()"


def brief(alias_id):
    """The first sentence of an alias's comment: what a row has room for."""
    comment = next(alias["comment"] for alias in TABLE["aliases"] if alias["id"] == alias_id)
    return re.split(r"(?<=[.!?…])\s", comment, maxsplit=1)[0]


E1 = Aliases.on("E1")
FIRST = ["Main", Aliases.MAIN]
# The drawing of «Save as set» on the accepted pictures of #752: a pile. It is the same on both builds.
PILE = "M3 9H21V20H3ZM5 6H19M8 3H16"
# The settings of c1 that are said without being asked for all of them, by their groups: those with a value and those the launch takes from the place.
C1_SAID = [FIRST, ["Performance", ["flash-attention", "threads", "batch-threads"]], ["Placement", ["expert-layers-in-ram"]]]
SHUT = {"tone": "", "state": "", "press": ""}
# The row of a build's note: its name, whether it is coloured as changed, the words in its field and what is said under it.
NOTE_KEPT = ["Note on the assembly", False, "for the coder", None]
NOTE_TYPED = ["Note on the assembly — not saved yet", True, "for the coder, till Friday", None]

PINS = [
    # ── форма сборку не держит: значения словами ──
    pin("idle_rows", one('''const d = new Desk(), at = d.idle("c1"); return [at.firstElementChild.dataset.tState, groups(at), ["context", "parallel", "kv-cache", "temperature", "top-p", "top-k", "flash-attention", "threads", "expert-layers-in-ram"].map((id) => read(at, id))];'''),
        ["idle", C1_SAID, [
            ["32 768", brief("context"), "--ctx-size {v}", "set"], ["2", brief("parallel"), "--parallel {v}", "set"], ["f16", brief("kv-cache"), "--cache-type-k {v} --cache-type-v {v}", "set"],
            ["—", "model advice 0.7", "", "empty"], ["1.5", "Out of range: 0–1.", "", "refused"], ["—", brief("top-k"), "", "empty"],
            ["on", brief("flash-attention"), "--flash-attn on", "set"], ["12", "From the place. " + brief("threads"), "", "empty"], ["12", brief("expert-layers-in-ram"), "--n-cpu-moe {v}", "set"]]],
        "значения сборки словами: число, «вкл» переключателя, слово списка; отказанное слово стоит с причиной, незаданное — «—»; потоки — из места, так и сказано; negative: окно 32 768 из значений, а не "
        "4096, которое ход оставил в полях сборки"),
    pin("idle_no_controls", one('''const d = new Desk(), at = d.idle("c1"); return { controls: at.querySelectorAll(".sr-field input").length + at.querySelectorAll(".sr-field button").length + at.querySelectorAll(".sr-star button").length, facts: facts(at), pick: !!at.querySelector("[data-cell-settings-picker]"), says: says(at), acts: acts(at),
        host: [at.querySelector(".cws-engine").dataset.tState, at.querySelector(".cws-engine").dataset.t, at.querySelector(".cws-engine").children.length] };'''),
        {"controls": 0, "facts": ["Engine ID E1 · llama.cpp v1.1.0", f"Set 7 of {len(E1)}", "Model advice 2, 2 not taken"], "pick": False,
         "says": [{**SHUT, "words": "This assembly's settings are open for reading only. Edit here", "press": "Edit here"}], "acts": [], "host": ["idle", "cell-settings-fields-host", 0]},
        "ни одного контрола, пока писать некому: сказано, что настройки открыты для чтения, и дана кнопка «Править здесь»; факты сборки на месте; место редактора пусто"),
    pin("without_a_form", flow('''const d = new Desk(); d.tell("c1"); const { tab, doc } = d; return [tab.footHtml("c1"), await tab.open("c1", doc), await tab.fields("c1", doc), tab.saveAsSet("c1"), tab.pickId("E5", doc), tab.takeAdvice("temperature", doc), tab.setValue("context", "1", doc), tab.trust(doc), tab.take("c1", doc)];'''),
        ["", False, False, False, False, False, False, False, False], "negative: без формы нечем ни открыть, ни позвать поля, ни сохранить набор, ни выбрать айдишник, ни взять совет, ни записать значение"),
    pin("all_rows", one('''const d = new Desk(); d.tab.viewOf("c1").pick("all"); const at = d.idle("c1"), rows = at.querySelectorAll("[data-setting-row]"); return [groups(at), rows.length, Object.fromEntries(rows.map((row) => [row.dataset.settingRow, row.dataset.tState]).filter(([, state]) => state !== "empty"))];'''),
        [[FIRST, *Aliases.groups("E1", Aliases.MAIN)], len(E1),
         {"context": "set", "parallel": "set", "kv-cache": "set", "top-p": "refused", "flash-attention": "set", "expert-layers-in-ram": "set", "all-experts-in-ram": "set"}],
        f"«Все {len(E1)}» — все алиасы с командой на E1, каждый один раз: «Главное», потом группы и места страницы /params; у заголовка — имя группы и ничего больше; состояние строки — по значениям сборки"),
    pin("switched_off", one('''const d = new Desk(), at = d.idle("c1"), off = at.querySelector(".setting-group.is-off"); return [seen(off.querySelector(".setting-group-head")), off.querySelectorAll("[data-setting-show]").map(seen)];'''),
        ["Switched off 1", ["All experts in RAM"]], "«выкл» стоит именем в группе «Выключены»"),
    pin("unplaced", flow('''const said = (at) => { const one = at.querySelector(".is-missed"); return [seen(one), !!one.querySelector("a"), one.dataset.t]; }; const idle = said(new Desk().idle("c1")); const viewer = await Desk.at("c1"), admin = await Desk.at("c1", { admin: true }); return [idle, said(viewer.room), said(admin.room)];'''),
        [["--made-up 1 no alias on E1 has the flag --made-up.", False, "cell-settings-unplaced"], ["--made-up 1 no alias on E1 has the flag --made-up.", False, "cell-settings-unplaced"],
         ["--made-up 1 no alias on E1 has the flag --made-up. Add alias", True, "cell-settings-unplaced"]],
        "совет, для которого алиаса нет, назван с флагом, числом и причиной, а не пропал; завести алиас предлагают только администратору"),
    pin("half_of_service_fields", one('''return hides(new Desk().idle("c1"));'''), {"only": sorted(SERVICE), "whole": True, "tabs": True},
        "вторая половина показывает только служебные поля айдишника (serviceFields контроллера): ни полей алиасов, ни полей, которых старт сборки на значениях не читает; вкладок раннера нет"),

    # ── сборки других движков, на полях, без модели и без айдишника ──
    pin("on_fields_idle", one('''const d = new Desk(); d.tab.viewOf("c4").pick("all"); const at = d.idle("c4"), rows = at.querySelectorAll("[data-setting-row]"); return [[...new Set(rows.map((row) => row.dataset.tState))], read(at, "threads"), read(at, "top-p").slice(0, 1), facts(at), says(at), hides(at)];'''),
        [["unheld"], ["—", brief("threads"), "", "unheld"], ["—"], ["Engine ID E1 · llama.cpp v1.1.0", f"Set 0 of {len(E1)}"],
         [{"words": "This assembly starts by its fields: the caravan has not put it onto alias values. “Edit here” shows why and what its fields say. Edit here", "tone": "is-warn", "state": "", "press": "Edit here"}],
         {"only": sorted(SERVICE), "whole": True, "tabs": True}],
        "сборка движка, что стартует из значений, но ещё на полях: ни одна строка не держит значения, и сказано почему; negative: THREADS 8 и TOP_P 1.5 её полей не выданы за значения"),
    pin("engine_on_fields", one('''STUBS["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "seamless", roleFields: SEAMLESS_ROLES }];
        const aliases = ANSWER.aliases.map((alias) => (alias.id === "target-language" ? { ...alias, commands: { E8: { words: ["--tgt-lang", "{v}"] } } } : alias));
        const answer = { ...withId({ number: "E8", engine: "seamless", name: "speech", fromCommands: false, version: { kind: "package" }, resolvedVersion: "v1", aliasFields: {} }, aliases), roles: [{ id: "target-language", holder: "target-language" }] };
        const d = new Desk({ answer }), at = d.idle("c8", { engine: "seamless", engineId: "E8", config: { RUNNER: "seamless", TGT_LANG: "rus" }, values: null }), reading = d.tab.reading("c8");
        return [ids(at), read(at, "target-language").slice(0, 1), says(at).map(({ words, state }) => [words, state]), hides(at), [...CellSettings.owners(reading.catalog, reading.number, "seamless")], CellSettings.hides(reading, "SEAMLESS_TGT_LANG")];'''),
        [["target-language"], ["—"], [["This assembly's settings are open for reading only. Edit here", ""], ["seamless starts its assemblies by their fields: alias values do not make its line.", "engine"]],
         {"only": None, "whole": True, "tabs": True}, [["SEAMLESS_TGT_LANG", "target-language"]], False],
        "движок, что стартует по полям: строка без значения, и сказано, что значения алиасов его строку не делают; negative: перевести на значения не предлагают — некуда; вторая половина показывает все поля: "
        "другого места для настроек сборки нет"),
    pin("no_commands", flow('''const d = new Desk({ saved: { ...SAVED, c7: SAVED.c3 }, values: { ...VALUES, c7: {} }, answer: withId(llama("E7")), admin: true }); d.bind().show("c7", { engineId: "E7" }); d.form.eid = { number: "E7", runner: "llama-server" }; await tick(); d.form.eid = { number: "E7", runner: "llama-server" }; d.show();
        return [ids(d.room), seen(d.room.querySelector(".setting-nothing")), d.room.querySelectorAll(".is-missed").map((one) => seen(one.querySelector(".sr-name"))), facts(d.room), !!d.room.querySelector(".setting-tools"), line(d.room).state, acts(d.room), d.room.querySelectorAll(".setting-nothing > .ui-btn").map((one) => [seen(one), one.getAttribute("href")])];'''),
        [[], "The engine llama.cpp has no settings. One can be added on the /params page. Add alias", ["--temp", "--top-p", "--made-up"], ["Engine ID E7 · llama.cpp v1.1.0", "Set nothing to set"], False, "asking", ["Service fields"], [["Add alias", "/params"]]],
        "айдишник без единой команды: сказано словами и дано завести алиас — кнопкой в конце той же строки, поиска и вкладок нет, команда запуска на месте; советы модели названы, а не пропали вместе со строками; "
        "сверху одни «Служебные поля»: сохранять в набор нечего, а кнопка алиаса уже стоит в строке"),
    pin("own_command", flow('''const own = { RUNNER: "custom", COMMAND: "bash ~/run_tts.sh $PORT" }, d = new Desk({ saved: { ...SAVED, cc: own }, values: { ...VALUES, cc: null } }); const idle = d.idle("cc", { engine: "custom" }); const was = [ids(idle), facts(idle), seen(idle.querySelector(".setting-nothing")), !!idle.querySelector("style")];
        d.bind().show("cc"); await d.line({ ok: true, tokens: ["export PORT={{PORT}}", "bash", "~/run_tts.sh", "$PORT"], command: "export PORT={{PORT}}\\nexec bash ~/run_tts.sh $PORT", owners: [null, null, null, null] });
        return [was, acts(d.room), says(d.room), !!d.room.querySelector("[data-cell-settings-picker]"), !!d.room.querySelector("style"), d.drafts.length, seen(d.room.querySelector(".setting-command-words")), (d.press("[data-setting-command]"), seen(d.room.querySelector(".setting-command-words")))];'''),
        [[[], ["Engine ID —", "Set nothing to set"], "The engine custom has no engine ID: the values of the aliases cannot be shown.", False], ["Service fields"], [], False, False, 0,
         "… bash ~/run_tts.sh $PORT", "export PORT={{PORT}} bash ~/run_tts.sh $PORT"],
        "своя команда — без айдишника: это сказано словами, «Служебные поля» на месте, вкладки раннера не прячутся — это её путь к движку; её команда — слова контроллера: порт в ней — заглушка "
        "{{PORT}}, которую скаут заполнит при старте, а не номер"),
    pin("vllm", one('''const d = new Desk(); d.tab.viewOf("cv").pick("all"); const at = d.idle("cv", { engine: "vllm", engineId: "E2", config: { RUNNER: "vllm" }, values: { context: "8192", "gpu-memory": "0.9" } }); return [ids(at).sort(), read(at, "context").slice(0, 1), read(at, "gpu-memory").slice(0, 1), facts(at)];'''),
        [sorted(alias["id"] for alias in Aliases.on("E2")), ["8192"], ["0.9"], ["Engine ID E2 · vLLM", f"Set 2 of {len(Aliases.on('E2'))}"]],
        "vLLM на E2: строки его алиасов, окно и доля памяти — из значений сборки; версии у айдишника нет — о ней ни слова; советов нет: таблицы умолчаний советуют llama.cpp"),
    pin("first_id", one('''const d = new Desk(), at = d.idle("cr", { config: {}, values: {} }); return [facts(at), at.querySelectorAll("[data-setting-row]").length, [...new Set(at.querySelectorAll("[data-setting-row]").map((row) => row.dataset.tState))], at.querySelector('[data-setting-tab="all"]').getAttribute("aria-pressed")];'''),
        [["Engine ID E1 · llama.cpp v1.1.0", f"Set 0 of {len(E1)}"], len(E1), ["empty"], "true"],
        "сборка без модели и без айдишника на доске — на первом айдишнике своего движка; под «Главным» показать нечего — открыты «Все»"),
    pin("window_of_the_model", one('''const at = new Desk().idle("c3"); return [read(at, "context"), read(at, "threads")];'''),
        [["262 144", "From the model file. " + brief("context"), "", "empty"], ["—", brief("threads"), "", "empty"]],
        "окно не задано — стоит окно модели, и сказано, что оно из её файла; negative: без потоков места потоки не выдуманы"),
    pin("was_the_number_by_itself", flow('''const d = await Desk.at("c3"); d.type("context", "131072"); const typed = read(d.room, "context").slice(0, 2), foot = bar(d).words; d.type("context", ""); const back = read(d.room, "context").slice(0, 2); d.type("context", "0"); const none = read(d.room, "context").slice(0, 2);
        return [typed, foot, back, none];'''),
        [["131072", "was 262 144"], "Not applied: Context window.", ["(262 144)", "From the model file. " + brief("context")], ["0", "was 262 144"]],
        "окно никто не задавал, и его изменили: «было» называет число, с которым сборка стартует сейчас, — окно модели, а не «не задано»; стёрли — снова оно"),
    pin("threads_of_the_start", one('''const threads = (values, config) => read(new Desk().idle("c1", { config: { RUNNER: "llama-server", ...config }, values }), "threads"); return [threads({ threads: "8" }, { PLACE_THREADS: "16" }), threads({}, { PLACE_THREADS: "16", THREADS: "2" }), threads({}, { THREADS: "2" })];'''),
        [["8", brief("threads"), "--threads {v}", "set"], ["16", "From the place. " + brief("threads"), "", "empty"], ["—", brief("threads"), "", "empty"]],
        "#127: потоки процессора — те, с которыми сборка стартует: заданные (8) над потоками места (16), а не заданы — места; negative: старое поле сборки (2) за значение не выдано, и без "
        "места число не выдумано"),
    pin("number_of", one('''const d = new Desk(), number = (engine, engineId) => { d.tab.tell("n1", { engine, engineId, config: { RUNNER: engine } }); return d.tab.numberOf("n1"); }; return [number("llama-server", "E5"), number("llama-server", "E2"), number("llama-server", null), number("vllm", null), number("custom", null), number("llama-server", "E9")];'''),
        ["E5", "E1", "E1", "E2", "", "E1"], "айдишник с доски — пока его движок тот же; иначе первый айдишник движка сборки; у своей команды айдишника нет; negative: несуществующий не берётся"),
    pin("kept_config", one('''const file = (path) => JSON.parse(readFileSync(ROOT + "/../../" + path, "utf8")), registry = file("contract/controller.json").runners;
        STUBS["llama-edit.runnerRegistry"] = () => registry;
        const BUILD = file("scripts/fixtures/strata-qwen4-places.json").sets.compact.find((path) => path.endsWith(".strata")), PACK = file("contract/runner_lines.json").lines.find((one) => one.runner === "strata").config.MODEL_FILE;
        const kept = (model, reserve) => { const { tab } = new Desk(); tab.tell("c8", { engine: "strata", engineId: "E4", config: { RUNNER: "strata", MODEL_FILE: model, STRATA_KV: "int8", STRATA_DRAFT_VOCAB: "cyrillic", STRATA_VRAM_RESERVE_MIB: reserve } }); return Object.keys(tab.configOf("c8")).filter((name) => name.startsWith("STRATA_")).sort(); };
        return [kept(BUILD, "0"), kept(BUILD, "2048"), kept(PACK, "0")];'''),
        [["STRATA_KV"], ["STRATA_KV", "STRATA_VRAM_RESERVE_MIB"], ["STRATA_DRAFT_VOCAB", "STRATA_KV", "STRATA_VRAM_RESERVE_MIB"]],
        "#557: конфиг сборки Qwen4 читается без словаря черновика и пустого резерва — сборка их не читает; резерв, которому старт откажет, остаётся; negative: у пакета Flash-Next — как было"),

    # ── менять нельзя: сборка запускается, останавливается, удаляется, её настройки держит движок ──
    pin("shut", flow('''const d = await Desk.at("c1", { admin: true }); const look = () => [d.room.dataset.tState, says(d.room).map(({ words }) => words), acts(d.room), !!d.room.querySelector("[data-cell-settings-picker]"), !!d.room.querySelector(".setting-tools"), d.room.querySelectorAll(".sr-field input").length, read(d.room, "context").slice(0, 2)];
        d.type("context", "8192"); d.show("c1", { shut: "bvShutStart" }); const shut = look(), refused = d.tab.setValue("context", "1", d.doc); d.show("c1", { shut: "" }); return [shut, refused, look()[6], bar(d).words];'''),
        [["open", ["The assembly is starting. The settings cannot be changed now."], [], False, True, 0, ["8192", "was 32 768"]], False, ["8192", "was 32 768"], "Not applied: Context window. Top-p — Out of range: 0–1."],
        "сборка запускается: первой строкой — почему, значения словами, кнопок правки нет, поиск и вкладки остались; правка, которую не применили, видна и возвращается в поле, когда менять снова можно"),
    pin("shut_not_held", flow('''const d = new Desk(); d.bind().show("c1", { shut: "bvShutStop" }); await tick(); const closed = [d.room.dataset.tState, d.form.of("fill").length, says(d.room).map(({ words, press }) => [words, press]), await d.tab.take("c1", d.doc)];
        d.show("c4", { shut: "bvShutDelete" }); await tick(); return [closed, says(d.room).map(({ words, press }) => [words, press]), d.form.of("fill").length];'''),
        [["idle", 0, [["The assembly is stopping. The settings cannot be changed now.", ""]], False],
         [["The assembly is being deleted. The settings cannot be changed now.", ""], ["This assembly starts by its fields: it keeps no alias values.", ""]], 0],
        "менять нельзя с самого начала: форму никто не берёт, «Править здесь» не предлагают; у сборки на полях сказано и то, почему в таблице прочерки"),

    # ── алиасы не прочитаны ──
    pin("aliases_unread", flow('''const d = new Desk({ read: false }); d.aliases.reply = Promise.reject(new Error("no aliases")); d.aliases.reply.catch(() => {}); d.show("c1"); const asked = [facts(d.room), seen(d.room.querySelector(".setting-nothing"))]; await tick();
        const failed = [seen(d.room.querySelector(".setting-nothing")), ids(d.room), facts(d.room)]; d.bind(); d.aliases.reply = null; d.press("[data-cell-settings-retry]"); await tick(); return [asked, failed, d.aliases.reads, ids(d.room).length > 0];'''),
        [[["Engine ID E1"], "Reading the aliases…"], ["The aliases could not be read: the values of this assembly cannot be shown. Try again", [], ["Engine ID E1"]], [False, True], True],
        "алиасы читаются — так и сказано; не прочитаны — сказано, и дана попытка ещё раз, которая читает заново; negative: не пустой шаг, не «не задано» и не «Задано — 0»"),

    # ── набор, из которого запустили сборку (#205) ──
    pin("provenance", flow('''const SETS = [{ id: "cool", name: "Cool set", source: "owner", values: { context: 8192 } }, { id: "noname", name: "", source: "owner", values: { context: 4096 } }], TAKEN = Date.UTC(2026, 10, 20, 12, 0, 0) / 1000;
        const d = new Desk({ sets: SETS }); const set = (key, provenance) => { d.tab.viewOf(key).details = true; const at = d.idle(key, { provenance }), one = at.querySelector('[data-t="cell-settings-provenance"]'); return one ? [one.dataset.tState, seen(one)] : [seen(at.querySelector(".is-details")) ]; };
        const mark = { id: "cool", name: "Name at the taking", takenAt: TAKEN }, absent = set("c1", null), named = set("c2", mark), gone = set("c3", { id: "deleted", name: "Gone set", takenAt: TAKEN }); SETS[0].name = "Renamed set";
        const when = new LastStop({ state: "known", at: TAKEN }, d.tab.when()).written(true);
        return [absent, named[0], named[1] === `Set “Cool set”, taken: ${when}.`, gone, set("c2", mark)[1].includes("Renamed set"), set("c4", { id: "noname", name: "", takenAt: TAKEN })[1] === `Set “window 4k”, taken: ${when}.`, set("c5", { id: "cool", takenAt: "not a moment" })[1], set("c2", null)[0]];'''),
        [["absent", "the assembly does not remember which set its values came from"], "named", True, [""], True, True, "Set “Renamed set”, taken: time not known.", "absent"],
        "«Набор» в подробностях сборки: метки нет — так и сказано; набор назван живым именем и моментом взятия, переименование метку не ломает; без имени назван значениями; момент не прочитан — так и сказано; "
        "negative: набор удалён — о нём ни слова, имени из метки не верят"),
]
C1_VALUES = {"context": "32768", "parallel": "2", "flash-attention": True, "kv-cache": "f16", "all-experts-in-ram": False, "expert-layers-in-ram": "12", "top-p": "1.5"}
REFUSED = " Top-p — Out of range: 0–1."

PINS += [
    # ── шаг открыли: форма берёт сборку сама ──
    pin("bind_once", flow('''const d = new Desk(); d.bind(); const heard = () => [...d.doc.listeners].map(([kind, all]) => [kind, all.length]), once = heard(), form = Object.fromEntries(Object.entries(d.form.listeners).map(([kind, all]) => [kind, all.length])); d.bind(); return [JSON.stringify(heard()) === JSON.stringify(once), form, d.form.listeners.filled.length];'''),
        [True, {"filled": 1, "saved": 1, "moved": 1, "answered": 1}, 1], "шаг слышит форму («заполнена», «сохранена», «переехал», «ответили») и страницу один раз; negative: второй bind ничего не добавляет"),
    pin("dictionary_reads", flow('''const d = new Desk(); d.catalog.data = null; d.bind().show("c1"); d.show(); await tick(); const first = [...d.catalog.reads]; await d.tab.ensureDictionary(d.doc, true); return [first[0], first.length, d.catalog.reads.at(-1), !!d.catalog.data];'''),
        [False, 1, True, True], "наборы запуска читаются одним чтением, пока читаются; negative: свежие — перечитывает"),
    pin("taken_by_itself", flow('''const d = new Desk(); d.bind().show("c1"); const before = d.room.dataset.tState; await tick(); const opened = [d.room.dataset.tState, d.form.of("fill"), says(d.room), ids(d.room).length, d.drafts.length, bar(d).words]; d.show(); await tick(); return [before, opened, d.form.of("fill").length, d.form.asked.filter(([, words]) => words !== 1).length];'''),
        ["idle", ["open", [["fill", "c1"]], [], sum(len(rows) for _, rows in C1_SAID), 0, ""], 1, 0],
        "шаг встал на страницу — форма берёт его сборку, по одному ключу и один раз, сколько бы раз доска ни перерисовала; сборка на значениях черновика не спрашивает"),
    pin("one_look", flow('''const looks = []; const look = (d) => [groups(d.room), acts(d.room), facts(d.room), d.room.dataset.tState, says(d.room).length, d.room.querySelectorAll(".sr-field input").length];
        { const d = await Desk.at("c1"); looks.push(look(d)); } { const d = new Desk(); d.bind().show("c1"); d.show(); await tick(); looks.push(look(d)); } { const d = await Desk.at("c2"); d.show("c1"); await tick(); looks.push(look(d)); } { const d = new Desk(); d.bind().show("c1"); await d.tab.open("c1", d.doc); looks.push(look(d)); }
        return [new Set(looks.map((one) => JSON.stringify(one))).size, looks[0][0], looks[0][3]];'''),
        [1, C1_SAID, "open"], "шаг выглядит одинаково, как бы его ни открыли: первым на странице, перерисованным доской, после другой сборки и по нажатию — те же группы, действия и поля"),
    pin("not_over_edits", flow('''const d = await Desk.at("c1"); d.type("parallel", "9"); d.show("c2"); await tick(); const other = [d.tab.key, d.form.of("fill").length, d.questions.length, says(d.room)[0].press, d.room.querySelectorAll(".sr-field input").length]; d.yes = false; d.press("[data-cell-settings-open]"); await tick(); const no = [d.tab.key, d.questions.map(([words, more]) => [words, more])]; d.yes = true; d.press("[data-cell-settings-open]"); await tick();
        return [other, no, d.tab.key, d.form.of("fill"), says(d.room), d.room.dataset.tState];'''),
        [["c1", 1, 0, "Edit here", 0], ["c1", [["Settings of c1 edited in its window are not applied. Let them go?", {"danger": False}]]], "c2", [["fill", "c1"], ["fill", "c2"]], [], "open"],
        "правки другой сборки не применены: форма сама за эту не берётся и не спрашивает, а «Править здесь» спрашивает; отказ оставляет всё как было, согласие открывает шаг"),
    pin("gone_from_the_board", flow('''const d = await Desk.at("c1"); d.tell("c0ffee"); return [d.tab.take("c0ffee", d.doc), await d.tab.open("c0ffee", d.doc), d.tab.key, d.tab.holds("c1"), await d.tab.open("c1", d.doc), d.form.of("fill").length];'''),
        [False, False, "c1", True, True, 2], "negative: сборку, которой доска не показывает, форма не берёт, и прежняя остаётся открытой; открытую второй раз не заполняет"),

    # ── поля строк ──
    pin("controls", flow('''const d = await Desk.at("c1"); d.tab_("all"); const row = (id) => d.room.querySelector(`[data-setting-row="${id}"]`), pressed = (id) => row(id).querySelectorAll("[data-cell-settings-word]").map((one) => [one.dataset.cellSettingsWord, one.getAttribute("aria-pressed") === "true", seen(one)]);
        return { context: [d.box("context").value, d.box("context").getAttribute("inputmode"), d.box("context").id], topP: [d.box("top-p").value, d.box("top-p").getAttribute("aria-invalid"), read(d.room, "top-p")[1]], flash: pressed("flash-attention"), kv: pressed("kv-cache"), kvList: row("kv-cache").querySelectorAll('[role="option"]').map((one) => [one.dataset.vcValue, one.getAttribute("aria-selected") === "true"]),
          lora: read(d.room, "lora-adapter").slice(0, 1), advice: d.room.querySelectorAll("[data-cell-settings-advice]").map((one) => one.dataset.cellSettingsAdvice), stars: d.room.querySelectorAll("[data-cell-settings-star]").length, acts: acts(d.room), pick: d.room.querySelector("[data-cell-settings-picker]").dataset.tState }; '''),
        {"context": ["32 768", "decimal", "bv-context"], "topP": ["1.5", "true", "Out of range: 0–1."], "flash": [["1", True, "on"], ["0", False, "off"], ["", False, "—"]],
         "kv": [["f16", True, "f16"], ["q8_0", False, "q8_0"], ["q4_0", False, "q4_0"], ["", False, "—"]], "kvList": [["", False], ["f16", True], ["q8_0", False], ["q4_0", False]],
         "lora": ["(not set)"], "advice": ["temperature"], "stars": 0, "acts": ["Service fields"], "pick": "closed"},
        "число — в поле с цифровой клавиатурой; отказанное слово стоит в поле с причиной; переключатель — «вкл / выкл / —»; список — его слова; «взять» — у совета, который не взят; айдишник можно выбрать; "
        "negative: зрителю не дают ни звезды, ни набора, ни алиаса"),
    pin("value_notes", flow('''const noted = { "kv-cache": [{ value: "f16", note: "full precision" }, { value: "q8_0", note: "half the memory" }], context: [{ value: "8192", note: "enough for chat" }, { value: "32768", note: "a long document" }], "flash-attention": [{ value: "on", note: "needs a quantised V cache" }] };
        const d = await Desk.at("c1", { answer: { ...ANSWER, aliases: ANSWER.aliases.map((alias) => ({ ...alias, ...(noted[alias.id] ? { valueNotes: noted[alias.id] } : {}) })) } }); d.tab_("all");
        const tips = (id) => d.room.querySelector(`[data-setting-row="${id}"]`).querySelectorAll("[data-cell-settings-word]").map((one) => [seen(one), one.getAttribute("title")]);
        return [tips("kv-cache").slice(0, 3), tips("flash-attention")[0], d.box("context").getAttribute("title"), d.room.querySelector('[data-setting-row="context"]').querySelectorAll('[role="option"]').map(seen), d.box("context").hasAttribute("readonly"), !!d.room.querySelector('[data-setting-row="response-length"] [role="listbox"]')];'''),
        [[["f16", "full precision"], ["q8_0", "half the memory"], ["q4_0", None]], ["on", "needs a quantised V cache"], "32768 — a long document", ["8192 enough for chat", "32768 a long document"], False, False],
        "пояснения к значениям (#692) — в подсказке своей кнопки и поля и в строке списка; своё число по-прежнему можно напечатать; negative: у алиаса без пояснений — обычное поле"),

    # ── команда запуска ──
    pin("command", flow('''const d = await Desk.at("c1"); const asking = line(d.room); await d.line({ ok: true, tokens: ["/opt/llama/llama-server", "--model", "/models/m/model.gguf", "--slots", "--ctx-size", "32768", "--threads", "12", "--parallel", "2", "--foo", "1"],
          sources: ["service", "service", "service", "build", "alias", "alias", "alias", "alias", "alias", "alias", "own", "own"], aliases: ["", "", "", "", "context", "context", "threads", "threads", "parallel", "parallel", "", ""] });
        const asked = d.lines.map(({ config, hostId, engineId, values }) => [hostId, engineId, values, config.CTX_SIZE, config.LLAMA_MODELS_DIR === NewCellDefaults.REMOTE_MODELS_DIR]), folded = line(d.room), rows = ["context", "parallel", "threads", "flash-attention", "kv-cache"].map((id) => read(d.room, id)[2]);
        d.press("[data-setting-command]"); return [asking, asked, folded, rows, line(d.room), d.room.querySelector(".setting-command-legend").querySelectorAll("span").map(seen), seen(d.room.querySelector(".setting-command-row b"))];'''),
        [{"state": "asking", "words": [], "gap": "Building the line…"}, [["h1", "E1", {key: value for key, value in C1_VALUES.items() if key != "top-p"}, "4096", True]],
         {"state": "ready", "words": ["alias: --ctx-size 32768", "alias: --threads 12", "alias: --parallel 2", "own: --foo 1"], "gap": ""},
         ["--ctx-size 32768", "--parallel 2", "--threads 12", "writes nothing into the command", "writes nothing into the command"],
         {"state": "ready", "words": ["service: /opt/llama/llama-server --model /models/m/model.gguf", "build: --slots", "alias: --ctx-size 32768", "alias: --threads 12", "alias: --parallel 2", "own: --foo 1"], "gap": ""},
         ["service part", "assembly fields", "alias commands", "the assembly's own words"], "Launch command"],
        "команду спросили один раз: у машины сборки, с её айдишником, значениями и полями, и папка моделей — машины; значение, которого шаблон не берёт, в вопрос не вошло. Слова строки таблицы — те же, что в команде; "
        "значение, о котором команда молчит, так и названо. Раскрыта — каждое слово по источнику, который назвал контроллер, и легенда"),
    pin("command_of_a_change", flow('''const reply = (n) => ({ ok: true, tokens: ["llama-server", "--parallel", n], sources: ["service", "alias", "alias"], aliases: ["", "parallel", "parallel"] }), look = () => [line(d.room).state, d.room.querySelector(".setting-command").classes.includes("is-asking"), read(d.room, "parallel")[2]];
        const d = await Desk.at("c1"); await d.line(reply("2")); const was = look(); d.type("parallel", "3"); const typed = look(); await d.line(reply("3")); const now = look(); d.press("[data-cell-window-discard]"); await tick(); await d.line(reply("2"));
        d.form.savedValues.c1.parallel = "5"; d.read(); d.show(); const board = look(); await d.line(reply("5")); return [was, typed, now, board, look()];'''),
        [["ready", False, "--parallel 2"], ["asking", True, "--parallel 2"], ["ready", False, "--parallel 3"], ["asking", True, "--parallel 2"], ["ready", False, "--parallel 5"]],
        "правка сделана здесь или пришла с доски — прежние слова команды сразу стоят как прежние, пока новую собирают; negative: до ответа старую команду не выдают за новую"),
    pin("command_copied", flow('''const d = await Desk.at("c1"), took = []; Object.defineProperty(globalThis.navigator, "clipboard", { value: { writeText: async (words) => { took.push(words); } }, configurable: true });
        const copy = () => d.room.querySelector("[data-setting-copy]"), press = async () => { d.press("[data-setting-copy]"); await tick(); };
        await d.line({ ok: true, tokens: ["export PORT={{PORT}}", "llama-server", "--parallel", "2"], sources: ["service", "service", "alias", "alias"], aliases: ["", "", "parallel", "parallel"], command: "export PORT={{PORT}}\\nexec llama-server --parallel 2" });
        d.press("[data-setting-command]"); await press(); d.type("parallel", "3"); await press(); const asking = [took.length, copy().getAttribute("aria-disabled")];
        await d.line({ ok: true, tokens: ["llama-server", "--name", "a b"], sources: ["service", "own", "own"], aliases: ["", "", ""] }); await press(); return [took, asking, copy().getAttribute("aria-disabled")];'''),
        [["export PORT={{PORT}}\nexec llama-server --parallel 2", "llama-server --name 'a b'"], [1, "true"], None],
        "«Скопировать» кладёт в буфер команду контроллера — с её переносами строк, как она стартует, — а не слова, склеенные страницей; не дал он её целиком — слова, и слово с пробелом в кавычках; "
        "negative: пока новую команду собирают, прежнюю за неё не копируют"),
    pin("command_of_others", flow('''const d = new Desk(); d.bind().show("c1", { shut: "bvShutStart" }); await tick(); const closed = [d.lines.length, d.lines[0]?.values.context, "top-p" in d.lines[0].values]; d.show("c4", { shut: "bvShutStart" }); await tick(); return [closed, d.lines.length, d.lines[1].values, d.lines[1].config.THREADS];'''),
        [[1, "32768", True], 2, None, "8"], "команда есть и у сборки, которую сейчас нельзя менять, и у сборки на полях: её спрашивают такой, какой она сохранена"),
    pin("command_order", flow('''const d = await Desk.at("c1"); await tick(); const reply = (n) => ({ ok: true, tokens: ["llama-server", "--parallel", n], sources: ["service", "alias", "alias"], aliases: ["", "parallel", "parallel"] });
        d.type("parallel", "3"); await tick(); const first = d.lines.at(-1); d.type("parallel", "4"); await tick(); const second = d.lines.at(-1); second.resolve(reply("4")); await tick(); first.resolve(reply("3")); await tick(); const late = [first.values.parallel, second.values.parallel, line(d.room).words];
        const n = d.lines.length; d.type("parallel", "5"); d.type("parallel", "2"); const kept = line(d.room); await tick(); return [late, kept, read(d.room, "parallel")[2], d.lines.length - n, d.lines.at(-1).values.parallel];'''),
        [["3", "4", ["alias: --parallel 4"]], {"state": "asking", "words": ["alias: --parallel 4"], "gap": ""}, "--parallel 4", 1, "2"],
        "negative: ответ на старый вопрос пришёл после нового — его не показывают; пока спрашивают, прежние слова стоят и в команде, и в строке; две правки подряд — один вопрос, с последним значением"),
    pin("command_gaps", flow('''const d = await Desk.at("c1"), said = []; const next = async (n, reply) => { d.type("parallel", n); await d.line(reply); const one = line(d.room); said.push([one.state, one.gap, one.words.length, ids(d.room).length > 0]); };
        await next("3", { ok: false, error: "engine id E1 has no engine: reassign it on /engines" }); await next("4", { ok: true, tokens: [], command: "" }); await next("5", null); await next("6", { ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder", params: { role: "context" } });
        await setLang("ru"); d.tab.paint(d.doc); const ru = line(d.room).gap; await setLang("en"); return [said, ru];'''),
        [[["refused", "engine id E1 has no engine: reassign it on /engines", 0, True], ["none", "The line cannot be built now: pick a model and an engine.", 0, True], ["unavailable", "The controller did not return a command.", 0, True],
          ["refused", "No alias holds the role “Context window”. Give the role to an alias on /params.", 0, True]], "Нет алиаса с ролью «Окно контекста». Назначьте роль алиасу на странице /params."],
        "команды нет: на её месте — отказ контроллера, «выберите модель и движок» или что контроллер не ответил, а таблица работает; отказ с ключом — словами страницы на языке читателя; negative: прежние слова за новые не выдают"),
    pin("command_on_fields", flow('''STUBS["llama-edit.runnerRegistry"] = () => REGISTRY.map((row) => (row.id === "llama-server" ? { ...row, roleFields: LLAMA_ROLES } : row));
        const d = await Desk.at("c4"); await d.line({ ok: true, tokens: ["llama-server", "--ctx-size", "8192", "--temp", "0.7", "--threads", "8", "--foo", "1"], owners: [null, "CTX_SIZE", "CTX_SIZE", "TEMPERATURE", "TEMPERATURE", "THREADS", "THREADS", "EXTRA_ARGS", "EXTRA_ARGS"] }); d.press("[data-setting-command]"); return [d.lines.map((one) => one.values), line(d.room).words];'''),
        [[None], ["service: llama-server", "alias: --ctx-size 8192", "build: --temp 0.7", "alias: --threads 8", "own: --foo 1"]],
        "строка сборки на полях красит слово поля роли (окно, потоки) как слово алиаса, по строке реестра движка; negative: слово поля алиаса без роли (температура) — поле сборки"),
    pin("command_unnamed", flow('''const d = await Desk.at("c1"); await d.line({ ok: true, tokens: ["serve", "--ctx-size", "32768"], sources: ["service", "service", "service"] }); return [read(d.room, "context")[2], d.room.querySelector('[data-setting-row="context"] .sr-line').getAttribute("title"), line(d.room).words];'''),
        ["--ctx-size {v}", "This is the command's template, not the words of the launch: --ctx-size {v}", ["service: serve --ctx-size 32768"]],
        "контроллер не назвал, чьи слова в команде, — в строке стоит шаблон команды, и подсказка говорит, что это шаблон; negative: догадку за слова команды не выдают"),
]
def found(query, eid="E1"):
    """What the search has: the settings with every word of `query` in the name, the comment or the flags of the command, whatever the case, by the groups of /params."""
    said = {}
    for alias in Aliases.on(eid):
        command = alias["commands"][eid]
        texts = [alias["name"], alias["comment"], *command.get("words", []), *command.get("on", []), *command.get("off", []), *(word for place in (command.get("places") or {}).values() for word in place)]
        if all(word in " ".join(texts).lower() for word in query.lower().split()):
            said.setdefault(Aliases.LABELS[alias["group"]], []).append(alias["id"])
    return [[name, rows] for name, rows in said.items()]


PINS += [
    # ── поиск и вкладки ──
    pin("search", flow('''const d = await Desk.at("c1"); await tick(); const asked = d.lines.length, find = (words) => { d.doc.type("[data-setting-find]", words); return groups(d.room); }, first = find("t"), rows = d.room.querySelectorAll("[data-setting-row]");
        const said = ["--TEMP ", "ctx", "kv cache", "similarity", "32768"].map(find), nothing = seen(d.room.querySelector(".setting-nothing")), box = d.doc.activeElement;
        return [said, nothing, [box.value, box.dataset.settingFind !== undefined], rows.length === d.room.querySelectorAll("[data-setting-row]").length && rows.every((row, i) => row === d.room.querySelectorAll("[data-setting-row]")[i]), !!first.length,
                !!d.room.querySelector(".setting-group.is-off"), !!d.room.querySelector(".is-missed"), !!d.room.querySelector(".is-details"), (await tick(), d.lines.length - asked)];'''),
        [[[["Chat & reasoning", ["temperature"]]], found("ctx"), found("kv cache"), found("similarity"), []], "No setting matches “32768”.", ["32768", True], True, True, False, False, False, 0],
        "поиск смотрит имя, пояснение и флаги команды без учёта регистра, по всем настройкам и по группам /params; negative: значение 32768 строку не находит — сказано, что не нашлось; строки прячутся на месте — те же "
        "элементы, каретка в поиске; пока ищут, нет «Главного», «Выключенных», советов без настройки и подробностей; вопросов контроллеру поиск не задаёт"),
    pin("search_adds", flow('''const said = async (admin) => { const d = await Desk.at("c1", { admin }); d.doc.type("[data-setting-find]", "no such setting"); const at = d.room.querySelector(".setting-nothing"); return [seen(at), at.querySelector("a")?.getAttribute("href") ?? null]; }; return [await said(false), await said(true)];'''),
        [["No setting matches “no such setting”.", None], ["No setting matches “no such setting”. Add alias", "/params"]], "не нашлось — администратору предлагают завести алиас на /params; negative: зрителю — нет"),
    pin("tabs", flow('''const d = await Desk.at("c1"); const tabs = () => d.room.querySelectorAll("[data-setting-tab]").map((one) => [seen(one), one.getAttribute("aria-pressed") === "true"]), look = () => [tabs(), ids(d.room).length, d.doc.hit("[data-setting-find]").value];
        const first = look(); d.tab_("all"); const all = look(); d.doc.type("[data-setting-find]", "--temp"); const searched = look(); d.tab_("set"); const set = look(); d.doc.type("[data-setting-find]", "--temp"); d.doc.type("[data-setting-find]", ""); return [first, all, searched, set, look()];'''),
        [[[["Set", True], [f"All {len(E1)}", False]], 11, ""], [[["Set", False], [f"All {len(E1)}", True]], len(E1), ""], [[["Set", False], [f"All {len(E1)}", True]], 1, "--temp"], [[["Set", True], [f"All {len(E1)}", False]], 11, ""],
         [[["Set", True], [f"All {len(E1)}", False]], 11, ""]],
        "«Заданные» и «Все N» вместо галочки; поиск идёт по всем; нажатие «Заданные» очищает поиск; стёртое слово поиска возвращает вкладку, на которой человек был"),
    pin("search_of_its_own", flow('''const d = await Desk.at("c1"); d.doc.type("[data-setting-find]", "--temp"); d.show("c2"); await tick(); const other = [d.doc.hit("[data-setting-find]").value, ids(d.room)]; d.show("c1"); await tick(); return [other, d.doc.hit("[data-setting-find]").value];'''),
        [["", [*Aliases.MAIN, "threads"]], ""], "слово поиска — своей сборки: другая открывается целой; открытая заново — тоже"),
    pin("tab_stays", flow('''const d = await Desk.at("c1"); await d.line({ ok: true, tokens: ["llama-server"], sources: ["service"], aliases: [""] }); d.tab_("all"); d.press("[data-setting-command]"); d.show(); const drawn = [d.room.querySelector('[data-setting-tab="all"]').getAttribute("aria-pressed"), d.tab.viewOf("c1").command]; d.show("c2"); await tick(); d.show("c1"); await tick();
        return [drawn, d.room.querySelector('[data-setting-tab="all"]').getAttribute("aria-pressed")];'''),
        [["true", True], "true"], "вкладку, которую человек выбрал, и раскрытую команду не меняют ни перерисовка доски, ни другая сборка между делом"),
    pin("under_the_hand", flow('''const d = await Desk.at("c1"), said = []; const look = (id) => ids(d.room).includes(id);
        d.type("expert-layers-in-ram", ""); said.push(look("expert-layers-in-ram")); await d.away(); said.push(look("expert-layers-in-ram")); d.form.duringSave = null; await d.tab.apply(d.doc);
        return [said, d.told_];'''),
        [[True, True], "The templates do not take the value of Top-p. Fix or clear it first."], "значение стёрто — строка стоит под кареткой и потом, пока правка не применена; отказанное слово сборки «Применить» не пускает"),
    pin("gone_when_applied", flow('''const d = await Desk.at("c2"); const look = () => ids(d.room).includes("threads"); d.type("threads", ""); const typed = look(); await d.away(); const left = look(), ok = await d.tab.apply(d.doc); await tick(); const applied = look();
        d.tab_("all"); d.type("polling", "-"); d.tab_("set"); const wrong = [ids(d.room).includes("polling"), read(d.room, "polling")[1]]; d.type("polling", ""); await d.away(); return [typed, left, ok, applied, wrong, ids(d.room).includes("polling")];'''),
        [True, True, True, False, [True, "Not a number."], False],
        "стёртое и применённое уходит из «Заданных»; слово, которого никто не берёт, остаётся среди заданных с причиной, пока его не исправят или не сотрут"),

    # ── вторая половина: служебные поля ──
    pin("service_fields", flow('''const d = await Desk.at("c1"); await d.line({ ok: true, tokens: ["llama-server"], sources: ["service"], aliases: [""] }); d.press("[data-cell-settings-fields]"); await tick();
        const fields = () => Object.fromEntries(d.room.querySelectorAll(".field[data-field]").map((one) => [one.dataset.field, !one.classes.includes("cws-off")])), groupsOff = () => d.room.querySelectorAll(".advanced-group").map((one) => one.classes.includes("cws-off")), more = () => { const at = d.room.querySelector("[data-cws-more]"); return [at.hidden, seen(at.querySelector("[data-cws-more-words]"))]; };
        const first = [d.room.dataset.cwsHalf, fields(), groupsOff(), more()], look = [says(d.room).length, seen(d.room.querySelector(".setting-back")), acts(d.room), !!d.room.querySelector(".setting-tools"), d.room.querySelectorAll("[data-setting-row]").length, line(d.room).state];
        d.press("[data-cell-settings-all]"); const all = [fields(), more()]; d.admin = true; d.tab.paint(d.doc); return [first, look, ...all, acts(d.room)];'''),
        [["fields", {"API_KEY": False, "CORS_ORIGINS": False, "CTX_SIZE": True, "EXTRA_ARGS": True, "MMAP": False, "PKG_WORD": False}, [True, True, False, True], [False, "2 more fields are empty."]],
         [0, f"Back to the settings ({len(E1)}) Service fields and assembly fields", [], False, 0, "ready"],
         {"API_KEY": True, "CORS_ORIGINS": True, "CTX_SIZE": True, "EXTRA_ARGS": True, "MMAP": True, "PKG_WORD": True}, [True, "0 more fields are empty."], ["Save as set", "Add alias"]],
        "служебные поля стоят на месте таблицы: пустые убраны и сосчитаны (поле скрытой панели и поле, которого сборка на значениях не читает, в счёт не идут), «Показать все» возвращает их; свои слова не убирают никогда; "
        "группа, где не осталось полей, уходит; команда запуска на месте, поиска и вкладок нет, путь назад — первой строкой; сверху у администратора остаются «Сохранить как набор» и «Добавить алиас»: они о настройках, а не о таблице"),
    pin("service_fields_kept", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-fields]"); await tick(); const off = (name) => d.room.querySelector(`[data-field="${name}"]`).classes.includes("cws-off"), box = d.doc.getElementById("tr-API_KEY");
        d.press("[data-cell-settings-all]"); box.focus(); d.tab.allFields = false; d.tab.applyFilter(d.doc); const caret = [off("API_KEY"), off("CORS_ORIGINS")]; d.form.fields.CORS_ORIGINS = "*"; d.form.fields.EXTRA_ARGS = ""; d.tab.sync(d.doc); return [caret, off("CORS_ORIGINS"), off("EXTRA_ARGS"), bar(d).words];'''),
        [[False, True], False, False, "Not applied: CORS_ORIGINS, EXTRA_ARGS. Top-p — Out of range: 0–1."], "поле под кареткой, изменённое поле и свои слова сборки не прячутся; нижняя строка называет их своими именами"),
    pin("service_fields_of_fields", flow('''const d = await Desk.at("c4"); d.press("[data-cell-settings-fields]"); await tick(); const at = d.room.querySelector("[data-cws-more]"); return [hides(d.room).only.includes("CTX_SIZE"), at.hidden, seen(at.querySelector("[data-cws-more-words]"))];'''),
        [False, False, "2 more fields are empty."], "сборке на полях вторая половина показывает те же служебные поля: поля её алиасов туда не входят"),

    # ── значение ──
    pin("written_once", flow('''const d = await Desk.at("c1"); let writes = 0; d.form.onWrite = () => { writes += 1; d.tab.sync(d.doc); }; const asked = d.lines.length; d.type("context", "8192"); const box = d.box("context"), look = [d.form.of("values").map(([, values]) => values.context), d.form.of("set").length, writes, read(d.room, "context"), d.room.querySelector('[data-setting-row="context"]').classes.includes("is-changed"), d.doc.activeElement === box, box.value, bar(d), line(d.room).state];
        d.type("context", "32768"); return [look, d.form.of("values").length, read(d.room, "context")[3], bar(d).words, d.tab.pending()];'''),
        [[["8192"], 0, 1, ["8192", "was 32 768", "--ctx-size {v}", "changed"], True, True, "8192", {"words": "Not applied: Context window. Top-p — Out of range: 0–1.", "presses": ["Discard", "Apply (shut)"]}, "asking"], 2, "set", "", False],
        "значение пишется один раз и в значения сборки, ни одно поле не тронуто; строка жёлтая, «было 32 768», нижняя строка называет настройку; клавиатура остаётся в поле; вернули прежнее — правок нет, и нижней строки нет"),
    pin("bar_never_over", flow('''const d = await Desk.at("c1"), seenIn = () => d.doc.brought.length; d.type("context", "8192"); const typed = seenIn(), box = d.box("context"); d.press2 = (el) => d.doc.fire("click", { target: el }); d.press2(box); const same = seenIn(); d.press2(d.room.querySelector(".sr-name")); const elsewhere = seenIn();
        d.type("context", "32768"); const back = seenIn(); d.press2(box); return [typed > 0, same - typed, elsewhere - same, seenIn() - back, d.doc.brought.every((one) => one === box || one.el === box)];'''),
        [True, 1, 0, 0, True], "#652: появившаяся строка с «Применить» не ложится на поле, в которое печатают; нажатие на само поле показывает его целиком; negative: нажатие в другом месте ничего не двигает, и без строки двигать нечего"),
    pin("space_typed", flow('''const d = await Desk.at("c1"); d.tab_("all"); d.type("chat-template", "chatml "); const typed = [d.box("chat-template").value, d.form.values["chat-template"]]; d.form.values = { ...d.form.values, "chat-template": "llama3" }; d.tab.sync(d.doc); return [typed, d.box("chat-template").value];'''),
        [["chatml ", "chatml"], "llama3"], "пробел перед следующим словом не теряется под кареткой, а в значение не идёт; negative: значение, что пришло другой рукой, рисуется как есть"),
    pin("on_the_way", flow('''const d = await Desk.at("c1"); d.tab_("all"); const look = () => [...read(d.room, "response-length"), d.box("response-length").value]; d.type("response-length", "-"); const minus = look(); d.type("response-length", "-1"); const number = look(); d.type("response-length", ""); return [minus, number, read(d.room, "response-length")[3], d.tab.pending()];'''),
        [["-", "Not a number.", "", "refused", "-"], ["-1", "was not set", "--predict {v}", "changed", "-1"], "empty", False], "«-» по дороге к «-1» остаётся в поле и названо, чего не хватает; потом — число; стёрто — правок нет"),
    pin("words_of_controls", flow('''const d = await Desk.at("c1"); d.tab_("all"); d.word("flash-attention", "0").word("kv-cache", "q8_0").word("prompt-cache", "1"); const now = d.form.valuesNow(), look = ["flash-attention", "kv-cache", "prompt-cache"].map((id) => [now[id], ...read(d.room, id).slice(0, 2)]), names = bar(d).words;
        d.word("flash-attention", "").word("prompt-cache", ""); const none = ["flash-attention", "prompt-cache"].map((id) => [Object.hasOwn(d.form.valuesNow(), id), ...read(d.room, id).slice(0, 2)]); d.word("flash-attention", "1").word("kv-cache", "f16"); return [look, names, none, d.tab.pending(), d.form.of("set").length];'''),
        [[[False, "off", "was on"], ["q8_0", "q8_0", "was f16"], [True, "on", "was not set"]], "Not applied: KV cache type, Flash attention, Prompt cache. Top-p — Out of range: 0–1.",
         [[False, "—", "was on"], [False, "—", brief("prompt-cache")]], False, 0],
        "переключатель пишет «да» или «нет», список — своё слово, «—» убирает значение сразу и без вопроса; ни одно поле сборки не тронуто"),
    pin("list_opened", flow('''const d = await Desk.at("c1"); d.tab_("all"); d.press('[data-setting-row="load-mode"] [data-vc-toggle]'); const open = d.room.querySelector('[data-setting-row="load-mode"] [role="listbox"]'); d.doc.fire("click", { target: d.doc.hit('[data-setting-row="load-mode"] [data-vc-value="mlock"]') }); return [!!open, d.form.valuesNow()["load-mode"], read(d.room, "load-mode").slice(0, 2)];'''),
        [True, "mlock", ["mlock", "was not set"]], "значение берут и из раскрытого списка"),
    pin("lora", flow('''const d = await Desk.at("c1"); d.tab_("all"); d.type("lora-adapter", "a.gguf"); return [d.form.valuesNow()["lora-adapter"], read(d.room, "lora-adapter")];'''),
        ["a.gguf", ["a.gguf", "was not set", "--lora {v}", "changed"]], "алиас, которого ни одно поле сборки не хранит (LoRA), — значение, как любое другое"),
    pin("advice_taken", flow('''const d = await Desk.at("c1"); d.press('[data-cell-settings-advice="temperature"]'); const took = [d.form.valuesNow().temperature, read(d.room, "temperature").slice(0, 2), facts(d.room).at(-1), bar(d).words]; await d.line({ ok: true, tokens: ["llama-server", "--temp", "0.7"], sources: ["service", "alias", "alias"], aliases: ["", "temperature", "temperature"] });
        const said = read(d.room, "temperature")[2], none = [d.tab.takeAdvice("context", d.doc), d.tab.takeAdvice("no-such", d.doc)]; d.form.saves = true; d.type("top-p", "0.8"); const all = facts(d.room).at(-1); await d.tab.apply(d.doc); await tick(); return [took, said, none, all, read(d.room, "temperature").slice(0, 2)];'''),
        [["0.7", ["0.7", "was not set"], "Model advice 2, 1 not taken", "Not applied: Temperature. Top-p — Out of range: 0–1."], "--temp 0.7", [False, False], "Model advice 2, all taken", ["0.7", "Model advice. " + brief("temperature")]],
        "«взять» пишет совет значением в правку, а не в сборку; команда его говорит; взяты все — факт так и говорит; применили — пояснение начинается словами «Совет модели.»; negative: у настройки без совета брать нечего"),
    pin("keyboard_after_advice", flow('''const d = await Desk.at("c1"); d.press('[data-cell-settings-advice="temperature"]'); const at = d.doc.activeElement; return [at === d.doc.body, at.closest?.("[data-setting-row]")?.dataset.settingRow ?? null];'''),
        [False, "temperature"], "кнопка «взять» ушла — клавиатура осталась в своей строке, а не на странице"),
]
# What of the step the keyboard may stand on, each by its selector: a drawing of the page whole gives the keyboard back to the same one.
KEYS = ["[data-cell-settings-picker]", "[data-setting-find]", '[data-setting-tab="all"]', "[data-cell-settings-save-set]", 'a[href="/params"]', "[data-cell-settings-fields]",
        '[data-cell-settings-star="parallel"]', "#bv-context", '[data-setting-row="context"] [data-setting-slide]', '[data-setting-row="context"] [data-setting-clear]', '[data-setting-row="parallel"] [data-setting-nudge="1"]',
        '[data-setting-row="parallel"] [data-setting-nudge="-1"]', '[data-setting-row="flash-attention"] [data-cell-settings-word="0"]', '[data-cell-settings-advice="temperature"]', '[data-setting-fold="offs"]',
        '[data-setting-show="all-experts-in-ram"]', "[data-setting-command]", "[data-setting-copy]", "[data-setting-line]", "[data-cell-window-discard]"]

PINS += [
    # ── клавиатура через перерисовку ──
    pin("keyboard_kept", flow('''const d = await Desk.at("c1", { admin: true, stars: new AliasFavorites(async () => ({})) }); d.type("parallel", "3"); await d.line({ ok: true, tokens: ["llama-server", "--parallel", "3"], sources: ["service", "alias", "alias"], aliases: ["", "parallel", "parallel"] }); d.press("[data-setting-command]");
        const keys = ''' + json.dumps(KEYS) + '''; return keys.filter((one) => { const el = d.doc.hit(one); el.focus(); if (el.disabled) return true; d.show(); return !d.doc.activeElement.matches(one) || d.doc.activeElement === el; });'''),
        [], "страница нарисована доской заново — клавиатура на том же самом: поле, ползунок, «−» и «+», «×», вкладка, звезда, «взять», имя выключенного, команда и её кнопки, «Отменить»; каждый контрол найден по своему имени"),
    pin("keyboard_caret", flow('''const d = await Desk.at("c1"); d.type("context", "81920"); d.box("context").setSelectionRange(2, 2); d.show(); const box = d.box("context"); return [d.doc.activeElement === box, box.value, box.selectionStart];'''),
        [True, "81920", 2], "в поле «Главного» каретка стоит где стояла, и пробелов в числе под ней нет"),
    pin("keyboard_near", flow('''const d = await Desk.at("c1", { admin: true }); const at = () => { const el = d.doc.activeElement; return el === d.doc.body ? "page" : el.closest("[data-setting-row]")?.dataset.settingRow ?? Object.keys(el.dataset)[0]; };
        d.press('[data-setting-row="context"] [data-setting-clear]'); const cleared = at(); d.box("context").blur?.(); d.press('[data-cell-settings-advice="temperature"]'); const taken = [at(), d.doc.activeElement === d.box("temperature")]; return [cleared, taken];'''),
        ["context", ["temperature", True]], "нажатие убрало свою же кнопку («×», «взять») — клавиатура в поле той же строки"),
    pin("keyboard_of_the_step", flow('''const d = await Desk.at("c1"); d.type("parallel", "9"); d.show("c2"); d.yes = false; d.press("[data-cell-settings-open]"); await tick(); await tick(); const no = d.doc.activeElement.matches("[data-cell-settings-open]"); d.yes = true; d.press("[data-cell-settings-open]"); await tick(); await tick(); const el = d.doc.activeElement; return [no, el === d.doc.body, !!el.closest?.("[data-setting-room]"), d.tab.key];'''),
        [True, False, True, "c2"], "окно вопроса «Править здесь» никому не отдаёт клавиатуру: после отказа она снова на этой кнопке, а после согласия, когда кнопка уходит вместе со своей строкой, — на шаге, а не вверху страницы"),
    pin("keyboard_of_a_star", flow('''const d = new Desk({ admin: true }); const stars = new AliasFavorites(async (path, { id, starred }) => ({ paramFavorites: starred ? [...stars.ids, id] : stars.ids.filter((one) => one !== id) })); d.catalog.favorites = stars; d.bind().show("c1"); await tick(); d.tab_("all");
        d.press('[data-cell-settings-star="batch"]'); await tick(); const el = d.doc.activeElement, up = [ids(d.room).slice(0, 9), el.dataset.cellSettingsStar, el.getAttribute("aria-pressed"), el.closest(".setting-group").dataset.settingPlace]; d.press('[data-cell-settings-star="batch"]'); await tick();
        const back = d.doc.activeElement; return [up, ids(d.room).slice(0, 8), back.dataset.cellSettingsStar, back.closest(".setting-group").dataset.settingPlace !== "main"];'''),
        [[[*Aliases.MAIN, "batch", "parallel"][:8] + [Aliases.groups("E1", [*Aliases.MAIN, "batch"])[0][1][0]], "batch", "true", "main"], [*Aliases.MAIN, Aliases.groups("E1", Aliases.MAIN)[0][1][0]], "batch", True],
        "звезда переносит строку в «Главное», вторая возвращает; клавиатура остаётся на звезде этой строки там, где строка теперь стоит"),
]
N_ON = {eid: len(Aliases.on(eid)) for eid in ("E1", "E2", "E3", "E4")}
OF_C1 = {"context": "32768", "parallel": "2", "flash-attention": True, "kv-cache": "f16", "all-experts-in-ram": False, "expert-layers-in-ram": "12"}
NAME = Aliases.NAMES
# The values of c1 an engine ID takes and has no command for, in the order of /params, each as the trial says it.
LOST = {"all-experts-in-ram": "off", "expert-layers-in-ram": "12", "flash-attention": "on"}


def lost(eid, commands):
    return [f"{alias['name']} — {LOST[alias['id']]}" for alias in Aliases.on("E1") if alias["id"] in OF_C1 and alias["id"] not in commands]


OFF_E2 = lost("E2", {alias["id"] for alias in Aliases.on("E2")})
TRIED_E5 = {"state": "values", "presses": ["Take E5", "Cancel"], "words": [
    "If you take E5 · trial", "The line will be built by the commands of E5. The assembly's values stay with their aliases.",
    "2 set aliases have no command on E5. Their values stay in the assembly but leave the line:", *lost("E5", ON_E5), "E5 does not take 1 value: Top-p (1.5). “Take E5” leaves it out of the assembly.",
    "Model advice not written: --temp 0.7 — no alias on E5 has the flag --temp.", "Model advice not written: --top-p 0.8 — no alias on E5 has the flag --top-p.",
    "Model advice not written: --made-up 1 — no alias on E5 has the flag --made-up.", "A running assembly takes E5 from its next start."]}
TRIED_E2 = {"state": "values", "presses": ["Take E2", "Cancel"], "words": [
    "If you take E2 · trial", "The line will be built by the commands of E2. The assembly's values stay with their aliases.", f"{len(OFF_E2)} set aliases have no command on E2. Their values stay in the assembly but leave the line:",
    *OFF_E2, "E2 does not take 2 values: KV cache type (f16), Top-p (1.5). “Take E2” leaves them out of the assembly.", "A running assembly takes E2 from its next start."]}
LOOK = "After choosing, check the line in the block «New command»."

# The marks of the models as the controller has them, and the list open with them: c1 is of model «m».
MARKS = '''const posts = [], FITS = { m: { E4: { source: "auto", at: 1766102400 }, E2: { source: "manual", at: null } }, other: { E1: { source: "manual", at: null } } };
        const fits = new ModelFitsReading({ get: async () => ({ ok: true, fits: FITS }), post: async (path, body) => { posts.push([path, body]); const now = { ...(fits.fits?.[body.model] || {}) }; if (body.fit) now[body.engineId] = { source: "manual", at: null }; else delete now[body.engineId]; return { ok: true, model: body.model, engineId: body.engineId, fit: body.fit, fits: now }; } });
        const engines = [{ id: "vllm", labelKey: "runnerVllm", registered: true, jobs: ["llm", "asr"], note: "Loads whole" }, { id: "llama-server", labelKey: "runnerLlama", registered: true, jobs: ["llm"] }];
        const d = await Desk.at("c1", { fits, engines, admin: true, answer: withId({ number: "E10", engine: "ghost", name: "", version: { kind: "package" }, resolvedVersion: "v9", fromCommands: true, aliasFields: {} }) }); d.press("[data-cell-settings-picker]"); const before = order(d.room); await tick();
        '''

PINS += [
    # ── айдишник движка: список, проба, взятие (#650, #720, #748) ──
    pin("ids_opened", flow('''const d = await Desk.at("c1"); const fact = () => [d.doc.hit("[data-cell-settings-picker]").dataset.tState, d.doc.hit("[data-cell-settings-picker]").getAttribute("aria-expanded"), d.doc.hit("[data-cell-settings-picker]").getAttribute("title")]; const shut = [fact(), !!d.room.querySelector(".setting-picker")];
        d.press("[data-cell-settings-picker]"); await tick(); const list = d.room.querySelector("[data-setting-list]"); return [shut, fact(), list.firstElementChild.classes.includes("setting-picker"), tiles(d.room), filters(d.room), d.room.querySelectorAll(".ui-menu").length, seen(d.room.querySelector(".setting-picker > a")), d.room.querySelector(".setting-picker > a").getAttribute("href"), ids(d.room).length];'''),
        [[["closed", "false", "Opens the list of engine IDs"], False], ["open", "true", "Opens the list of engine IDs"], True,
         [["llama-server", "llama.cpp", "open", "", ["E5", "E1"]], ["vllm", "vLLM", "open", "", ["E2"]], ["basalt", "Basalt", "open", "", ["E3"]], ["strata", "strata", "open", "", ["E4"]]],
         ["All 5 (on)", "Fitting 0", "On h1 2"], 0, "Engines page", "/engines", 11],
        "нажатие айдишника открывает список первой частью карточки, над таблицей, а таблица остаётся: те же плитки, что в новой сборке, поиск и фильтры с числами, ссылка на страницу движков; negative: Basalt и Strata, которых "
        "правило формы не пускает к файлу модели, предлагаются (#720); айдишника без движка (E6) нет"),
    pin("ids_words", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]"); await tick(); return ["E5", "E1", "E2"].map((id) => idOf(d.room, id));'''),
        [{"state": "offered", "words": "E5 · probe b9000 5", "called": "E5 · probe · llama.cpp b9000 · not marked · 5 aliases with a command", "shut": False},
         {"state": "current", "words": f"E1 v1.1.0 {N_ON['E1']} now", "called": f"E1 · llama.cpp v1.1.0 · not marked · {N_ON['E1']} aliases with a command · now", "shut": False},
         {"state": "offered", "words": f"E2 no version {N_ON['E2']}", "called": f"E2 · vLLM no version · not marked · {N_ON['E2']} aliases with a command", "shut": False}],
        "на кнопке айдишника — номер, версия, сколько у него настроек, у нынешнего «сейчас»; читалке экрана то же словами"),
    pin("id_current", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]"); const calls = d.form.calls.length, no = [d.tab.pickId("E6", d.doc), d.tab.pickId("E9", d.doc)]; d.press('[data-cell-settings-pick="E1"]'); return [no, !!d.room.querySelector(".setting-picker"), trial(d.room), d.form.calls.length - calls, bar(d).words];'''),
        [[False, False], False, None, 0, ""], "айдишник, на котором сборка, закрывает список; negative: айдишник без движка и несуществующий не выбираются"),
    pin("trial_refused_once", one('''const row = {number:"E8",engine:"llama-server",fromCommands:true};
        const aliases = ["Experts","Threads"].map((name,place) => ({id:name,name,place,template:{type:"number"},commands:{}}));
        const kept = {Experts:{place:"ram",value:"40"},Threads:"4"};
        const reading = {catalog:{aliases,groups:[],engineId:()=>row},held:true,kept,rows:aliases.map(alias=>({alias,value:kept[alias.id]}))};
        const result = CellSettings.onId(reading, row);
        return [result.lost.map(one=>one.alias.id), result.refused.map(one=>one.alias.id), result.kept];'''),
        [["Threads"], ["Experts"], {"Threads": "4"}], "Taking the ID drops a refused placement and keeps only the other unbound value."),
    pin("trial_of_its_engine", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]"); const calls = d.form.calls.length; d.press('[data-cell-settings-pick="E5"]'); const unknown = trial(d.room); await tick(); const asked = d.bases.map(({ config, engineId, values }) => [engineId, config.RUNNER, values]); d.bases[0].resolve("values"); await tick();
        const picker = d.room.querySelector(".setting-picker"); return [[unknown.state, unknown.words.slice(0, 2)], asked, trial(d.room), picker.firstElementChild.classes.includes("cws-trial"), [idOf(d.room, "E5").words, idOf(d.room, "E1").words], d.form.calls.length - calls, bar(d).words];'''),
        [["unknown", ["If you take E5 · trial", LOOK]], [["E5", "llama-server", OF_C1]], TRIED_E5, True, ["E5 · probe b9000 5 trial", f"E1 v1.1.0 {N_ON['E1']} now"], 0, ""],
        "айдишник сначала пробуют: пока контроллер не сказал, на чём сохранение оставит сборку, проба строку не обещает; спрошен он один раз — о значениях, которые «Взять» оставит; потом — какие значения уйдут из команды, какого "
        "айдишник не берёт, какие советы не запишет; слова и кнопки стоят над плитками; negative: форма не тронута, правок нет"),
    pin("take_own_line", flow('''const id = { number:"E10", engine:"outside", fromCommands:true, aliasFields:{}, ownLine:{modelField:"MODEL_FILE",refusal:null} };
        const d = await Desk.at("c1", {answer: withId(id)}); d.press("[data-cell-settings-picker]");
        const shut = idOf(d.room,"E10").shut, refused = why => SettingsIdGrid.offer({...id, ownLine:{...id.ownLine,refusal:why}}).ok;
        if (!shut) { d.press('[data-cell-settings-pick="E10"]'); await tick(); d.press('[data-cell-settings-take="E10"]'); }
        return [shut,d.form.engineId(),d.form.runner(),refused("noAdapter"),refused("unreviewed"),refused("unknown")];'''),
        [False,"E10","outside",False,False,False], "Settings can take a ready engine ID with its own line and no registry row. An unready line stays shut."),
    pin("take_of_its_engine", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]").press('[data-cell-settings-pick="E5"]'); await tick(); d.bases[0].resolve("values"); await tick(); const calls = d.form.calls.length; d.press('[data-cell-settings-take="E5"]'); const said = [d.form.calls.slice(calls), bar(d).words, !!d.room.querySelector(".setting-picker"), facts(d.room)];
        d.tab_("all"); d.yes = false; return [said, ids(d.room), d.room.querySelectorAll(".is-missed").map((one) => seen(one.querySelector(".sr-note"))), hides(d.room).only, await d.tab.open("c2", d.doc), d.tab.key];'''),
        [[[["pick", "E5", "llama-server"], ["values", OF_C1]], "Not applied: Engine ID E5, Top-p.", False, ["Engine ID E5 · probe · llama.cpp b9000", "Set 4 of 5"]], ["context", "parallel", "kv-cache", "flash-attention", "threads"],
         ["no alias on E5 has the flag --temp.", "no alias on E5 has the flag --top-p.", "no alias on E5 has the flag --made-up."], sorted(field for field in SERVICE if field != "CORS_ORIGINS"), False, "c1"],
        "«Взять E5»: значения остались при алиасах, кроме того, которого E5 не берёт; ни одно поле не тронуто; нижняя строка называет айдишник и ушедшее значение; таблица — из настроек E5, служебные поля — его; уйти к другой сборке можно "
        "только со слова человека"),
    pin("trial_of_another_engine", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]").press('[data-cell-settings-pick="E2"]'); await tick(); const asked = d.bases.map(({ config, engineId, values }) => [engineId, config.RUNNER, values]); d.bases[0].resolve("values"); await tick(); const said = trial(d.room); d.press("[data-cell-settings-trial-cancel]"); const cancelled = [trial(d.room), !!d.room.querySelector(".setting-picker")];
        d.press('[data-cell-settings-pick="E2"]'); await tick(); const late = d.bases.at(-1), calls = d.form.calls.length; d.press('[data-cell-settings-take="E2"]'); late.resolve("values"); await tick(); const taken = [d.form.calls.slice(calls), bar(d).words, facts(d.room), trial(d.room)]; d.press("[data-cell-window-discard]"); return [asked, said, cancelled, taken, [d.form.engineId(), d.form.runner(), d.form.valuesNow()], bar(d).words, facts(d.room)[0]];'''),
        [[["E2", "vllm", {key: value for key, value in OF_C1.items() if key != "kv-cache"}]], TRIED_E2, [None, True],
         [[["pick", "E2", "vllm"], ["values", {key: value for key, value in OF_C1.items() if key != "kv-cache"}]], "Not applied: Engine ID E2, KV cache type, Top-p.", ["Engine ID E2 · vLLM", f"Set 2 of {N_ON['E2']}"], None],
         ["E1", "llama-server", {**OF_C1, "top-p": "1.5"}], "", "Engine ID E1 · llama.cpp v1.1.0"],
        "айдишник другого движка: спрошен на том, что оставит «Взять»; «Отмена» убирает пробу, а список остаётся; взят — форма переходит на его движок, ответ на кончившуюся пробу её не возвращает; «Отменить» возвращает айдишник, движок и значения"),
    pin("trial_answers", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-picker]").press('[data-cell-settings-pick="E5"]'); await tick(); const old = d.bases.at(-1); d.press('[data-cell-settings-pick="E2"]'); await tick(); const now = d.bases.at(-1); old.resolve("values"); await tick(); const stale = trial(d.room).state; now.reject(new Error("no answer")); await tick(); const none = trial(d.room);
        d.press("[data-cell-settings-trial-cancel]").press('[data-cell-settings-pick="E2"]'); await tick(); d.bases.at(-1).resolve("fields"); await tick(); const fields = trial(d.room); d.press("[data-cell-settings-trial-cancel]"); d.form.unsaid.add("vllm"); const asks = d.bases.length; d.press('[data-cell-settings-pick="E2"]'); await tick(); return [stale, [none.state, none.words.slice(0, 3), none.presses], [fields.state, fields.words.slice(0, 2)], [d.bases.length - asks, trial(d.room).words[1]]];'''),
        ["unknown", ["unknown", ["If you take E2 · trial", LOOK, f"{len(OFF_E2)} set aliases have no command on E2:"], ["Take E2", "Cancel"]], ["fields", ["If you take E2 · trial", "For this assembly the caravan still builds the start command from the assembly's fields."]], [0, LOOK]],
        "ответ на пробу, которую сменила другая, отброшен; контроллер не ответил — проба говорит, где проверить команду после выбора; останется на полях — так и сказано; движок, чей конфиг форма до выбора не скажет, не спрашивают"),

    # ── отметки моделей в этом списке (#720) ──
    pin("marks", flow(MARKS + '''return [before, order(d.room), filters(d.room), tiles(d.room).map(([, name, state, said]) => [name, state, said]), marks(d.room), idOf(d.room, "E2").called, idOf(d.room, "E4").called.includes("ran on"), idOf(d.room, "E10"), d.doc.hit('[data-cell-settings-pick="E2"]').getAttribute("title").split("\\n").at(-1)];'''),
        [["E5", "E1", "E10", "E2", "E3", "E4"], ["E4", "E2", "E5", "E1", "E10", "E3"], ["All 6 (on)", "Fitting 2", "On h1 3"],
         [["strata", "open", ""], ["vLLM", "open", "LLM · speech → text"], ["llama.cpp", "open", "LLM"], ["ghost", "refused", "the caravan has no engine ghost"], ["Basalt", "open", ""]],
         ["E4 off", "E2 off", "E5 on", "E1 on", "E10 on", "E3 on"], f"E2 · vLLM no version · LLM · speech → text · marked · {N_ON['E2']} aliases with a command", True,
         {"state": "refused", "words": "E10 v9 0", "called": "E10 · ghost v9 · not marked · 0 aliases with a command · the caravan has no engine ghost", "shut": True}, "Loads whole"],
        "отметки модели спрошены, когда список открыт; первыми — на чём она запускалась и что отмечено; у каждого айдишника звезда для модели этой сборки; движка нет в реестре — айдишник закрыт и сказано почему"),
    pin("marks_filtered", flow(MARKS + '''const pressed = (what) => { d.press(what); return order(d.room); }; const fit = pressed('[data-fit-filter="fit"]'), host = pressed('[data-fit-filter="host"]'), all = pressed('[data-fit-filter="all"]'); d.doc.type("[data-fit-grid-search]", "basalt"); const typed = [hiddenIds(d.room), d.doc.activeElement.value]; d.tab.paint(d.doc); return [fit, host, all, typed, hiddenIds(d.room), d.doc.activeElement.value, d.tab.viewOf("c1").query];'''),
        [["E4", "E2"], ["E5", "E1", "E10"], ["E4", "E2", "E5", "E1", "E10", "E3"], [["E4", "E2", "E5", "E1", "E10"], "basalt"], ["E4", "E2", "E5", "E1", "E10"], "basalt", ""],
        "фильтры показывают свои айдишники; слово поиска прячет остальные на месте и переживает перерисовку вместе с кареткой; negative: поиск списка — не поиск настроек"),
    pin("marks_starred", flow(MARKS + '''const press = async (id) => { d.press(`[data-fit-set="${id}"]`); const held = d.doc.querySelector(`[data-fit-set="${id}"]`)?.disabled; await tick(); return [held, order(d.room)]; }; const on = await press("E1"), off = await press("E2"); d.admin = false; d.tab.paint(d.doc); return [on, off, posts, trial(d.room), d.form.of("pick").length, marks(d.room), d.room.querySelectorAll("span.fit-card-star.is-on").length];'''),
        [[True, ["E4", "E5", "E1", "E2", "E10", "E3"]], [True, ["E4", "E5", "E1", "E10", "E2", "E3"]], [["/api/model-fits", {"model": "m", "engineId": "E1", "fit": True}], ["/api/model-fits", {"model": "m", "engineId": "E2", "fit": False}]], None, 0, [], 2],
        "звезда ставит и снимает отметку модели, кнопка ждёт ответа; negative: сама она ничего не выбирает и не пробует; зритель видит горящие звёзды и нажать их не может"),
    pin("marks_star_gone", flow(MARKS + '''const out = async (id, filter) => { d.press(`[data-fit-filter="${filter}"]`); d.doc.hit(`[data-fit-set="${id}"]`).focus(); d.press(`[data-fit-set="${id}"]`); await tick(); const { fitSet, fitFilter } = d.doc.activeElement.dataset; return [order(d.room).length, order(d.room).includes(id), fitSet || (fitFilter ? `filter ${fitFilter}` : "page")]; };
        return [await out("E2", "fit"), await out("E4", "fit"), await out("E1", "all")];'''),
        [[1, False, "filter fit"], [0, False, "filter fit"], [6, True, "E1"]],
        "#772: погашенная звезда ушла из «Подходят» вместе со своим айдишником — клавиатура на фильтре, который его убрал, а не вверху страницы; negative: под «Все» звезда на месте, и клавиатура на ней"),
    pin("marks_of_no_model", flow(MARKS + '''d.press('[data-cell-settings-pick="E3"]'); const tried = trial(d.room)?.words[0]; d.press("[data-cell-settings-trial-cancel]"); d.form.fields.MODEL_FILE = ""; d.tab.paint(d.doc); const bare = [order(d.room), marks(d.room), filters(d.room), idOf(d.room, "E5").called.includes("not marked")]; STUBS["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "ghost", editorTab: false }]; d.tab.paint(d.doc);
        const own = [idOf(d.room, "E10").shut, tiles(d.room).find(([, name]) => name === "ghost").slice(2, 4), idOf(d.room, "E10").called.split(" · ").at(-1)]; STUBS["llama-edit.runnerRegistry"] = () => [...REGISTRY, { id: "ghost", sharedPicker: "ignored" }]; return [tried, bare, own, SettingsIdGrid.offer({ engine: "ghost" }), SettingsIdGrid.offer({ engine: "vllm" })];'''),
        ["If you take E3 · trial", [["E5", "E1", "E10", "E2", "E3", "E4"], [], ["All 6 (on)", "Fitting 0", "On h1 3"], False], [False, ["open", "own model"], "This engine uses its own model selection, not a file from this library."],
         {"ok": True, "why": "", "ownModel": True}, {"ok": True, "why": "", "ownModel": False}],
        "Basalt пробуют, как любой другой; у сборки без файла модели — ни отметок, ни звёзд, ни слов «не отмечен»; движок своих весов предложен, и плитка говорит, что модель у него своя"),
]
DRAFT_C4 = "This assembly starts by its fields. "
SAVED_C4 = {"THREADS": "8", "TOP_P": "1.5", "RUNNER": "llama-server"}
BAR_RUNS = "Not applied: Context window. It takes effect after a restart. Until then the model runs as before."
WAITS = "Saved. Takes effect after the model restarts."

PINS += [
    # ── сборка на полях: что они говорят, и перевод на значения (#651) ──
    pin("draft", flow('''const d = await Desk.at("c4"); const note = () => says(d.room).map(({ words, state, press }) => [state, words, press]); const asking = [d.drafts.map((one) => one.cellId), note(), d.tab.setValues("c4"), d.tab.pending()];
        d.drafts[0].resolve({ values: { threads: "8", context: "8192" }, reasons: ['TOP_P = "1.5": the template does not take it'], error: "" }); await tick(); const ready = [note(), ["threads", "context", "parallel"].map((id) => read(d.room, id)), d.room.querySelectorAll(".sr-field input").length, d.tab.setValue("threads", "4", d.doc), d.form.valuesNow(), bar(d).words, d.tab.setValues("c4")];
        d.press("[data-cell-settings-draft-take]"); return [asking, ready, [d.form.valuesNow(), note(), read(d.room, "threads").slice(0, 2), d.box("context").value, bar(d).words, d.tab.takeDraft(d.doc)]];'''),
        [[["c4"], [["asking", "This assembly starts by its fields. Reading what they say as alias values…", ""]], {"values": {}, "omitted": ["THREADS", "TOP_P"]}, False],
         [[["ready", "This assembly starts by its fields. Below is what they say: these are not the assembly's values yet. Put the assembly onto these values The caravan left it on its fields because: TOP_P = \"1.5\": the template does not take it",
            "Put the assembly onto these values"]],
          [["8", brief("threads"), "--threads {v}", "draft"], ["8192", brief("context"), "--ctx-size {v}", "draft"], ["—", brief("parallel"), "", "unheld"]], 0, False, None, "", {"values": {"threads": "8", "context": "8192"}, "omitted": []}],
         [{"threads": "8", "context": "8192"}, [["taken", "After “Apply” the assembly starts from these values. Its fields stay as they are. The caravan left it on its fields because: TOP_P = \"1.5\": the template does not take it", ""]], ["8", brief("threads")], "8192",
          "Not applied: alias values instead of fields.", False]],
        "сборка на полях: первой строкой сказано, что строки ниже — слова её полей, а не её значения, и почему Караван её не перевёл; менять их нельзя, пока человек не перевёл сборку; кнопка кладёт их в правку, нижняя строка "
        "называет «значения алиасов вместо полей»; в набор значения полей идут, только когда их прочитал контроллер"),
    pin("fields_say_no_number_by_itself", one('''const saved = { ...SAVED, c4: { ...SAVED.c4, MODEL_FILE: "m/model.gguf", CTX_SIZE: "4096" } }, at = new Desk({ saved }).idle("c4"), held = new Desk().idle("c3"); return [read(at, "context")[0], read(at, "context")[3], read(held, "context")[0]];'''),
        ["—", "unheld", "262 144"], "сборка на полях: её окно стоит в поле, и таблица не говорит вместо него окно модели; у сборки на значениях без окна — говорит"),
    pin("draft_refused", flow('''const d = await Desk.at("c4"); d.drafts[0].resolve({ values: { threads: "8", "top-p": "1.5" }, reasons: [], error: "" }); await tick(); return [read(d.room, "threads"), read(d.room, "top-p")].map((row) => [row[0], row[1], row[3]]);'''),
        [["8", brief("threads"), "draft"], ["1.5", "Out of range: 0–1.", "draft"]], "поля сборки говорят значение, которое настройка не берёт: оно видно с причиной ещё до перевода на значения"),
    pin("window_of_the_board", flow('''const d = new Desk(); d.run.c2 = { ctxTrained: 32768 }; d.bind().show("c2"); await tick(); const none = await Desk.at("c2"), scale = (at) => at.room.querySelector("[data-setting-slide]")?.dataset.settingSlide ?? null; return [scale(d), none.room.querySelector('[data-setting-row="context"] [data-setting-slide]')];'''),
        ["window:32768", None], "модели нет в библиотеке, но доска знает её обученное окно: ползунок есть; не знает и она — ползунка нет"),
    pin("finger_scrolls", flow('''const d = new Desk(); d.run.c2 = { ctxTrained: 32768 }; d.bind().show("c2"); await tick(); const slide = (id) => d.doc.finger(`[data-setting-row="${id}"] [data-setting-slide]`), look = () => JSON.stringify([d.form.valuesNow(), bar(d).words, read(d.room, "context"), read(d.room, "temperature"), d.lines.length, d.doc.activeElement === d.doc.body]);
        const said = [], scrolls = async () => { const was = look(); for (const id of ["context", "temperature"]) { const finger = slide(id); finger.down("0.3"); finger.go(2, -30); finger.taken(); await tick(); } said.push([look() === was, bar(d).words]); };
        await scrolls(); d.type("threads", "6"); await d.away(); await scrolls(); const finger = slide("context"); finger.down("0.3"); finger.up(); await tick(); return [said, d.form.valuesNow().context, bar(d).words];'''),
        [[[True, ""], [True, "Not applied: CPU threads."]], "4096", "Not applied: Context window, CPU threads."],
        "палец пролистал таблицу с ползунка: значения сборки, нижняя строка и курсор прежние, контроллер ни о чём не спрошен — и когда не изменено ничего, и поверх чужой правки; палец коснулся и поднялся — число изменено"),
    pin("typed_with_spaces", flow('''const d = await Desk.at("c1"); d.type("context", "131 072"); d.tab_("all"); d.type("chat-template", " chatml "); const said = d.form.valuesNow(); d.type("chat-template", "   "); const none = d.form.valuesNow(); return [said.context, said["chat-template"], "chat-template" in none];'''),
        ["131072", "chatml", False], "число вставили с пробелами в тысячах — записано число; пробелы по краям слова не записаны, а одни пробелы — это нет значения"),
    pin("shut_press", flow('''const d = await Desk.at("c3"), offered = !!d.room.querySelector("[data-cell-settings-advice]"); d.tell("c3", { shut: "bvShutStart" }); return [offered, d.tab.takeAdvice("temperature", d.doc), d.tab.setValue("temperature", "1", d.doc), d.form.valuesNow()];'''),
        [True, False, False, {}], "сборка начала запускаться, пока кнопка была под рукой: ни «взять», ни набранное уже ничего не меняют"),
    pin("list_open_over_a_drawing", flow('''const d = await Desk.at("c1"), box = () => d.box("kv-cache"), root = box().closest("[data-value-combo]"); const over = () => d.doc.querySelectorAll(".vc-pop:popover-open").length; ValueCombo.open(d.doc, root, 0); const was = [box().getAttribute("aria-expanded"), over()]; d.show(); return [was, box().closest("[data-value-combo]") === root, box().getAttribute("aria-expanded"), over()];'''),
        [["true", 1], False, "true", 1], "доска нарисовала страницу целиком: раскрытый список остаётся раскрытым и стоит поверх страницы"),
    pin("draft_applied", flow('''const d = await Desk.at("c4"); d.drafts[0].resolve({ values: { threads: "8", context: "8192" }, reasons: [], error: "" }); await tick(); const same = says(d.room)[0].words; d.press("[data-cell-settings-draft-take]"); d.type("context", "16384"); const edited = [bar(d).words, read(d.room, "context").slice(0, 2)]; const ok = await d.tab.apply(d.doc); await tick();
        return [same, edited, ok, d.form.savedValues.c4, d.form.saved.c4, says(d.room), bar(d).words, d.drafts.length];'''),
        ["This assembly starts by its fields. Below is what they say: these are not the assembly's values yet. Put the assembly onto these values Its fields say the same line as these values: the caravan puts it onto them at its next start.",
         ["Not applied: alias values instead of fields, Context window.", ["16384", "was 8192"]], True, {"threads": "8", "context": "16384"}, SAVED_C4, [], "Saved.", 1],
        "«Применить» сохраняет значения, а поля остаются как есть; изменённое после перевода названо своим именем; примечания о полях больше нет"),
    pin("draft_let_go", flow('''const d = await Desk.at("c4"); d.drafts[0].resolve({ values: { threads: "8" }, reasons: [], error: "" }); await tick(); d.press("[data-cell-settings-draft-take]"); const on = d.tab.pending(); d.press("[data-cell-window-discard]"); await tick(); const back = [d.form.valuesNow(), d.tab.pending(), d.drafts.length];
        d.tab.discard(); await tick(); d.drafts[1].resolve({ values: { threads: "1" }, reasons: [], error: "" }); await tick(); const late = says(d.room)[0].state; d.drafts[2].reject(new Error("the controller did not answer")); await tick(); const failed = says(d.room)[0]; d.press("[data-cell-settings-draft-retry]"); await tick(); const again = [d.drafts.length, says(d.room)[0].state];
        d.drafts[3].resolve({ values: null, reasons: [], error: "no model to build the line of" }); await tick(); return [on, back, late, [failed.state, failed.words, failed.tone], again, says(d.room)[0].words];'''),
        [True, [None, False, 2], "asking", ["failed", DRAFT_C4 + "What they say as alias values could not be read: the controller did not answer Try again", "is-warn"], [4, "asking"],
         DRAFT_C4 + "What they say as alias values could not be read: no model to build the line of Try again"],
        "«Отменить» оставляет сборку на полях и спрашивает о них заново; ответ на прежний вопрос не рисуется; не прочитано — сказано с причиной и дана попытка ещё раз"),

    # ── «Сохранить как набор…» и «Добавить алиас» ──
    pin("save_set", flow('''const d = await Desk.at("c2", { admin: true }); const opened = []; d.tab.editor = { open: (said) => { opened.push(said); return true; } }; d.form.fields.PARALLEL = "7"; d.form.fields.EXTRA_ARGS = "--foo 1"; d.type("threads", "12"); const link = d.room.querySelector("a.setting-act"); const can = [acts(d.room), link.getAttribute("href"), d.room.querySelector("[data-cell-settings-save-set] path").getAttribute("d")]; d.press("[data-cell-settings-save-set]");
        d.admin = false; d.tab.paint(d.doc); return [can, opened, acts(d.room), d.tab.saveAsSet("c2"), opened.length];'''),
        [[["Save as set", "Add alias", "Service fields"], "/params", PILE], [{"values": {"threads": "12"}, "omitted": ["EXTRA_ARGS"], "runner": "llama-server"}], ["Service fields"], False, 1],
        "«Сохранить как набор» берёт значения сборки по алиасам, какие стоят сейчас; свои слова сборки в набор не идут, и они названы; negative: поле, которое ход оставил в сборке (PARALLEL), её значением не названо; зрителю — ни набора, ни алиаса"),

    # ── правка другой рукой, «Применить», «Отменить», уход ──
    pin("another_hand", flow('''const d = await Desk.at("c2"); d.form.fields.CACHE_TYPE_K = "q8_0"; const field = [d.tab.sync(d.doc), bar(d).words, read(d.room, "kv-cache").slice(0, 1)]; d.form.values = { ...d.form.values, "kv-cache": "q8_0" }; const value = [d.tab.sync(d.doc), bar(d).words, read(d.room, "kv-cache").slice(0, 2)]; return [field, value, d.tab.sync(d.doc)];'''),
        [[True, "Not applied: CACHE_TYPE_K.", ["(—)"]], [True, "Not applied: KV cache type, CACHE_TYPE_K.", ["q8_0", "was not set"]], False],
        "поле, которое записала другая часть страницы, видно в нижней строке и ничего не говорит в строке настройки; значение — видно в обеих; negative: ничего не изменилось — не перерисовывают"),
    pin("apply", flow('''const d = await Desk.at("c2"); d.type("context", "65536"); let during = null; d.form.duringSave = async () => { during = [bar(d), d.doc.hit(".cw-dirty").dataset.tState]; d.form.emit("answered"); during.push(bar(d).words); d.form.values = { ...d.form.values, parallel: "8" }; }; const twice = await Promise.all([d.tab.apply(d.doc), d.tab.apply(d.doc)]);
        const saved = [twice, d.form.of("save").length, during, d.form.savedValues.c2, bar(d).words]; d.form.duringSave = null; d.form.saves = false; d.type("threads", "12"); return [saved, await d.tab.apply(d.doc), bar(d), d.form.saved.c2];'''),
        [[[True, False], 1, [{"words": "Not applied: Context window.", "presses": ["Discard (shut)", "Apply (shut)"]}, "busy", "Saving…"], {"threads": "8", "context": "65536"}, "Not applied: Parallel requests."], False,
         {"words": "Not applied: Parallel requests, CPU threads.", "presses": ["Discard", "Apply"]}, {"THREADS": "8", "RUNNER": "llama-server"}],
        "«Применить» сохраняет один раз, сколько ни нажимай; пока идёт запись, кнопки закрыты, а после ответа на вопрос стоит «Сохраняется…»; что набрали за время записи, осталось несохранённым; отказ ничего не теряет"),
    pin("apply_refused", flow('''const d = await Desk.at("c1"); d.type("parallel", "4"); const shut = bar(d); return [shut, await d.tab.apply(d.doc), d.told_, d.form.of("save").length];'''),
        [{"words": "Not applied: Parallel requests. Top-p — Out of range: 0–1.", "presses": ["Discard", "Apply (shut)"]}, False, "The templates do not take the value of Top-p. Fix or clear it first.", 0],
        "значение, которого шаблон не берёт: причина стоит и в нижней строке, «Применить» закрыта, сохранения нет"),
    pin("command_name", flow('''const d = await Desk.at("c2"), said = [], at = () => said.push(seen(d.room.querySelector(".setting-command b"))); at(); d.type("context", "65536"); at(); d.press("[data-cell-window-discard]"); at(); return said;'''),
        ["Launch command", "New command", "Launch command"], "до правки команда называется «Команда запуска», после — «Новая команда», а после «Отменить» — снова по-прежнему"),
    pin("discard", flow('''const d = await Desk.at("c2"); d.type("context", "65536"); d.type("threads", ""); d.press("[data-cell-window-discard]"); const back = [d.form.valuesNow(), bar(d).words, read(d.room, "threads").slice(0, 2), read(d.room, "context")[1]]; delete d.form.saved.c2; return [back, d.tab.discard()];'''),
        [[{"threads": "8"}, "", ["8", brief("threads")], brief("context")], False], "«Отменить» возвращает всё как было: значения, пояснения, нижней строки нет; negative: сборки больше нет — возвращать нечего"),
    pin("bar_names", one('''const d = new Desk(), text = (names, more) => { d.foot.innerHTML = SettingsBar.html("c1", names, more); return { ...bar(d), tip: d.foot.querySelector(".cw-dirty-text")?.getAttribute("title") ?? null }; }; return [text(["a<1>", "b", "c", "d", "e"], { running: true }), text(["a", "b", "c"]), text(["a"], { why: "Not a number." }), text(["a"], { running: true, saving: true, busy: true }), text([], { running: true })];'''),
        [{"words": "Not applied: a<1>, b, c and 2 more. It takes effect after a restart. Until then the model runs as before.", "presses": ["Discard", "Apply"], "tip": "Not applied: a<1>, b, c and 2 more. It takes effect after a restart. Until then the model runs as before."},
         {"words": "Not applied: a, b, c.", "presses": ["Discard", "Apply"], "tip": "Not applied: a, b, c."}, {"words": "Not applied: a. Not a number.", "presses": ["Discard", "Apply (shut)"], "tip": "Not applied: a. Not a number."},
         {"words": "Saving…", "presses": ["Discard (shut)", "Apply (shut)"], "tip": "Saving…"}, {"words": "", "presses": [], "tip": None}],
        "нижняя строка называет 3 изменения и сколько ещё, целиком и в подсказке; у работающей модели — что начнёт действовать после перезапуска; у отказа вместо этого — причина; negative: ничего не изменено — строки нет"),
    pin("bar_parts", one('''const saved={...BuildEdit.NOTHING,config:{DEVICE:"CUDA0",trainLayout:{projector:0,draft:1}}};
        const read={...saved,config:{DEVICE:"CUDA0"}};
        const tab=new CellSettings({aliases:{data:null}}); tab.change=new BuildEdit(saved,read);
        tab.edit.now={...read,config:{DEVICE:"CUDA1"}};
        const moved=new CellSettingsStep(tab,"c1").changedNames();
        tab.edit.now={...read,config:{...read.config,THREADS:"4"}};
        return [moved,new CellSettingsStep(tab,"c1").changedNames()];'''),
        [["DEVICE","Place · projector","Place · draft"],["THREADS"]], "The bar names the companion placements a save clears, only when it clears them."),
    pin("bar_order", flow('''const d = await Desk.at("c2"), said = []; d.tab_("all"); for (const [id, word] of [["flash-attention", "1"], ["batch", "512"], ["temperature", "0.5"], ["parallel", "3"], ["context", "65536"]]) { id === "flash-attention" ? d.word(id, word) : d.type(id, word); said.push(bar(d).words); } return [said, new CellSettingsStep(d.tab, "c2").inOrder(["a-gone", "batch", "context"])];'''),
        [[f"Not applied: {names}." for names in ("Flash attention", "Flash attention, Batch size", "Temperature, Flash attention, Batch size", "Parallel requests, Temperature, Flash attention and 1 more", "Context window, Parallel requests, Temperature and 2 more")], ["context", "batch", "a-gone"]],
        "имена изменённых настроек стоят в порядке таблицы, а не их ID: сначала «Главное», потом остальные; окно контекста — первым, значение без строки на этом айдишнике — последним"),
    pin("train_takes_the_line", flow('''const d = new Desk(); d.run.c2 = { phase: "running", pid: 41, startedAt: 1000 };
        d.read(); d.bind().show("c2"); await tick(); d.type("context", "65536"); await d.tab.apply(d.doc);
        const was = bar(d).words; SavedRun.of("h1", "c2").save("train"); return [was, bar(d).words];'''),
        [WAITS, ""], "the train takes the restart line from Settings without waiting for a board reading"),
    pin("saved_over_a_process", flow('''const d = new Desk({ values: { ...VALUES, c2: { threads: "8" } } }); d.run.c2 = { phase: "running", pid: 41, startedAt: 1000 }; d.read(); d.bind().show("c2"); await tick(); const words = () => bar(d).words, said = [words()]; d.type("context", "65536"); said.push(words()); d.read(); said.push(words()); await d.tab.apply(d.doc); said.push(words()); d.read(); d.read(); said.push(words());
        d.type("context", "4096"); said.push(words()); d.press("[data-cell-window-discard]"); said.push(words()); d.show("c1"); await tick(); said.push(words()); d.show("c2"); await tick(); said.push(words()); d.type("context", ""); await d.tab.apply(d.doc); d.read(); said.push(words()); d.type("context", "8192"); await d.tab.apply(d.doc); said.push(words()); d.run.c2 = { phase: "running", pid: 42, startedAt: 2000 }; d.read(); said.push(words()); return said;'''),
        ["", BAR_RUNS, BAR_RUNS, WAITS, WAITS, BAR_RUNS, WAITS, "", WAITS, "Saved.", WAITS, ""],
        "#652: применено над работающей моделью — «Сохранено. Начнёт действовать после перезапуска модели.»; строка переживает чтения доски, уступает новой правке и возвращается с «Отменить», у другой сборки её нет; прежние "
        "значения вернули — ждать нечего; модель перезапустили — строки нет"),
    pin("saved_stopped", flow('''const d = await Desk.at("c2"); d.read(); d.type("context", "65536"); await d.tab.apply(d.doc); const saved = bar(d); d.type("context", "4096"); const again = bar(d).words; d.press("[data-cell-window-discard]"); return [saved, again, bar(d).words];'''),
        [{"words": "Saved.", "presses": []}, "Not applied: Context window.", "Saved."], "модель стоит: «Сохранено.», и о перезапуске ни слова"),
    pin("bar_keeps_press", one('''const d=new Desk(), document=d.doc;
        const slot=d.foot;
        const paint = (text, busy=false) => SettingsBar.paint(document,slot,SettingsBar.html("c1",[text],{busy}));
        paint("Threads"); const discard=slot.querySelector("[data-cell-window-discard]"); paint("Batch");
        const kept=discard===slot.querySelector("[data-cell-window-discard]");
        paint("Batch",true);
        return [kept,slot.querySelector("[data-cell-window-apply]").hasAttribute("disabled"),slot.textContent.includes("Batch")];'''),
        [True,True,True], "A new answer updates the bar and its disabled state without replacing the button being pressed."),
    pin("bar_not_redrawn", flow('''const d = new Desk(); d.catalog.data.sets = []; d.run.c2 = { phase: "running", pid: 41, startedAt: 1000 }; d.read(); d.bind().show("c2"); await tick(); d.type("context", "65536"); const slot = d.foot, button = slot.querySelector("[data-cell-window-apply]"); d.read(); return [slot.querySelector("[data-cell-window-apply]") === button];'''),
        [True], "чтение доски не перерисовывает нижнюю строку с кнопками: кнопка под рукой остаётся той же"),
]
# What the page's own code of a model asks for (issue #154): the library's rows of one model, by what each says of its code, and builds that run it by vLLM.
CODE_ROWS = [{"path": "own/code", "customCode": True}, {"path": "own/none", "customCode": False}, {"path": "own/unread"}]
VLLM_FIELDS = {"RUNNER": "vllm", "VLLM_MODEL": "own/code"}
MET_SAVED = "Currently saved: "
TRUST = "Trust model code"
REFUSED = "The controller could not restore the scout's saved configuration. Open Settings, select the engine ID and model, enter the alias values and click Apply."
CHANGED = "The assembly changed. Reopen Settings and check its current configuration."

PINS += [
    # ── служебные поля: один редактор на странице, он приходит и уходит (#196) ──
    pin("fields_press", flow('''const d = await Desk.at("c1", { admin: true }); d.room.scrollHeight = 300; d.tab_("all"); d.type("parallel", "3"); d.type("top-p", ""); const list = () => d.room.querySelector("[data-setting-list]"); list().scrollTop = 120; d.press("[data-cell-settings-fields]"); await tick();
        const inside = [d.room.dataset.cwsHalf, d.form.hostId(), !!d.room.querySelector(".cws-engine #cellEditor"), ids(d.room).length, acts(d.room), !!d.room.querySelector(".setting-tools"), seen(d.room.querySelector(".setting-back")), bar(d).words, line(d.room).state, list().scrollTop];
        d.press("[data-cell-settings-fields]"); await tick(); return [inside, [d.room.dataset.cwsHalf, d.form.hostId(), !!d.doc.querySelector("#cellEditorHome #cellEditor"), d.room.querySelector('[data-setting-tab="all"]').getAttribute("aria-pressed"), d.box("parallel").value, bar(d).words, list().scrollTop]];'''),
        [["fields", "cws-engine-c1", True, 0, ["Save as set", "Add alias"], False, f"Back to the settings ({len(Aliases.on('E1'))}) Service fields and assembly fields", "Not applied: Parallel requests, Top-p.", "asking", 0],
         ["values", "cellEditorHome", True, "true", "3", "Not applied: Parallel requests, Top-p.", 120]],
        "«Служебные поля» ставят единственный редактор на место таблицы: ни поиска, ни вкладок, ни второй кнопки «Служебные поля»; несохранённое видно в нижней строке; «Назад к настройкам» возвращает ту же вкладку, ту же правку и то же место прокрутки, а редактор — домой"),
    pin("command_last", flow('''const d = await Desk.at("c1"); await d.line({ ok: true, basis: "values", tokens: ["--parallel", "2"], sources: ["alias", "alias"], aliases: ["parallel", "parallel"], command: "--parallel 2" }); const last = () => { const parts = d.doc.hit(".setting-card").children; return [parts.at(-1).classes.includes("setting-command"), parts.filter((one) => one.classes.includes("setting-command")).length]; };
        const table = last(); d.press("[data-cell-settings-fields]"); await tick(); return [table, last(), d.room.dataset.cwsHalf];'''),
        [[True, 1], [True, 1], "fields"], "команда запуска — последняя часть карточки, под таблицей и под «Служебными полями»"),
    pin("picker_over_the_fields", flow('''const d = await Desk.at("c1"); d.type("parallel", "3"); const over = async () => { d.press("[data-cell-settings-fields]"); await tick(); const id = () => d.doc.hit("[data-cell-settings-picker]").dataset.tState, was = [d.room.dataset.cwsHalf, id()]; d.press("[data-cell-settings-picker]"); await tick();
          return [was, [d.room.dataset.cwsHalf, d.form.hostId(), id(), d.room.querySelector("[data-setting-list]").firstElementChild.classes.includes("setting-picker"), d.box("parallel").value, bar(d).words]]; };
        return [await over(), await over()];'''),
        [[["fields", "closed"], ["values", "cellEditorHome", "open", True, "3", "Not applied: Parallel requests. Top-p — Out of range: 0–1."]]] * 2,
        "айдишник движка нажали над «Служебными полями» — таблица возвращается, и список открыт над ней, правка на месте; так же и тогда, когда список был открыт до них; negative: пока стоят поля, список не назван открытым"),
    pin("fields_through_a_drawing", flow('''const d = await Desk.at("c1"); d.press("[data-cell-settings-fields]"); await tick(); const editor = d.doc.getElementById("cellEditor"), box = d.doc.getElementById("tr-API_KEY"); box.value = "typed"; d.show();
        const drawn = [!!d.room.querySelector(".cws-engine #cellEditor"), d.doc.getElementById("cellEditor") === editor, d.doc.getElementById("tr-API_KEY").value]; d.tab.paint(d.doc); const painted = [d.doc.getElementById("cellEditor") === editor, d.doc.getElementById("tr-API_KEY").value];
        d.show("c2"); await tick(); return [drawn, painted, d.form.hostId(), !!d.doc.querySelector("#cellEditorHome #cellEditor"), d.room.dataset.cwsHalf, d.tab.key];'''),
        [[True, True, "typed"], [True, "typed"], "cellEditorHome", True, "values", "c2"],
        "доска нарисовала страницу заново или шаг переписал себя — редактор стоит в шаге тот же, с набранным; открыли другую сборку — редактор уходит домой, а не остаётся в чужом шаге"),

    # ── звёзды: те же, что на /params ──
    pin("stars", flow('''const sent = [], stars = new AliasFavorites(async (path, body) => { sent.push([path, body]); if (body.id === "threads") throw new Error("the favourites are read-only"); return { paramFavorites: ["batch", body.id] }; }); stars.read({ paramFavorites: ["batch"] });
        const answer = { ...ANSWER, aliases: ANSWER.aliases.map((alias) => (alias.id === "context" ? { ...alias, comment: "<operator> wrote. Second sentence." } : alias)) }; const d = await Desk.at("c1", { admin: true, stars, answer }); d.tab_("all"); const lit = (at) => at.querySelectorAll(".cws-star.on").map((one) => [one.tagName, one.closest("[data-setting-row]").dataset.settingRow, one.getAttribute("aria-label")]);
        const first = [lit(d.room), d.room.querySelectorAll("button.cws-star").length, read(d.room, "context")[1], d.room.querySelector('[data-setting-row="context"]').innerHTML.includes("<operator>")]; await d.tab.star("parallel", d.doc); const second = lit(d.room).map(([, id]) => id); const failed = await d.tab.star("threads", d.doc);
        d.admin = false; d.show(); const viewer = [lit(d.room), d.room.querySelectorAll("button.cws-star").length, await d.tab.star("batch", d.doc)]; return [first, second, [failed, d.told_], sent, viewer];'''),
        [[[["BUTTON", "batch", "Star: Batch size"]], len(Aliases.on("E1")), "<operator> wrote.", False], ["parallel", "batch"], [False, "the favourites are read-only"],
         [["/api/param-favorites", {"id": "parallel", "starred": True}], ["/api/param-favorites", {"id": "threads", "starred": True}]], [[["SPAN", "parallel", "Star: Parallel requests"], ["SPAN", "batch", "Star: Batch size"]], 0, False]],
        "звезда пишет тот же запрос, что /params; слова владельца экранированы; отказ сказан вслух; negative: зритель видит отмеченные звёзды и ни одной кнопки"),

    # ── чужая рука на странице: контролы другого шага ничего не пишут в форму ──
    pin("foreign_room", flow('''const d = await Desk.at("c1", { admin: true, stars: new AliasFavorites(async () => { throw new Error("written"); }) });
        d.doc.body.insertAdjacentHTML("beforeend", '<section data-cell-settings-view="c9"><input id="alien" data-cell-settings-value="context"><button data-cell-settings-word="1" data-cell-settings-value="flash-attention"></button><button data-cell-settings-advice="temperature"></button><button data-cell-settings-pick="E2"></button><button data-cell-settings-take="E2"></button>'
          + '<button data-cell-settings-picker="c9"></button><button data-cell-settings-draft-take="c9"></button><button data-cell-settings-trust="c9"></button><button data-cell-settings-star="threads"></button><button data-cell-window-apply="c9"></button><button data-cell-window-discard="c9"></button></section>');
        const before = [d.form.calls.length, d.form.valuesNow(), d.tab.picking]; const box = d.doc.getElementById("alien"); box.value = "1"; d.doc.fire("input", { target: box }); for (const el of d.doc.querySelectorAll('[data-cell-settings-view="c9"] button')) d.doc.fire("click", { target: el }); await tick();
        d.doc.fire("click", { target: d.doc.body }); return [JSON.stringify(before) === JSON.stringify([d.form.calls.length, d.form.valuesNow(), d.tab.picking]), d.tab.trial, d.told_];'''),
        [True, "", ""], "контролы шага сборки, которой форма не держит, не пишут в неё, не выбирают айдишник, не сохраняют и не отменяют; нажатие мимо — тоже"),

    # ── уход с несохранённым ──
    pin("leave", flow('''const d = await Desk.at("c2"); d.type("threads", "4"); d.yes = false; const no = [await d.tab.open("c1", d.doc), d.tab.key, d.form.of("fill").length, d.questions.at(-1)]; d.doc.body.insertAdjacentHTML("beforeend", '<div data-t="machine-build" data-t-state="cell" data-t-id="c2"><b class="cell-details-name"> Hermes-4 </b></div>');
        await d.tab.open("c1", d.doc); const named = d.questions.at(-1)[0]; d.yes = true; const yes = [await d.tab.open("c1", d.doc), d.tab.key, d.form.valuesNow().context]; const again = [await d.tab.open("c1", d.doc), d.form.of("fill").length]; return [no, named, yes, again, await d.tab.open("c0ffee", d.doc), d.tab.key, d.questions.length];'''),
        [[False, "c2", 1, ["Settings of c2 edited in its window are not applied. Let them go?", {"danger": False}]], "Settings of Hermes-4 edited in its window are not applied. Let them go?", [True, "c1", "32768"], [True, 2], False, "c1", 3],
        "несохранённое другой сборки уходит только со слова человека, и вопрос зовёт её по имени блока; negative: форма уже держит сборку — второй раз не заполняется и не спрашивает; сборки нет на доске — форма держит прежнюю"),

    # ── сборка, которую контроллер не смог восстановить: айдишник и настройки выбирает человек (#691) ──
    pin("recovery", flow('''const d = new Desk({ saved: { ...SAVED, w1: {} }, values: { ...VALUES, w1: null }, admin: true }); const refusal = d.form.held = { startRefusal: { key: "buildAdoptRefused", version: "first", error: "private" } }; const sent = [], given = () => [d.form.cellId(), d.form.engineId(), d.form.read().MODEL_FILE ?? "", d.form.valuesNow()];
        const submit = async (condition) => { sent.push([...given(), structuredClone(condition)]); return false; }; d.form.saveRecovery = submit; d.bind().show("w1"); await tick(); const said = []; const apply = async () => [await d.tab.apply(d.doc), d.told_];
        const opened = [d.tab.viewOf("w1").all, d.room.querySelector("[data-cell-settings-picker]") !== null, d.tab.numberOf("w1"), d.form.valuesNow(), await apply()];
        const choose = () => { d.tab.pickId("E1", d.doc); const tried = d.tab.trial; d.tab.takeId("E1", d.doc); return tried; }; const chosen = [choose(), d.form.valuesNow(), d.box("context") !== null]; d.form.fields.MODEL_FILE = "m/model.gguf"; const empty = await apply();
        d.type("context", "4096"); const cancelled = [d.tab.discard(), d.form.valuesNow(), d.form.engineId(), d.form.fields.MODEL_FILE ?? null]; choose(); d.type("context", "2048"); const noModel = await apply(); d.form.fields.MODEL_FILE = "m/model.gguf"; d.tab.sync(d.doc);
        delete d.form.saveRecovery; const noSender = await apply(); Object.assign(d.form.held.startRefusal, { version: "later" }); d.form.held.hostId = "later-host"; d.tab.paint(d.doc); d.form.saveRecovery = submit; const failed = [await d.tab.apply(d.doc), d.form.valuesNow()];
        d.form.saveRecovery = async (condition) => { sent.push([...given(), structuredClone(condition)]); const said = BuildEdit.readBy(d.form); Object.assign(d.form.saved, { w1: said.config }); d.form.savedValues.w1 = said.values; IDS.w1 = said.engineId; d.form.held.startRefusal = null; SettingsRun.saved("w1", said); d.form.emit("saved", said, "w1"); return true; }; const applied = [await d.tab.apply(d.doc), d.tab.pending()];
        return { opened, chosen, empty, cancelled, noModel, noSender, failed, applied, sent, plain: d.form.of("save").length, drafts: d.drafts.length };'''),
        {"opened": [True, True, "", None, [False, REFUSED]], "chosen": ["E1", None, True], "empty": [False, REFUSED], "cancelled": [True, None, "", None], "noModel": [False, REFUSED], "noSender": [False, CHANGED],
         "failed": [False, {"context": "2048"}], "applied": [True, False], "sent": [["w1", "E1", "m/model.gguf", {"context": "2048"}, {"id": "w1", "hostId": "h1", "version": "first"}]] * 2, "plain": 0, "drafts": 0},
        "сборка ждёт выбора: айдишник не выбран за человека, видны все настройки; без модели или без значений «Применить» отвечает словами; запись несёт условие, какое было при открытии, и обычным сохранением не подменяется; "
        "отказ оставляет набранное; «Отменить» возвращает к выбору"),
    pin("recovery_ends", flow('''const d = new Desk({ saved: { ...SAVED, w1: {} }, values: { ...VALUES, w1: null } }); d.form.held = { startRefusal: { key: "buildAdoptRefused" } }; d.form.saveRecovery = async () => { throw new Error("sent"); }; d.bind().show("w1"); await tick(); d.tab.pickId("E1", d.doc); d.tab.takeId("E1", d.doc); d.form.fields.MODEL_FILE = "m/model.gguf"; d.type("context", "8192");
        const unknown = [await d.tab.apply(d.doc), d.told_]; d.tab.discard(); d.form.held = null; d.show("c1"); await tick(); d.type("parallel", "3"); d.type("top-p", ""); return [unknown, await d.tab.apply(d.doc), d.form.of("save").length];'''),
        [[False, CHANGED], True, 1], "негодное условие (версии нет) не отправляется; следующая сборка сохраняется обычным путём"),

    # ── «Подробности сборки» ──
    pin("details", flow('''const rows = [{ id: "state", word: "State", html: "<b>stopped</b>" }, { id: "note", word: "Note", html: '<textarea class="nsd-note-input">kept</textarea>' }, { id: "model", word: "Model’s comment", html: "<span>fine for chat</span>" }]; const d = new Desk({ sets: [{ id: "cool", name: "Cool set", source: "owner", values: {} }] });
        d.bind().show("c1", { details: rows, provenance: { id: "cool", takenAt: Date.UTC(2026, 10, 20, 12, 0, 0) / 1000 } }); await tick(); const at = () => { const one = d.room.querySelector('[data-t="cell-settings-details"]'); return one && [one.dataset.tState, seen(one.querySelector(".setting-group-head")), one.querySelectorAll("dl > div").map(seen)]; };
        const folded = at(); d.press('[data-setting-fold="details"]'); const open = at(); const note = d.room.querySelector(".nsd-note-input"); note.value = "typed and not saved"; d.type("context", "8192"); const kept = [d.room.querySelector(".nsd-note-input") === note, note.value]; d.press('[data-setting-fold="details"]'); const again = at()[0]; d.doc.hit("[data-setting-find]").value = "ctx"; d.doc.fire("input", { target: d.doc.hit("[data-setting-find]") }); return [folded, open, kept, again, at()];'''),
        [["folded", "Assembly details", []], ["open", "Assembly details", ["State stopped", "Set Set “Cool set”, taken: 11/20, 12:00 PM.", "Note kept", "Model’s comment fine for chat"]], [True, "typed and not saved"], "folded", None],
        "подробности свёрнуты; открытые говорят состояние, набор, примечание и комментарий модели по порядку; набранное и не сохранённое примечание переживает перерисовку; negative: пока ищут настройку, их нет"),

    # ── заметка о сборке: что набрано и не сохранено (#764) ──
    pin("note_typed", flow('''const d = await NoteDesk.at({ c1: "for the coder", c2: "of the second" }); const plain = d.note, box = d.field; d.writes("for the coder, till Friday"); const typed = d.note, same = d.field === box;
        d.type("context", "8192"); const step = [d.note, d.field === box]; d.show(); const drawn = [d.note, seen(d.room.querySelector(".is-details .setting-group-head"))]; d.fold(); const away = [d.note, seen(d.room.querySelector(".is-details"))]; d.fold(); const back = d.note; d.tab.setValue("context", "32768", d.doc);
        d.show("c2"); await tick(); d.fold(); const other = d.note; d.show("c1"); await tick(); return { plain, typed, same, step, drawn, away, back, other, again: d.note, sent: d.sent };'''),
        {"plain": NOTE_KEPT, "typed": NOTE_TYPED, "same": True, "step": [NOTE_TYPED, True], "drawn": [NOTE_TYPED, "Assembly details"], "away": [None, "Assembly details — not saved yet"], "back": NOTE_TYPED,
         "other": ["Note on the assembly", False, "of the second", None], "again": NOTE_TYPED, "sent": []},
        "набранная заметка: строка названа несохранённой и окрашена, как изменённая настройка; текст остаётся после правки другой настройки, после отрисовки страницы доской, "
        "после свёрнутых и раскрытых подробностей, после другой сборки и обратно; свёрнутые подробности говорят, что в них не сохранено; negative: раскрытые — нет, это говорит строка; у другой сборки — её заметка, на сервер ничего не ушло"),
    pin("note_erased_and_back", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); d.writes(""); d.show(); const erased = d.note; d.writes("for the coder"); const back = d.note; d.writes("for the coder "); d.reads({ c1: "for the coder" });
        return [erased, back, d.note];'''),
        [["Note on the assembly — not saved yet", True, "", None], NOTE_KEPT, ["Note on the assembly", False, "for the coder ", None]],
        "стёртая заметка — тоже правка: поле остаётся пустым и после отрисовки; набрали прежние слова — сохранять нечего; boundary: пробел в конце, за которым будут писать дальше, чтение доски из-под руки не вынимает"),
    pin("note_spaces", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); const keys = (...pressed) => { for (const key of pressed) d.writes(key === "⌫" ? d.field.value.slice(0, -1) : d.field.value + key); return d.note; };
        const space = [keys(" ", "n"), keys("⌫"), keys(..."till")]; d.writes("for the coder"); const enter = [keys("\\n", "n", "⌫"), keys(..."till")]; d.writes("for the coder"); const word = [keys(..." now", "⌫", "⌫", "⌫"), keys(..."till")];
        d.press("[data-cell-note-save]"); await tick(); const saved = [keys(" ", "n", "⌫"), keys(..."Friday")]; keys(" "); d.press("[data-cell-note-save]"); await tick(); return { space, enter, word, saved, again: [d.note, keys("!")], sent: d.sent.map(([, body]) => body.note) };'''),
        {"space": [[NOTE_TYPED[0], True, "for the coder n", None], [*NOTE_KEPT[:2], "for the coder ", None], [NOTE_TYPED[0], True, "for the coder till", None]],
         "enter": [[*NOTE_KEPT[:2], "for the coder\n", None], [NOTE_TYPED[0], True, "for the coder\ntill", None]],
         "word": [[*NOTE_KEPT[:2], "for the coder ", None], [NOTE_TYPED[0], True, "for the coder till", None]],
         "saved": [[*NOTE_KEPT[:2], "for the coder till ", None], [NOTE_TYPED[0], True, "for the coder till Friday", None]],
         "again": [[*NOTE_KEPT[:2], "for the coder till Friday ", None], [NOTE_TYPED[0], True, "for the coder till Friday !", None]], "sent": ["for the coder till", "for the coder till Friday"]},
        "пробел в конце заметки — не правка, но поле его держит: после него набрали букву и стёрли, набрали и стёрли целое слово, нажали Enter вместо пробела, сохранили заметку — следующее слово стоит отдельно"),
    pin("note_spaces_elsewhere", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); d.writes("for the coder n"); d.writes("for the coder "); d.show(); const drawn = d.note; d.reads({ c1: "theirs" }); return [drawn, d.note];'''),
        [[*NOTE_KEPT[:2], "for the coder ", None], [*NOTE_KEPT[:2], "theirs", None]],
        "в поле заметка и пробел, правки нет: отрисовка страницы пробел не вынимает; negative: в другом окне сохранили другую заметку — поле говорит новую"),
    pin("note_elsewhere", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); const box = d.field; d.writes("mine"); d.writes("for the coder"); d.reads({ c1: "theirs, first" }); const followed = [d.note, d.field === box]; box.value = "mine"; box.setSelectionRange(2, 2); d.doc.fire("input", { target: box });
        d.reads({ c1: "theirs, second" });
        const met = [d.note, d.field === box && d.doc.activeElement === box, box.selectionStart, box.getAttribute("aria-describedby") === d.room.querySelector("[data-saved-now]").id]; d.reads({}); const erased = d.note; d.reads({ c1: "mine" });
        return [followed, met, erased, d.note, box.getAttribute("aria-describedby")];'''),
        [[["Note on the assembly", False, "theirs, first", None], True], [["Note on the assembly — not saved yet", True, "mine", "Currently saved: “theirs, second”"], True, 2, True],
         ["Note on the assembly — not saved yet", True, "mine", "Currently saved: no note"], ["Note on the assembly", False, "mine", None], None],
        "ту же заметку сохранили в другом окне: ничего не набрано или набранное вернули к прежнему — поле говорит новые слова; набранное остаётся, каретка — там, где печатают, а строка под полем говорит, что стоит сейчас, — "
        "сразу, хотя страница из-за каретки не перерисована; "
        "стёрли — сказано и это; сохранили те же слова — сохранять больше нечего"),
    pin("note_saved", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); const real = globalThis.fetch; let answer; globalThis.fetch = (...asked) => new Promise((done) => { const reply = real(...asked); answer = () => done(reply); }); const shut = () => d.room.querySelector("[data-cell-note-save]").getAttribute("aria-disabled");
        d.writes("till Friday"); d.press("[data-cell-note-save]"); const button = d.doc.activeElement; const going = [shut(), d.note, button.matches("[data-cell-note-save]")]; d.press("[data-cell-note-save]"); d.reads({ c1: "for the coder" }); const still = shut(); answer(); await tick();
        const saved = [shut(), d.note, d.told_, d.doc.activeElement === button]; d.writes("till Friday, then"); d.press("[data-cell-note-save]"); d.writes("till Friday, then stop"); answer(); await tick(); const later_ = [shut(), d.note]; globalThis.fetch = real; return { going, still, saved, later: later_, sent: d.sent };'''),
        {"going": ["true", ["Note on the assembly — not saved yet", True, "till Friday", None], True], "still": "true", "saved": [None, ["Note on the assembly", False, "till Friday", None], "Note saved", True],
         "later": [None, ["Note on the assembly — not saved yet", True, "till Friday, then stop", None]], "sent": [[True, {"cellId": "c1", "note": "till Friday"}], [True, {"cellId": "c1", "note": "till Friday, then"}]]},
        "«Сохранить заметку» посылает набранное один раз: пока запрос идёт, кнопка погашена и второе нажатие ничего не шлёт, чтение доски её не открывает, а клавиатура остаётся на ней; дописали за это время — новые слова остаются несохранёнными"),
    pin("note_refused", flow('''const d = await NoteDesk.at({ c1: "for the coder" }); const why = async (reply) => { globalThis.__fetchReply = { [NoteDesk.ROUTE]: reply }; d.writes("till Friday"); d.press("[data-cell-note-save]"); await tick();
          return [d.told_, d.note, d.room.querySelector("[data-cell-note-save]").getAttribute("aria-disabled")]; }; const said = [await why({ __status: 500, error: "disk full" }), await why({ __status: 404, error: "no cell c1" })];
        d.doc.body.insertAdjacentHTML("beforeend", '<div data-t="machine-build" data-t-state="cell" data-t-id="c1"><b class="cell-details-name"> Hermes-4 </b></div>'); return [...said, (await why({ __status: 404, error: "no cell c1" }))[0]];'''),
        [["Not saved: disk full", ["Note on the assembly — not saved yet", True, "till Friday", None], None], ["The assembly c1 is deleted.", ["Note on the assembly — not saved yet", True, "till Friday", None], None],
         "The assembly Hermes-4 is deleted."],
        "контроллер отказал: сказано отчего — и сборка названа, как её зовёт блок, а без имени — своим ID —, набранное на месте, кнопку можно нажать снова"),
    pin("note_from_a_blank_line", flow('''const d = await NoteDesk.at({}); d.writes("\\n<b>two</b>"); return /<textarea[^>]*>\\n\\n&lt;b&gt;two&lt;\\/b&gt;<\\/textarea>/.test(d.tab.html("c1"));'''), True,
        "boundary: текст с пустой первой строкой и с разметкой остаётся как набран — первый перевод строки после тега поля браузер съедает, поэтому пишется ещё один"),
    pin("two_more_menus", one('''const tools = new CellDetails({key:"c1",name:"Sample"}).moreHtml();
        const page = new Page(`<section data-cell-details-live data-cell-id="c1"><div class="path">${tools}</div><div class="card">${tools}</div></section>`);
        CELL_DETAILS.bound = false; CELL_DETAILS.bind(page);
        const state=()=>[".path",".card"].map(parent=>[page.hit(parent+" .cwh-menu").hidden,page.hit(parent+" button").getAttribute("aria-expanded")]);
        page.press(".card [data-cell-window-more]"); const card=state();
        page.press(".path [data-cell-window-more]"); const path=state();
        page.press(".path [data-cell-window-more]"); return [card,path,state()];'''),
        [[[True,"false"],[False,"true"]],[[False,"true"],[True,"false"]],[[True,"false"],[True,"false"]]],
        "Each more button opens its own menu, closes the other and toggles its own expanded state."),
    pin("note_from_the_list", flow('''const page = new Page(`<section data-cell-details-live data-cell-id="c1">${new CellDetails({ key: "c1", name: "gemma" }).moreHtml()}</section>`), asked = [], { edit } = CellNote;
        const list = () => [page.hit(".cwh-menu").hidden, page.hit("[data-cell-window-more]").getAttribute("aria-expanded")]; CELL_DETAILS.bound = false; CELL_DETAILS.bind(page); CellNote.bind(page.body, () => {});
        CellNote.edit = (id, refresh, { name }) => { asked.push([id, name]); }; try { page.press("[data-cell-window-more]"); const open = list(); page.press("[data-cell-note]"); return [open, list(), asked]; } finally { CellNote.edit = edit; }'''),
        [[False, "true"], [True, "false"], [["c1", "gemma"]]], "пункт «⋯» «Заметка о сборке…»: вопрос задан один раз, а список закрыт, как после остальных его пунктов"),
    pin("details_by_the_menu", flow('''const d = await Desk.at("c1"); d.tell("c1", { details: [{ id: "state", word: "State", html: "stopped" }] }); await d.line({ ok: true, tokens: ["llama-server"], sources: ["service"], aliases: [""] }); d.room.scrollHeight = 300; const list = d.room.querySelector("[data-setting-list]"); d.doc.placed = (el) => ({ top: el.dataset?.inPlace === "details" ? 700 : 100, bottom: 400, height: 40 });
        d.doc.body.insertAdjacentHTML("beforeend", '<div data-cell-details-live data-cell-id="c1"><button id="more" data-cell-details-command></button></div>'); d.press("#more"); return [d.room.querySelector('[data-t="cell-settings-details"]').dataset.tState, d.room.querySelector("[data-setting-command]").getAttribute("aria-expanded"), d.room.querySelector("[data-setting-list]").scrollTop, d.tab.viewOf("c1").sought];'''),
        ["open", "true", 600, ""], "пункт «⋯» «Команда запуска и подробности» раскрывает команду и подробности и ставит подробности на виду, один раз"),

    # ── свой код модели (#154) ──
    pin("marks_of_a_folder", flow('''STUBS["llama-edit.runnerRegistry"] = () => [{ id:"vllm", modelField:"VLLM_MODEL" }];
        const fields={ RUNNER:"vllm", MODEL_FILE:"Old/Garden/q.gguf", VLLM_MODEL:"Iris/Garden/Other" };
        return [CellSettings.fitModel(fields), CellSettings.fitModel({...fields,VLLM_MODEL:""}), CellSettings.fitModel({MODEL_FILE:fields.MODEL_FILE})];'''),
        ["Iris", "", "Old"], "#772: the settings grid reads the mark of the runner's own model, including a folder and an empty field"),
    pin("code", flow('''const rows = ''' + json.dumps(CODE_ROWS) + ''', state = board.state ?? {}; const builds = { n1: { ...''' + json.dumps(VLLM_FIELDS) + ''' }, n2: { ...''' + json.dumps(VLLM_FIELDS) + ''', VLLM_MODEL: "own/none" }, n3: { ...''' + json.dumps(VLLM_FIELDS) + ''', VLLM_MODEL: "own/unread" } };
        board.setState({ models: rows, artifacts: [], paths: { modelsDir: "" } }); STUBS["llama-edit.runnerRegistry"] = () => REGISTRY.map((one) => (one.id === "vllm" ? { ...one, modelField: "VLLM_MODEL", roleFields: ''' + json.dumps(RUNNERS["vllm"]["roleFields"]) + ''' } : one)); Object.assign(IDS, { n1: "E2", n2: "E2", n3: "E2" });
        const code = (d) => says(d.room).filter(({ state }) => ["needs", "trusted", "unknown"].includes(state)).map(({ words, state, tone, press }) => [state, tone, press]); const out = {};
        for (const [name, values] of [["values", {}], ["fields", null]]) { const d = new Desk({ saved: { ...SAVED, ...builds }, values: { ...VALUES, n1: values, n2: values, n3: values } }); d.bind(); out[name] = []; for (const key of ["n1", "n2", "n3"]) { d.show(key, { engine: "vllm" }); await tick(); await tick(); out[name].push(code(d)); }
          d.show("n1"); await tick(); d.press("[data-cell-settings-trust]"); d.tab.sync(d.doc); out[name].push([code(d), d.form.valuesNow(), d.form.of("set"), d.form.read().TRUST_REMOTE_CODE ?? null]); d.yes = true; d.tab.discard(); d.show("n1", { shut: "bvShutStart" }); out[name].push(code(d)); }
        return out;'''),
        {"values": [[["needs", "is-warn", TRUST]], [], [["unknown", "", TRUST]], [[["trusted", "is-good", ""]], {"trust-model-code": True}, [], None], [["needs", "is-warn", ""]]],
         "fields": [[["needs", "is-warn", TRUST]], [], [["unknown", "", TRUST]], [[["trusted", "is-good", ""]], None, [["set", "TRUST_REMOTE_CODE", "1"]], "1"], [["needs", "is-warn", ""]]]}, "у модели свой код на Python: первая строка просит доверия и даёт кнопку; нажали — сказано, что код выполнится; сборка на значениях пишет доверие значением алиаса, сборка на полях — полем; никто не читал, есть ли код, — так и сказано; negative: кода нет — строки нет; менять нельзя — кнопки нет"),

    # ── чужое сохранение, пока здесь правят (#750) ──
    pin("met", flow('''const d = await Desk.at("c2"); d.read(); d.type("context", "8192"); d.form.savedValues.c2 = { context: "65536", parallel: "4" }; d.read(); await tick(); const row = [read(d.room, "context").slice(0, 2), read(d.room, "parallel").slice(0, 2), bar(d).words, d.lines.at(-1).values]; d.press("[data-cell-window-discard]"); return [row, read(d.room, "context").slice(0, 2), bar(d).words];'''),
        [[["8192", MET_SAVED + "65 536"], ["4", brief("parallel")], "Not applied: Context window.", {"context": "8192", "parallel": "4"}], ["65 536", brief("context")], ""],
        "другой человек сохранил своё число, пока здесь правят то же: строка говорит, что сохранено сейчас; что не правили — встало само; команду спрашивают заново, о том, что сохранило бы «Применить»; «Отменить» показывает сохранённое"),
    pin("met_id", flow('''const d = await Desk.at("c2"); d.read(); d.tab.takeId("E5", d.doc); IDS.c2 = "E2"; d.read(); const say = says(d.room).at(-1); return [say.words, say.tone, bar(d).words];'''),
        [f"Engine ID: {MET_SAVED}E2", "is-warn", "Not applied: Engine ID E5."], "и айдишник: выбран здесь один, сохранён другим человеком другой — это сказано первой строкой карточки"),

    # ── что рисует страница поверх разметки ──
    pin("bar_as_the_browser_has_it", flow('''const name = "Requests' limit"; const answer = { ...ANSWER, aliases: ANSWER.aliases.map((alias) => (alias.id === "parallel" ? { ...alias, name } : alias)) }; const d = await Desk.at("c1", { answer }); d.type("parallel", "9"); const slot = d.foot, button = slot.querySelector("[data-cell-window-apply]"); const words = bar(d).words; slot.innerHTML = slot.innerHTML; const own = slot.querySelector("[data-cell-window-apply]");
        d.read(); return [words, own !== button, slot.querySelector("[data-cell-window-apply]") === own];'''),
        ["Not applied: Requests' limit. Top-p — Out of range: 0–1.", True, True], "строка с апострофом в имени не переписывается каждым чтением доски: страница сравнивает её так, как её пишет браузер"),
    pin("picker_in_sight", flow('''const d = await Desk.at("c1"); d.room.scrollHeight = 300; const list = () => d.room.querySelector("[data-setting-list]"); list().scrollTop = 500; d.doc.placed = (el) => ({ top: el.dataset?.inPlace === "picker" ? -400 : 100, bottom: 400, height: 40 }); d.press("[data-cell-settings-picker]"); const opened = list().scrollTop; list().scrollTop = 500; d.press('[data-cell-settings-pick="E5"]'); return [opened, list().scrollTop, trial(d.room).state];'''),
        [0, 0, "unknown"], "список айдишников открывается на виду, как бы далеко ни пролистали таблицу; проба айдишника — тоже: её слова и «Взять» стоят над списком"),
    pin("command_asked", flow('''const asked = [], lines = new CellLines({ ask: async (...said) => { asked.push(said[2]); return said[2] === "E9" ? Promise.reject(new Error("no answer")) : { ok: true, tokens: [], aliases: [] }; }, now: () => clock }); let clock = 0, drawn = 0; const build = (id) => CellLines.build({}, "h1", id), go = (id) => lines.follow("c1", build(id), () => { drawn += 1; });
        const burst = [go("E1"), go("E2"), go("E3"), go("E3")]; await tick(); const once = [asked.splice(0), drawn, go("E3")]; go("E9"); await tick(); const lost = [lines.said("c1").state, go("E9")]; clock = CellLines.PATIENCE; const later_ = go("E9"); await tick(); return [burst, once, lost, later_, asked];'''),
        [[True, True, True, False], [["E3"], 1, False], ["unavailable", False], True, ["E9", "E9"]],
        "число едет по ползунку — спрашивают один раз, о последнем; тот же вопрос второй раз не задают; не ответили — спрашивают снова через 15 с, а не каждой перерисовкой"),
]


def markup_checks():
    """What the step needs of the page's one editor, read from static/index.html and form.css: [message, holds]."""
    markup = (ROOT / "static" / "index.html").read_text(encoding="utf-8")
    outside = Editor.outside(markup)
    yield ("всё, что открывал диалог, живёт в одном узле #cellEditor, который шаг ставит себе" + (f"; вне узла осталось: {', '.join(outside)}" if outside else ""), not outside)
    copies = Editor.copies(markup)
    yield (f"копий настроек у сборки нет: ни их списка, ни строки над ним (#772; в редакторе стоит: {', '.join(copies) or 'ничего'})", not copies)
    panel = PanelFields.of(markup)
    unnamed = [(name, word) for name, word in panel if word != name]
    yield ("каждое поле панелей vLLM, Strata, Basalt и GR00T стоит в элементе со своим data-field: правило шага прячет его у сборки на значениях, если поля нет в serviceFields "
           f"(полей {len(panel)}, без своего имени: {unnamed})", len(panel) >= 20 and not unnamed)
    box = {}
    for selector, said in CssRules.rules((ROOT / "static" / "css" / "form.css").read_text(encoding="utf-8")):
        if selector == ".runner-field":
            box.update(said)
    yield (f"элемент `.runner-field`, что называет поле панели, не занимает места: панель раскладывает подписи и поля, как до него (получено {box})", box == {"display": "contents"})


def main():
    words = {"__TABLE__": TABLE, "__ON_E5__": ON_E5, "__SERVICE__": SERVICE, "__LLAMA_ROLES__": RUNNERS["llama-server"]["roleFields"], "__SEAMLESS_ROLES__": RUNNERS["seamless"]["roleFields"]}
    preamble = PREAMBLE
    for name, said in words.items():
        preamble = preamble.replace(name, json.dumps(said))
    failed = js_run("cell-settings", "_tmp_cell_settings.mjs", preamble, PINS, stubs="command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling")
    for message, holds in markup_checks():
        print(f"  {'ok  ' if holds else 'FAIL'} {message}")
        failed = failed or not holds
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
