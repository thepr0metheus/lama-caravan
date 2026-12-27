#!/usr/bin/env python3
"""Value snapshot: a model that loads with its own Python code, on the machine page (issue #154).

openbmb/MiniCPM-o-4_5-awq names the classes of its own code under `auto_map` in its config.json, and vLLM refused to load it — «contains
custom code which must be executed to correctly load the model» — in the cell's log, after the start. The controller reads the fact
(rust/crates/admin/src/models/checkpoints.rs `custom_code`, the rows' `customCode`) and refuses such a start while the assembly does not
trust the code (rust/crates/admin/src/domain/own_code.rs). The page's copy of that rule (static/js/model-code.js ModelCode) and the
controller's run ONE table of cases, contract/model_code.json (the controller's half: rust/crates/admin/tests/contract.rs).

Pinned by value, each claim with its negative:
  * every case of the table's `start`, on the registry rows the controller serves (contract/controller.json);
  * what a library row says: true, false, and not known for a row that says nothing or a word that is no boolean; the trust field of a
    runner, none for one that carries no trust; what the Settings step says in each state;
  * the library's builds carry the fact (MachineModels.build), the quant card picked keeps it;
  * the Settings step of the launch builder: the warning with the trust offered beside it while the start would be refused, the trust
    written by the operator's press alone — the launch carries no trust before it, nor the caravan's defaults — and the quiet line after
    it; a model nobody read said as not known, with the offer; nothing for a model that names no code or an engine that carries no trust;
    the offer disabled with the rest of a locked assembly;
  * the last gate of a start, before anything is saved (MachineBuild.refusal, LaunchTarget): the controller is not asked for the assembly and
    nothing is made; negative: a launch that trusts the code goes on;
  * a launch laid on its place without the trust (issue #703), on the page wired as main.js wires it: one warning beside its card with the
    press that trusts the code in it, the same few words at the left and at the Power, which is shut, and nobody asked. The press keeps the
    lock and the place and has the forecast asked again; the start's request carries the trust — of a card just laid, of parts applied, of a
    card moved after that. The words of every refusal there follow the page's language. No alias holds the trust: the reason stands in place
    of the press. Nothing but the press turns it on, and a press during the start changes nothing;
  * the cell the machine keeps of the launch (issue #110) is started as the plan's Start saves it (#651 step 5, LaunchTarget `build`):
    its build goes to the start — its values kept —, what the plan leaves unwritten said before the question; a build refused, or one
    that could not be read, is said, and nothing starts;
  * a saved assembly asks the same rule of the model its config names (issue #167, ModelCode.ofConfig): its row among the artifacts says
    whether it loads with its own code, a name no row is (another folder, an HF repo id) is not known and refuses nothing, and the words
    that say there is no start — the ▶'s and the controller's answer — are one key with the model and the trust's field in them.

The modules are loaded FOR REAL with the i18n stub (the English words, and each language's own where a case speaks it).

Run: python3 scripts/test_js_model_code.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const en = (await import("../static/js/i18n/en.js")).default;
// The words of the language the page speaks now: English, until a case speaks another (`speak`).
const speech = { table: en };
const say = (key, vars = {}, table = speech.table) => String(table[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => vars[name] ?? `{${name}}`);
globalThis.__stubReturns = { "i18n.fieldHelp": (field) => en.fieldHelp[field], "i18n.t": (key, vars) => say(key, vars) };
const { ModelCode } = await import("../static/js/model-code.js");
const { AliasRoles } = await import("../static/js/alias-roles.js");
const { MachineModels } = await import("../static/js/machine-models.js");
const { MachineBuild } = await import("../static/js/machine-build.js");
const { LaunchTarget } = await import("../static/js/launch-target.js");
const { Page, seen } = await import("./_js_dom.mjs");
const table = __TABLE__;
const registry = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners;
(await import("../static/js/state.js")).setState({ config: {}, runners: registry, models: [], artifacts: [], paths: {} });
const runner = (id) => registry.find((row) => row.id === id);
const pass = [];
const pin = (cond, why) => { assert.ok(cond, why); pass.push(why); };
const eq = (got, want, why) => { assert.deepEqual(got, want, why + ` (got ${JSON.stringify(got)})`); pass.push(why); };

// ── the start's rule: the controller's table, case by case ──
for (const row of table.start) eq(new ModelCode(row.customCode, runner(row.runner), row.config).refused, row.refused, `contract: ${row.say}`);

// ── the fact, the field, the words ──
eq([{ customCode: true }, { customCode: false }, {}, { customCode: "true" }, { customCode: 1 }, null, undefined].map((row) => ModelCode.need(row)),
   [true, false, null, null, null, null, null], "a row says true or false; one that says nothing, or a word, or a figure, is not known");
eq(["vllm", "llama-server", "minicpm-omni"].map((id) => ModelCode.field(runner(id))).concat(ModelCode.field(null)), ["TRUST_REMOTE_CODE", "", "", ""],
   "the trust is the field of the meaning vLLM carries; negative: llama.cpp and a launcher of its own carry none");
const state = (need, id, trust) => new ModelCode(need, runner(id), trust === undefined ? {} : { TRUST_REMOTE_CODE: trust }).state;
eq([state(true, "vllm"), state(true, "vllm", "1"), state(null, "vllm"), state(null, "vllm", "0"), state(null, "vllm", "on"), state(false, "vllm"),
    state(false, "vllm", "1"), state(true, "llama-server"), state(true, "minicpm-omni")],
   ["needs", "trusted", "unknown", "unknown", "", "", "", "", ""],
   "the Settings step: needs and refused, trusted, not known; negative: nothing for a trusted unknown, a model of no code, an engine of no trust");

// ── the library's builds carry it ──
eq([MachineModels.build({ path: "M/o/AWQ", customCode: true }).customCode, MachineModels.build({ path: "M/o/BF16", customCode: false }).customCode,
    MachineModels.build({ path: "M/o/Q4/m.gguf" }).customCode, MachineModels.build({ path: "M/o/X", customCode: "yes" }).customCode],
   [true, false, null, null], "a build says what its row says of the model's own code, and a row that says nothing is not known");

// ── a saved assembly asks the same rule of the model its config names (issue #167) ──
// The library's rows for checkpoint folders live in the artifacts list (rust/crates/admin/src/models/checkpoints.rs `st_artifacts`), and a
// saved vLLM assembly names its model by VLLM_MODEL — its place among the models, or a path under them, or an HF repo id fetching itself.
const artifacts = [{ path: "M/o/AWQ", customCode: true }, { path: "M/o/BF16", customCode: false }];
const codeOf = (model, trust, dir) => {
  const found = ModelCode.ofConfig({ RUNNER: "vllm", VLLM_MODEL: model, ...(trust ? { TRUST_REMOTE_CODE: trust } : {}) },
    runner("vllm"), [], artifacts, dir || "");
  return found && [found.need, found.refused, found.field];
};
eq([codeOf("M/o/AWQ"), codeOf("M/o/AWQ", "1"), codeOf("M/o/BF16"), codeOf(`elsewhere/M/o/AWQ`),
    codeOf("/srv/models/M/o/AWQ", undefined, "/srv/models/"), codeOf("/srv/models/M/o/AWQ", undefined, ""),
    codeOf("nvidia/Qwen3.6-27B-NVFP4"), codeOf(""),
    ModelCode.ofConfig({ RUNNER: "llama-server", MODEL_FILE: "M/o/AWQ" }, runner("llama-server"), [], artifacts)],
   [[true, true, "TRUST_REMOTE_CODE"], [true, false, "TRUST_REMOTE_CODE"], [false, false, "TRUST_REMOTE_CODE"], [null, false, "TRUST_REMOTE_CODE"],
    [true, true, "TRUST_REMOTE_CODE"], [null, false, "TRUST_REMOTE_CODE"], [null, false, "TRUST_REMOTE_CODE"], null, null],
   "a saved assembly's model: its row among the artifacts says whether it loads with its own code, and the start is refused until the trust is on — "
   + "trusted, or a model that names none, refuses nothing; a name no row is (another folder, an HF repo id, no model at all) is not known and refuses "
   + "nothing, as it is for the controller; a path under the models finds the row by its place, and where the page does not know the models folder it "
   + "is not known (no guessing); negative: a runner that carries no trust asks nothing of the library");
// The words both ways the refusal is met say — the ▶ the page withholds and the answer of a start that was asked anyway — are one key.
const refused = ModelCode.ofConfig({ RUNNER: "vllm", VLLM_MODEL: "M/o/AWQ" }, runner("vllm"), [], artifacts);
const trusted = ModelCode.ofConfig({ RUNNER: "vllm", VLLM_MODEL: "M/o/AWQ", TRUST_REMOTE_CODE: "on" }, runner("vllm"), [], artifacts);
eq([refused.refusal("MiniCPM-o-4_5-awq"), trusted.refusal("MiniCPM-o-4_5-awq")],
   [en.startCodeRefused.replace("{model}", "MiniCPM-o-4_5-awq").replace("{field}", "TRUST_REMOTE_CODE"), ""],
   "why there is no start names the model and the field of the trust, and says nothing at all where nothing refuses it");

// ── the Settings step of the launch builder ──
// The aliases as GET /api/aliases says them (#651 step 5.4c): vLLM's engine ID starts from alias commands, and the trust of a model's own
// code is the value of the alias that holds the role there — no dictionary of meanings stands behind the step.
const { AliasCatalogReader } = await import("../static/js/build-values.js");
const ALIASES = {
  groups: [{ id: "run", label: "Run" }], unread: 0,
  aliases: [{ id: "u-trust", name: "Trust the model's code", comment: "", group: "run", place: 1, role: AliasRoles.TRUST_MODEL_CODE,
              template: { type: "boolean" }, commands: { E3: { on: ["--trust-remote-code"], off: [] } } },
            { id: "u-window", name: "Window", comment: "", group: "run", place: 2, role: AliasRoles.CONTEXT,
              template: { type: "number", integer: true, min: 0 }, commands: { E1: { words: ["--ctx-size", "{v}"] }, E3: { words: ["--max-model-len", "{v}"] } } }],
  roles: [{ id: AliasRoles.TRUST_MODEL_CODE, holder: "u-trust" }, { id: AliasRoles.CONTEXT, holder: "u-window" }],
  engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true, serviceFields: ["RUNNER", "MODEL_FILE"] },
              { number: "E3", engine: "vllm", fromCommands: true, serviceFields: ["RUNNER", "VLLM_MODEL"] }],
};
AliasCatalogReader.PAGE.data = ALIASES;
const rows = ["vllm", "llama-server"].map(runner);
const files = { needs: "MiniCPM-o-4_5-awq/openbmb/AWQ", none: "MiniCPM-o-4_5-awq/openbmb/BF16", unknown: "MiniCPM-o-4_5-awq/openbmb/FP8" };
const line = { name: "MiniCPM-o-4_5-awq", launches: [], window: { hi: 0 },
  builds: [MachineModels.build({ path: files.needs, sizeGb: 4.1, customCode: true }), MachineModels.build({ path: files.none, sizeGb: 16, customCode: false }),
           MachineModels.build({ path: files.unknown, sizeGb: 8 })] };
line.files = line.builds.map((build) => build.file);
// A launch on the engine's ID of this catalog (issue #720: the build window picks an engine ID): vLLM's E3, llama.cpp's E1.
const built = (engine, file) => {
  const b = new MachineBuild(); b.read = "read"; b.warnings = {}; b.defaults = () => ({ TRUST_REMOTE_CODE: "1" });
  b.panel.deps.admin = () => true;
  b.html(line, "box", { runners: { rows, gate: () => ({ ok: true }) } });
  assert.ok(b.pick("engine", ALIASES.engineIds.find((row) => row.engine === engine).number) && b.pick("quant", file));
  return b;
};
// The «Settings» step (launch-settings-step.js, #752), and its line about the model's own code: null where nothing is said of it.
const step = (b) => new Page(b.panel.html());
const notice = (b) => {
  const at = step(b).querySelector('[data-t="machine-build-model-code"]'), press = at?.querySelector("button");
  return at && { state: at.dataset.tState, role: at.getAttribute("role"), words: seen(at.querySelector("span")), press: press ? [seen(press), press.dataset.t, press.dataset.launchTrust] : null };
};
const row = (b, id) => { const at = step(b).querySelector(`[data-launch-field="${id}"]`); return at && seen(at.querySelector('.sr-field [aria-pressed="true"]')); };
const offered = [en.pmTrustModelCode, "machine-build-trust-code", "u-trust"];
const says = (state, press) => ({ state, role: state === "needs" ? "alert" : "status", press,
  words: en[{ needs: "bvCodeNeeds", trusted: "bvCodeTrusted", unknown: "launchCodeUnknown" }[state]].replaceAll("{engine}", "vLLM") });
{
  const b = built("vllm", files.needs);
  eq(b.held.quant.customCode, true, "the quant card picked keeps what its build says");
  eq(notice(b), says("needs", offered),
     "the Settings step warns that the model loads with its own code and that vLLM refuses the start until the assembly trusts it; the trust is offered beside "
     + "the warning, as the value of the alias that holds the trust on vLLM's engine ID");
  eq([b.launch().fields.TRUST_REMOTE_CODE, b.launch().values["u-trust"], b.application().values["u-trust"]], [undefined, undefined, undefined],
     "negative: the page turns nothing on by itself — not the caravan's defaults, which say 1 here");
  eq([b.pick("params", "defaults"), b.launch().values["u-trust"], b.launch().fields.TRUST_REMOTE_CODE], [true, undefined, undefined],
     "negative: the caravan's card of defaults, picked, carries no trust either: the caravan's defaults are llama.cpp's, by their roles");
  b.unpick("params");
  const refused = b.refusal({ RUNNER: "vllm", VLLM_MODEL: files.needs, TRUST_REMOTE_CODE: "" });
  pin(refused === en.launchCodeRefused.replace("{engine}", "vLLM"), "the last gate refuses the start before anything is saved, in the words of the warning");
  pin(b.refusal() !== "", "the launch on values is refused by its own values too: no value of the trust says it");
  pin(b.panel.clicked({ target: step(b).hit("[data-launch-trust]") }), "the offer is a press of the panel's");
  eq([b.launch().values["u-trust"], b.launch().laid?.[AliasRoles.TRUST_MODEL_CODE], b.launch().fields.TRUST_REMOTE_CODE], [true, "true", undefined],
     "the press writes the trust into the launch as the value of its alias, as a value the operator sets; no field of it");
  eq(notice(b), says("trusted", null), "trusted: a quiet line says the code will run, and nothing is offered twice");
  eq(row(b, "u-trust"), en.bvOn, "the trust stands among the settings, where it is turned off or taken out");
  eq([b.refusal(), b.refusal({ RUNNER: "vllm", VLLM_MODEL: files.needs, TRUST_REMOTE_CODE: "1" })], ["", ""],
     "negative: a start that trusts the code is not refused — by the launch's values, or by a field");
  b.edit("u-trust", false);
  pin(notice(b).state === "needs" && b.refusal() !== "", "turned off again, the warning and the refusal are back");
}
{
  const b = built("vllm", files.unknown);
  eq(notice(b), says("unknown", offered), "a model whose config.json nobody read is said not known — never as one that needs no code — with the offer");
  eq(b.refusal({ TRUST_REMOTE_CODE: "" }), "", "negative: not known refuses no start: the page does not guess");
}
eq([notice(built("vllm", files.none)), notice(built("llama-server", files.needs))], [null, null],
   "negative: nothing is said of a model that names no code, nor on an engine that carries no trust");
eq(built("llama-server", files.needs).refusal({}), "", "negative: an engine that carries no trust refuses nothing");
{
  AliasCatalogReader.PAGE.data = { ...ALIASES, roles: [{ id: AliasRoles.TRUST_MODEL_CODE, holder: null }] };
  const b = built("vllm", files.needs);
  eq(notice(b), says("needs", null),
     "an engine ID where no alias holds the trust still says the warning, and offers no press that would write nothing");
  AliasCatalogReader.PAGE.data = ALIASES;
}
{
  const b = built("vllm", files.needs);
  b.assembly.fix(b.launch());
  eq(notice(b), says("needs", null), "a locked assembly says the same, with nothing to press: released, it offers the trust");
  pin(b.refusal({ TRUST_REMOTE_CODE: "" }) !== "", "and its Power is refused all the same");
}

// ── the Power: refused before the controller is asked and anything saved ──
{
  const asked = [], said = [];
  const target = (refused) => new LaunchTarget({
    launch: () => ({ host: "box", runner: "vllm", file: files.needs, name: "M", fields: {} }),
    config: async () => ({ config: { RUNNER: "vllm", VLLM_MODEL: files.needs }, cacheModels: false }),
    same: async (hostId, config) => { asked.push(config); return { cellId: null }; },
    map: () => ({ node: {}, launch: {}, planQuestion: () => "start?" }), seen: () => null, notify: (words) => said.push(words), refused });
  eq([await target(() => "refused for its code").of({}), asked.length, said], [null, 0, ["refused for its code"]],
     "a launch refused for its model's own code is said, and the controller is not asked for its assembly: nothing is made");
  const goes = await target(() => "").of({});
  eq([goes?.makeOn, asked.length], ["box", 1], "negative: a launch nothing refuses goes on to the controller's word");
  eq((await new LaunchTarget({ launch: () => ({ host: "box" }), config: async () => ({ config: {} }), same: async () => ({ cellId: null }),
       map: () => ({ node: {}, launch: {}, planQuestion: () => "" }), seen: () => null, notify: () => {} }).of({}))?.makeOn, "box",
     "negative: a target given no refusal refuses nothing");
  // A launch on values is refused by its values: the refusal reads the role words laid on the config (`view`, launch-config.js), never
  // the config the save sends, which keeps the service fields alone (#651 step 5.4c, R2) and says no trust.
  const read = [];
  const viewed = new LaunchTarget({
    launch: () => ({ host: "box", runner: "vllm", file: files.needs, name: "M", fields: {} }),
    config: async () => ({ config: { RUNNER: "vllm" }, view: { RUNNER: "vllm", [AliasRoles.KEY]: { [AliasRoles.TRUST_MODEL_CODE]: "true" } },
                           cacheModels: false }),
    same: async () => ({ cellId: null }), map: () => ({ node: {}, launch: {}, planQuestion: () => "start?" }), seen: () => null,
    notify: () => {}, refused: (config) => { read.push(config); return config[AliasRoles.KEY]?.[AliasRoles.TRUST_MODEL_CODE] === "true" ? "" : "refused"; } });
  eq([(await viewed.of({}))?.makeOn, read.map((config) => Object.hasOwn(config, AliasRoles.KEY))], ["box", [true]],
     "#651 step 5.4c: the trust a launch on values says in its values is read where its role words are laid — the start goes on");
}

// ── the launch made on the machine: saved with the builder's values (#651 step 5.4c) ──
{
  const asked = [], said = [];
  const made = (filled) => new LaunchTarget({
    launch: () => ({ host: "box", runner: "llama-server", file: files.none, name: "M", fields: {} }),
    config: async () => filled, same: async (hostId, config, values) => { asked.push([config, values ?? null]); return { cellId: null }; },
    map: () => ({ node: { box: 1 }, launch: {}, planQuestion: () => "make it?" }), seen: () => null, notify: (words) => said.push(words) });
  // The build as the save sends it, the plan's fields laid over it: the cards' role in its values (PlannedBuild.laid).
  const planned = { refusal: "", values: { context: "8192" }, asked: (fields, question) => `not written: ${Object.keys(fields)}. ${question}`,
                    laid: (fields) => ({ config: { RUNNER: "llama-server" }, values: { context: "8192", main: fields.MAIN_GPU }, unwritten: [] }) };
  const got = await made({ config: { RUNNER: "llama-server" }, cacheModels: false, values: { context: "8192" }, build: planned })
    .of({ fields: { MAIN_GPU: "1" } });
  eq([got?.makeOn, got?.build === planned, got?.question, asked, said],
     ["box", true, "not written: MAIN_GPU. make it?", [[{ RUNNER: "llama-server" }, { context: "8192", main: "1" }]], []],
     "the launch made on the machine goes with the build the builder placed its values in; the controller is asked of the assembly the "
     + "save sends, the plan laid over it (the reader's Important 1 on !1149); what the plan leaves unwritten is said before the question");
  asked.length = 0;
  eq([await made({ config: { RUNNER: "llama-server" }, cacheModels: false, values: { context: "8192" },
                   build: { refusal: "the row of llama-server is not read" } }).of({ fields: {} }), asked, said],
     [null, [], ["the row of llama-server is not read"]],
     "a launch build the plan cannot be laid over is refused in words, before the controller is asked, and nothing starts");
  said.length = 0;
  const onFields = await made({ config: { RUNNER: "vllm" }, cacheModels: false }).of({ fields: {} });
  eq([onFields?.makeOn, onFields?.build ?? null, onFields?.question, asked, said], ["box", null, "make it?", [[{ RUNNER: "vllm" }, null]], []],
     "negative: a launch on fields is asked and saved by its fields alone, under the plan's own question");
}

// ── the kept cell of the launch: started as the plan's Start saves it (#651 step 5) ──
{
  const said = [], read = [];
  const kept = { cellId: "c5e6f7a8b", phase: "stopped", slotConfig: { MODEL_FILE: files.none, RUNNER: "llama-server", CTX_SIZE: "8192" }, slotValues: { "u-window": "16384" } };
  const reuse = (build) => new LaunchTarget({
    launch: () => ({ host: "box", runner: "llama-server", file: files.none, name: "M", fields: {} }),
    config: async () => ({ config: { RUNNER: "llama-server" }, cacheModels: false }), same: async () => ({ cellId: "c5e6f7a8b" }),
    map: () => ({ node: { box: 1 }, launch: {}, cells: new Map([[kept.cellId, { modelWord: files.none }]]), sameQuestion: () => "start the kept one?" }), seen: (id) => (id === "c5e6f7a8b" ? kept : null),
    notify: (words) => said.push(words), build });
  const planned = { refusal: "", asked: (fields, question) => `not written: ${Object.keys(fields)}. ${question}` };
  const got = await reuse(async (server, id) => { read.push([server.slotValues, id]); return planned; }).of({ fields: { MAIN_GPU: "1" } });
  eq([got?.reuse, got?.build === planned, "config" in (got || {}), got?.question, read, said],
     ["c5e6f7a8b", true, false, "not written: MAIN_GPU. start the kept one?", [[{ "u-window": "16384" }, "c5e6f7a8b"]], []],
     "the kept cell starts as its build is saved — its values with it, read off its row —, what the plan leaves unwritten said before "
     + "the question; negative: no config of the row stands in for the build");
  said.length = 0;
  eq([await reuse(async () => ({ refusal: "c5e6f7a8b stands on its fields" })).of({ fields: {} }), said], [null, ["c5e6f7a8b stands on its fields"]],
     "a kept build the plan cannot be laid over is refused in words, and nothing starts");
  said.length = 0;
  eq([await reuse(async () => { throw new Error("no registry"); }).of({ fields: {} }), said], [null, ["no registry"]],
     "a kept build that could not be read is said, and nothing starts");
}

// ── the warning beside the placed assembly, and the one press in it (issue #703) ──
// The machine page as main.js wires it around the real builder: the plan of the map, the editor of the parts (MachineTrain), the reading of
// the kept copy (LaunchTarget, LaunchGroup) and the plan's Start. The controller is a stand-in that writes down all it is asked and answers
// when told to (`settled`). The operator's side is read off the drawing: its text, and its presses by the name each one has.
const { LaunchConfig } = await import("../static/js/launch-config.js");
const { LaunchGroup } = await import("../static/js/launch-target.js");
const { MachinePlan, MachinePlanStart } = await import("../static/js/machine-plan.js");
const { OnDemand } = await import("../static/js/on-demand.js");
const { PlacesAsk } = await import("../static/js/places-ask.js");
const GIB = 2 ** 30;
const tables = { en };
for (const id of ["zh", "es", "de", "ru", "ar"]) tables[id] = (await import(`../static/js/i18n/${id}.js`)).default;
const speak = (id) => { speech.table = tables[id]; globalThis.__stubSetters["i18n.lang"](id); };
const decoded = (html) => html.replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
const read = (html) => decoded(html.replace(/<[^>]*>/g, " ")).replace(/\s+/g, " ").trim();
const times = (text, words) => text.split(words).length - 1;

class Desk {
  static ALIASES = { ...ALIASES, aliases: [...ALIASES.aliases, { id: "u-wave", name: "Experts in RAM", comment: "", group: "run", place: 3,
    template: { type: "number", integer: true, min: 0 }, commands: { E3: { places: { ram: ["--experts-in-ram", "{v}"] } } } }] };

  constructor({ file = files.needs, aliases = Desk.ALIASES, rows = registry, sets = [], set = "", same = () => ({ cellId: null }) } = {}) {
    Object.assign(this, { rows, html: "", questions: [], asked: [], sames: [], saved: [], acted: [], said: [], heard: [] });
    AliasCatalogReader.PAGE.data = aliases;
    const panel = { querySelector: () => null, querySelectorAll: () => [] };
    this.doc = { addEventListener: (type, hear) => this.heard.push([type, hear]), querySelectorAll: () => [],
                 querySelector: (selector) => (selector === "[data-machine-train]" ? panel : null) };
    const node = this.node = { id: "box", online: true, servers: [], cpu: { ram: { totalGb: 64 } },
                   gpus: [0, 1].map((index) => ({ index, memoryTotalMiB: 24576, memoryFreeMiB: 20480 })) };
    const plan = this.plan = new MachinePlan();
    const b = this.b = new MachineBuild();
    Object.assign(b, { read: "read", warnings: {}, sets });
    const redraw = () => this.draw();
    const config = async (launch) => LaunchConfig.of(launch, { ...LaunchConfig.deps(), runners: () => rows, rowOf: () => undefined, defaults: () => ({}) });
    // The caravan's defaults say the trust here: they are nobody's press, and turn nothing on.
    b.bind(this.doc, { plan, config, redraw, admin: () => true, trainNode: () => node, defaults: () => ({ TRUST_REMOTE_CODE: "1" }),
      write: (path, body) => new Promise((done) => {
        // The step «Place» asks what each place holds (issue #753): a question of its own, not counted among the plan's.
        if (path !== PlacesAsk.PATH) this.asked.push(body);
        this.questions.push(() => done(path === PlacesAsk.PATH ? Desk.places(body) : Desk.train(body)));
      }) });
    const target = new LaunchTarget({ launch: () => b.launch(), config, seen: () => null, notify: (words) => this.said.push(words),
      same: async (host, one, values) => { this.sames.push(values); return same(); }, refused: (one) => b.refusal(one),
      map: () => ({ node, launch: {}, planQuestion: () => "start it?" }) });
    const demand = { admin: () => true, read: () => ({ answer: { groups: [] } }), groups: () => OnDemand.of({ groups: [] }), refresh: async () => true };
    b.launchGroup = new LaunchGroup({ demand, redraw, confirm: async () => true, match: (one, notify) => target.match(one, notify) });
    new MachinePlanStart({ save: async (body) => { this.saved.push(body); return { ok: true, cellId: "c3f9a02b1" }; }, phase: async () => "starting",
                           act: async (cellId, action) => { this.acted.push(action); return true; } })
      .bind(this.doc, { plan, redraw, notify: (words) => this.said.push(words), target: async (one) => {
        const made = b.train.ready(one) ? await target.of(one) : null;
        return made && b.launchGroup.allow(one, made);
      } });
    this.draw();
    assert.ok(b.pick("engine", "E3") && b.pick("quant", file) && (!set || b.pick("params", set)), "the condition of these pins: the launch stands");
    assert.ok(b.fix(), "the condition of these pins: it is locked");
  }

  /** The controller's plan of the parts, by its protocol: the config and the values it was asked with come back with what a gesture moved. */
  static train(body) {
    const moved = body.placement || {};
    const card = moved.kind === "model" ? moved.cards[0] : body.config.trainLayout?.card ?? 0;
    const values = moved.kind === "part" ? { ...body.values, [moved.aliasId]: { place: moved.place, value: moved.value } } : body.values;
    return { parts: [{ kind: "part", aliasId: "u-wave", name: "Experts in RAM", bytes: GIB, now: { place: "ram" }, places: [{ place: "ram", may: true }] }],
      train: { engineId: body.engineId, config: { ...body.config, trainLayout: { card } }, values, changes: [], ramShortGiB: 0,
        layout: { cards: [card], primary: card, mode: "layer", modes: [], shares: [1] },
        memory: { modelBytes: 4 * GIB, ramWeightsBytes: GIB, ramCacheBytes: 0,
          cards: [{ card, weightsBytes: 4 * GIB, partsBytes: 0, cacheBytes: 0, totalBytes: 4 * GIB, freeMiB: 20480, shortGiB: 0 }] } } };
  }

  /** The controller's word on each place: the build goes into either card whole. */
  static places({ hostId }) {
    const at = (place) => ({ here: false, fit: "whole", starts: true, byPeak: false, sizeMiB: 4096, takesMiB: 4096, leavesMiB: 16384, spillsMiB: null, ramMiB: null, needMiB: null,
      shortMiB: null, percent: null, modelMiB: null, refusal: null, totalMiB: 24576, freeMiB: 20480, ...place });
    return { ok: true, hostId, cellId: null, running: false, group: null, now: null, best: null,
      places: [at({ place: "card", card: 0, name: "GPU" }), at({ place: "card", card: 1, name: "GPU" }), at({ place: "ram", fit: "processor", totalMiB: 65536, freeMiB: 40960 })] };
  }

  /** The page drawn: the block, then what is mounted in it, as topology-render.js draws them. */
  draw() {
    const where = this.plan.on ? `GPU ${this.plan.destination}` : "";
    this.html = this.b.html(line, "box", { runners: { rows: this.rows, gate: () => ({ ok: true }) }, canStart: this.plan.on, where, on: true,
                                           node: this.node, taken: () => ({}), partsOf: () => null });
    this.b.mounted(this.doc);
  }

  /** Every question the page asked answered, and the ones those answers bring. */
  async settled() {
    for (let quiet = 0; quiet < 5; quiet += 1) {
      await this.tick();
      if (this.questions.length) { quiet = 0; this.questions.splice(0).forEach((answer) => answer()); }
    }
  }

  /** The page's own turn: what it does before anybody answers it. */
  tick() { return new Promise((next) => setImmediate(next)); }

  /** The card of the assembly let go on a lane of the rack; `drop` waits for what the page asks of it. */
  lay(card) {
    this.plan.set(MachineBuild.KEY, { how: "card", fields: { ENV: `CUDA_VISIBLE_DEVICES=${card}` } }, { target: String(card) });
    this.draw();
  }

  async drop(card) {
    this.lay(card);
    await this.settled();
  }

  /** A part of the model moved on the rack, and «Apply» pressed. */
  async parts() {
    this.b.train.preview({ kind: "part", aliasId: "u-wave", place: "ram", value: "8" });
    await this.settled();
    await this.b.train.act("save");
    await this.settled();
  }

  get text() { return read(this.html); }

  /** What may be pressed, by the name a press has for whoever sees it and for a screen reader. */
  presses() {
    return [...this.html.matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g)].map(([, attrs, inner]) => {
      const named = attrs.match(/\saria-label="([^"]*)"/);
      const has = (selector) => selector.split(",").some((one) => {
        const [, attribute] = one.trim().match(/^\[([\w-]+)\]$/) || [];
        return !!attribute && new RegExp(`\\s${attribute}(?=[\\s=]|$)`).test(attrs);
      });
      const element = { matches: has, closest: (selector) => (has(selector) ? element : null), hasAttribute: (name) => has(`[${name}]`),
        dataset: Object.fromEntries([...attrs.matchAll(/\sdata-([\w-]+)(?:="([^"]*)")?/g)]
          .map(([, name, value]) => [name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase()), decoded(value || "")])) };
      return { name: named ? decoded(named[1]) : read(inner), shut: /\sdisabled(?=\s|$)/.test(attrs), element };
    });
  }

  named(...names) { return this.presses().map((one) => one.name).filter((name) => names.includes(name)); }

  /** The one press of that name pressed as a browser does it: all that listens on the page hears the click; a shut one makes none. */
  async press(name, among = this.presses()) {
    const [one, other] = among.filter((press) => press.name === name);
    assert.ok(one && !other, `${one ? "two presses are" : "no press is"} named «${name}»`);
    if (one.shut) return;
    await Promise.all(this.heard.filter(([type]) => type === "click").map(([, hear]) => hear({ target: one.element, preventDefault() {} })));
  }

  /** The text of the piece of the drawing under hook `hook`. */
  piece(hook) { return read((this.html.match(new RegExp(`<(\\w+)[^>]*\\sdata-t="${hook}"[^>]*>[\\s\\S]*?</\\1>`)) || [""])[0]); }

  /** What the step «Place» says first, with the presses beside it. */
  get note() { return read((this.html.match(/<div class="place-note[^"]*"[^>]*data-t="machine-build-place-note"[^>]*>([\s\S]*?)<\/div>/) || [])[1] || ""); }

  get power() { return this.presses().find((one) => one.name.startsWith(`${say("launchSafetyPower")}: `)); }
  get trust() { const launch = this.b.launch(); return [launch.values["u-trust"] ?? null, launch.laid[AliasRoles.TRUST_MODEL_CODE]]; }

  /** All that stands of the launch and of its place: what a press that changes nothing leaves as it was. */
  get stands() { return JSON.stringify([this.b.launch(), this.b.edits, this.b.picked, this.plan.snapshot(), this.plan.busy]); }

  /** A refusal that is not the trust's (`words` in the page's language) stands beside the card with «Back to models», before the language
   *  changes and after it, in the words of the language spoken. */
  async refusedInRussian(words) {
    const left = words();
    eq([!!left && this.text.includes(left), this.named(en.pathToModels).length], [true, 1], "the condition of this pin: refused, with «Back to models» beside it");
    speak("ru");
    this.draw();
    await this.settled();
    eq([words() !== left, this.text.includes(words()), this.text.includes(left), this.named(say("pathToModels")).length], [true, true, false, 1],
       "the language changed: the refusal is said in the new one, and «Back to models» stays with it");
  }

  static async placed(options) {
    const desk = new Desk(options);
    await desk.drop(0);
    return desk;
  }
}
const warning = () => say("launchCodeRefused", { engine: "vLLM" });
const offer = () => say("pmTrustModelCode");
const ready = (card = 0) => `${en.launchSafetyPower}: ${en.launchPowerReady} · GPU ${card}`;
const first = () => say("launchTrustFirst");
const started = () => say("placeStepPlanPower", { power: en.launchSafetyPower });
const TRUSTED = [true, "true"], UNTRUSTED = [null, null];
const WAVE = { place: "ram", value: "8" };
// Each case stands on its own, so a run says every claim that does not hold, not the first of them.
const cases = {
  async "the warning beside the card"() {
    const desk = await Desk.placed();
    eq([/[{}]/.test(warning()), times(desk.text, warning())], [false, 1], "one warning on the screen, whole, in the page's language, the engine's name off its row");
    eq(desk.named(offer(), en.pathToModels), [offer()], "the press that turns the trust on stands there once, and «Back to models» does not");
    eq(desk.note, `${warning()} ${offer()}`, "the press is the warning's: it stands in it, after its words");
    pin(!desk.piece("machine-build-place-plan").includes(started()), "the foot of the plan does not say that the Power starts it");
  },
  async "the engine the warning names"() {
    const rows = registry.map((row) => (row.id === "vllm" ? { ...row, words: { ...row.words, name: { en: "Quasar" } } } : row));
    const desk = await Desk.placed({ rows });
    eq(times(desk.text, say("launchCodeRefused", { engine: "Quasar" })), 1, "the engine is called what its row calls it, no name of an engine is in the words");
  },
  async "the few words at the left and at the Power"() {
    const desk = await Desk.placed();
    eq([desk.piece("machine-build-phase"), desk.power.name, desk.power.shut, times(desk.text, first())],
       [`${en.pathPhaseLocked} ${first()}`, `${en.launchSafetyPower}: ${first()}`, true, 2],
       "under «Locked» and at the Power stand the same few words, no copy of the warning, and the Power is not pressed");
    desk.b.show("power");
    eq([times(desk.text, warning()), desk.named(offer(), en.pathToModels), desk.piece("machine-build-checks").includes(warning())], [1, [offer()], true],
       "the Power's own node says what its start waits for with the same one warning and press, not with a list all ticked");
  },
  async "the Power is not pressed, and nobody is asked"() {
    const desk = await Desk.placed();
    await desk.press(desk.power.name);
    await desk.settled();
    eq([desk.said, desk.sames, desk.saved, desk.plan.on], [[], [], [], true],
       "no toast comes of the Power, and the controller is not asked which kept assembly this is: the page knows itself that the trust is missing");
    eq(desk.b.draftFacts({ canStart: true, where: "GPU 0" }).group, null, "one reason at a time: no group of a kept copy is worked out for a launch the start would refuse");
  },
  async "the press"() {
    const desk = await Desk.placed();
    const place = () => [desk.plan.cellId, desk.plan.destination, desk.plan.fields, desk.b.assembly.fixed];
    const before = place(), asked = desk.asked.length;
    await desk.press(offer());
    eq([desk.trust, place()], [TRUSTED, before], "one press: the trust is on, the assembly is still locked, its card lies where it lay");
    pin(!desk.text.includes(warning()) && !desk.text.includes(first()) && !desk.named(offer()).length, "the warning is gone with its press and the few words");
    eq([desk.plan.forecast, desk.power.shut], [null, true], "what the place was said to take was worked out without the trust: it is not known, and nothing starts by it");
    await desk.settled();
    eq([desk.asked.slice(asked).map((body) => body.values), desk.plan.forecast?.values, desk.power.name, desk.power.shut],
       [[{ "u-trust": true }], { "u-trust": true }, ready(), false], "the controller is asked for it again, of the launch that trusts, and the Power is ready");
    pin(desk.piece("machine-build-place-plan").includes(started()), "now the foot of the plan says how it is started");
    desk.b.fix();
    pin(!desk.b.assembly.fixed && notice(desk.b).state === "trusted" && row(desk.b, "u-trust") === say("bvOn"),
        "released, the draft keeps the trust where the Settings step's own press puts it: among the settings, to be turned off or taken out there");
    eq(desk.b.preferences.draft(line.name, "vllm")?.values, { "u-trust": true }, "and the browser keeps that draft for this model and engine, as it keeps any edit");
  },
  async "what the plan was told without the trust"() {
    const plan = new MachinePlan();
    plan.set(MachineBuild.KEY, { how: "", fields: {} }, { target: "0" });
    Object.assign(plan, { forecast: { values: {} }, checking: true, unsupported: true });
    plan.takes({ "u-trust": true });
    eq([plan.on, plan.destination, plan.forecast, plan.checking, plan.unsupported, plan.train, plan.trainBase], [true, "0", null, false, false, null, null],
       "the place stays, and every answer about the launch without the trust is dropped, as a move of the card drops it; no parts are made up where none were applied");
  },
  async "the start of a card just laid"() {
    const desk = await Desk.placed();
    await desk.press(offer());
    await desk.settled();
    await desk.press(ready());
    await desk.settled();
    eq([desk.saved.map(({ hostId, engineId, values }) => [hostId, engineId, values]), desk.acted, desk.said],
       [[["box", "E3", { "u-trust": true }]], ["start"], []], "the request of the start carries the trust");
    pin(desk.sames.length > 0 && desk.sames.every((values) => values["u-trust"] === true), "and so does the question which kept assembly it is");
  },
  async "the start of a card whose parts were applied"() {
    const desk = await Desk.placed();
    await desk.parts();
    eq([desk.plan.train?.values, times(desk.text, warning())], [{ "u-wave": WAVE }, 1], "the condition of this pin: the parts are applied, the trust still missing");
    await desk.press(offer());
    await desk.settled();
    await desk.press(ready());
    await desk.settled();
    eq([desk.saved.map(({ values, config }) => [values, config.trainLayout]), desk.said], [[[{ "u-wave": WAVE, "u-trust": true }, { card: 0 }]], []],
       "the applied layout keeps its parts and takes the trust: the start saves both");
  },
  async "the start of a card moved after its parts were applied"() {
    const desk = await Desk.placed();
    await desk.parts();
    await desk.drop(1);
    pin(!desk.plan.train && desk.plan.trainBase, "the condition of this pin: the applied parts are only what the next forecast starts from");
    await desk.press(offer());
    await desk.settled();
    await desk.press(ready(1));
    await desk.settled();
    eq([desk.saved.map(({ values, config }) => [values, config.trainLayout]), desk.said], [[[{ "u-wave": WAVE, "u-trust": true }, { card: 1 }]], []],
       "moved to the other card after «Apply», it starts there with its parts and the trust");
  },
  async "parts moved after the press"() {
    const desk = await Desk.placed();
    await desk.press(offer());
    await desk.settled();
    await desk.parts();
    await desk.press(ready());
    await desk.settled();
    eq(desk.saved.map(({ values }) => values), [{ "u-trust": true, "u-wave": WAVE }], "a layout applied after the press starts with the trust too");
  },
  async "the press while the forecast is on its way"() {
    const desk = new Desk();
    desk.lay(0);
    await desk.tick();
    eq([desk.asked.length, times(desk.text, warning())], [1, 1], "the condition of this pin: the forecast is asked, not answered, and the warning stands already");
    await desk.press(offer());
    await desk.settled();
    eq([desk.plan.forecast?.values, desk.power.name], [{ "u-trust": true }, ready()], "the late answer, worked out without the trust, is not taken for the new one");
  },
  async "the language changed under the warning"() {
    const desk = await Desk.placed();
    let left = "";
    for (const id of ["ru", "de", "es", "zh", "ar", "en"]) {
      speak(id);
      desk.draw();
      eq([times(desk.text, warning()), desk.named(offer(), say("pathToModels")), times(desk.text, first()), desk.power.name, !!left && desk.text.includes(left)],
         [1, [offer()], 2, `${say("launchSafetyPower")}: ${first()}`, false], `${id}: the words are the new language's at once, and none of the one before`);
      left = warning();
    }
  },
  async "the language changed under another refusal"() {
    const desk = await Desk.placed({ file: files.none, same: () => { throw new Error("offline"); } });
    await desk.refusedInRussian(() => say("machineBuildSameUnread", { error: "offline" }));
  },
  async "the trust is said before a word its field refuses"() {
    const desk = new Desk();
    desk.b.fix();
    desk.b.edit("u-window", "many");
    desk.b.fix();
    await desk.drop(0);
    eq([times(desk.text, warning()), desk.text.includes("many"), desk.named(offer(), en.pathToModels)], [1, false, [offer()]], "one thing at a time, the trust first");
    await desk.press(offer());
    await desk.settled();
    await desk.refusedInRussian(() => desk.b.refusal());
  },
  async "no alias holds the trust on the engine ID"() {
    const trustless = { nobody: { ...Desk.ALIASES, roles: [{ id: AliasRoles.TRUST_MODEL_CODE, holder: null }] },
                        elsewhere: { ...Desk.ALIASES, aliases: Desk.ALIASES.aliases.map((one) => (one.id === "u-trust" ? { ...one, commands: {} } : one)) } };
    for (const [name, aliases] of Object.entries(trustless)) {
      const desk = await Desk.placed({ aliases });
      eq([desk.note, desk.named(offer(), en.pathToModels), desk.power.name, desk.power.shut],
         [`${warning()} ${say("aliasRoleNoHolder", { role: en["aliasRoles.trust-model-code.name"] })}`, [], `${en.launchSafetyPower}: ${first()}`, true],
         `${name}: the warning says why there is nothing to press, and offers no press that would write nothing`);
    }
  },
  async "the press while the start is being made"() {
    const desk = await Desk.placed();
    const drawn = desk.presses();
    desk.plan.begin();
    const before = desk.stands;
    await desk.press(offer(), drawn);
    await desk.settled();
    eq([desk.stands === before, desk.trust], [true, UNTRUSTED], "a press of a drawing that is gone changes nothing of a start under way");
  },
  async "the press after the launch was released"() {
    const desk = await Desk.placed();
    const drawn = desk.presses();
    desk.b.fix();
    const before = desk.stands;
    await desk.press(offer(), drawn);
    eq([desk.stands === before, desk.b.assembly.fixed], [true, false], "an open launch is trusted at its Settings step: a press of a drawing that is gone neither trusts nor locks it");
  },
  async "nothing but the press turns it on"() {
    const sets = [{ id: "s1", name: "Portable", source: "owner", values: { "u-window": 8192 } }];
    for (const set of ["", "set:s1", "defaults"]) {
      const desk = await Desk.placed({ sets, set });
      eq([desk.b.held.params?.key ?? "", desk.trust, times(desk.text, warning())], [set, UNTRUSTED, 1],
         `«${set || "no set"}»: the trust is off and the warning stands — the caravan's defaults say the trust here, and are nobody's press`);
      desk.b.fix();
      pin(notice(desk.b).state === "needs", `«${set || "no set"}»: released, the Settings step still asks for the trust: the warning wrote nothing into the draft`);
    }
  },
  async "a model that needs no trust"() {
    for (const file of [files.none, files.unknown]) {
      const desk = await Desk.placed({ file });
      eq([desk.text.includes(warning()), desk.text.includes(first()), desk.named(offer()), desk.power.name], [false, false, [], ready()],
         `negative: ${file.split("/").pop()} names no code, or nobody read it: no warning, and the Power is ready`);
      await desk.press(ready());
      await desk.settled();
      eq(desk.saved.map(({ values }) => values), [{}], "negative: its start carries no trust");
    }
  },
};
const failed = [];
for (const [name, run] of Object.entries(cases)) {
  try { await run(); } catch (error) { failed.push(`#703, ${name}: ${String(error.message).split("\n")[0]}`); }
  speak("en");
}
if (failed.length) throw new Error(failed.join("\n"));
AliasCatalogReader.PAGE.data = ALIASES;
''' + emit("{ pass: pass.length }")


def main():
    node = find_node()
    if node is None:
        print("js model code: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_model_code.tmp.mjs"
    probe.write_text(PROBE.replace("__TABLE__", json.dumps(Contract.table("model_code"), ensure_ascii=False)), encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static/js"), "JS_STUBS": "i18n,dialogs", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8",
               "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js model code: FAILED")
        print((proc.stdout + proc.stderr).strip()[:4000])
        return 1
    count = json.loads(proc.stdout.strip().splitlines()[-1])["pass"]
    print(f"js model code OK: {count} pins — the page's copy of the start's rule runs the controller's table (contract/model_code.json), the "
          "Settings step says a model's own code and offers the trust the operator alone turns on, and a placed launch without it has one "
          "warning with that press in it (#703)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
