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
  * the Power refused before anything is saved, in words that name the model and where the trust is turned on (MachineBuild.refusal,
    LaunchTarget): the controller is not asked for the assembly and nothing is made; negative: a launch that trusts the code goes on;
  * the cell the machine keeps of the launch (issue #110) is started as the plan's Start saves it (#651 step 5, LaunchTarget `build`):
    its build goes to the start — its values kept —, what the plan leaves unwritten said before the question; a build refused, or one
    that could not be read, is said, and nothing starts;
  * a saved assembly asks the same rule of the model its config names (issue #167, ModelCode.ofConfig): its row among the artifacts says
    whether it loads with its own code, a name no row is (another folder, an HF repo id) is not known and refuses nothing, and the words
    that say there is no start — the ▶'s and the controller's answer — are one key with the model and the trust's field in them.

The modules are loaded FOR REAL with the i18n stub (the English words).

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
globalThis.__stubReturns = { "i18n.fieldHelp": (field) => en.fieldHelp[field],
  "i18n.t": (key, vars = {}) => String(en[key] ?? key).replace(/\{(\w+)\}/g, (_, name) => vars[name] ?? `{${name}}`) };
const { ModelCode } = await import("../static/js/model-code.js");
const { AliasRoles } = await import("../static/js/alias-roles.js");
const { MachineModels } = await import("../static/js/machine-models.js");
const { MachineBuild } = await import("../static/js/machine-build.js");
const { LaunchTarget } = await import("../static/js/launch-target.js");
const { escapeHtml } = await import("../static/js/utils.js");
const table = __TABLE__;
const registry = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners;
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
const notice = (b) => { const html = b.panel.html(); const at = html.match(/<div class="launch-code[^"]*"[^>]*>.*?<\/div>/s); return at ? at[0] : ""; };
const trustButton = { dataset: { launchTrust: "u-trust" }, hasAttribute: (name) => name === "data-launch-trust",
                      closest: (selector) => (selector.includes("[data-launch-trust]") ? trustButton : null) };
{
  const b = built("vllm", files.needs);
  eq(b.held.quant.customCode, true, "the quant card picked keeps what its build says");
  const before = notice(b);
  pin(before.includes('data-t="machine-build-model-code" data-t-state="needs" role="alert"') && before.includes("launch-warning")
      && before.includes(escapeHtml(en.launchCodeNeeds.replace("{engine}", "vLLM"))),
      "the Settings step warns that the model loads with its own code and that vLLM refuses the start until the assembly trusts it");
  pin(before.includes('data-launch-trust="u-trust" data-t="machine-build-trust-code"') && before.includes(`<span>${escapeHtml(en.pmTrustModelCode)}</span>`),
      "the trust is offered beside the warning, as the value of the alias that holds the trust on vLLM's engine ID");
  eq([b.launch().fields.TRUST_REMOTE_CODE, b.launch().values["u-trust"], b.application().values["u-trust"]], [undefined, undefined, undefined],
     "negative: the page turns nothing on by itself — not the caravan's defaults, which say 1 here");
  eq([b.pick("params", "defaults"), b.launch().values["u-trust"], b.launch().fields.TRUST_REMOTE_CODE], [true, undefined, undefined],
     "negative: the caravan's card of defaults, picked, carries no trust either: the caravan's defaults are llama.cpp's, by their roles");
  b.unpick("params");
  const refused = b.refusal({ RUNNER: "vllm", VLLM_MODEL: files.needs, TRUST_REMOTE_CODE: "" });
  pin(refused === en.launchCodeRefused.replace("{model}", "MiniCPM-o-4_5-awq · AWQ").replace("{engine}", "vLLM").replace("{trust}", en.pmTrustModelCode),
      "the Power is refused before anything is saved, naming the model and where the trust is turned on");
  pin(b.refusal() !== "", "the launch on values is refused by its own values too: no value of the trust says it");
  pin(b.panel.clicked({ target: trustButton }), "the offer is a press of the panel's");
  eq([b.launch().values["u-trust"], b.launch().laid?.[AliasRoles.TRUST_MODEL_CODE], b.launch().fields.TRUST_REMOTE_CODE], [true, "true", undefined],
     "the press writes the trust into the launch as the value of its alias, as a value the operator sets; no field of it");
  const after = notice(b);
  pin(after.includes('data-t-state="trusted"') && after.includes("launch-sub") && !after.includes("role=") && !after.includes("data-launch-trust")
      && after.includes(escapeHtml(en.launchCodeTrusted.replace("{engine}", "vLLM"))),
      "trusted: a quiet line says the code will run, and nothing is offered twice");
  pin(b.panel.html().includes('data-launch-field="u-trust"'), "the trust stands among the settings, where it is turned off or taken out");
  eq([b.refusal(), b.refusal({ RUNNER: "vllm", VLLM_MODEL: files.needs, TRUST_REMOTE_CODE: "1" })], ["", ""],
     "negative: a start that trusts the code is not refused — by the launch's values, or by a field");
  b.edit("u-trust", false);
  pin(notice(b).includes('data-t-state="needs"') && b.refusal() !== "", "turned off again, the warning and the refusal are back");
}
{
  const b = built("vllm", files.unknown);
  const said = notice(b);
  pin(said.includes('data-t-state="unknown"') && said.includes(escapeHtml(en.launchCodeUnknown.replace("{engine}", "vLLM"))) && said.includes("data-launch-trust")
      && !said.includes("role="), "a model whose config.json nobody read is said not known — never as one that needs no code — with the offer");
  eq(b.refusal({ TRUST_REMOTE_CODE: "" }), "", "negative: not known refuses no start: the page does not guess");
}
eq([notice(built("vllm", files.none)), notice(built("llama-server", files.needs))], ["", ""],
   "negative: nothing is said of a model that names no code, nor on an engine that carries no trust");
eq(built("llama-server", files.needs).refusal({}), "", "negative: an engine that carries no trust refuses nothing");
{
  AliasCatalogReader.PAGE.data = { ...ALIASES, roles: [{ id: AliasRoles.TRUST_MODEL_CODE, holder: null }] };
  const b = built("vllm", files.needs);
  pin(notice(b).includes('data-t-state="needs"') && !notice(b).includes("data-launch-trust"),
      "an engine ID where no alias holds the trust still says the warning, and offers no press that would write nothing");
  AliasCatalogReader.PAGE.data = ALIASES;
}
{
  const b = built("vllm", files.needs);
  b.assembly.fix(b.launch());
  const html = b.panel.html();
  pin(/<fieldset class="launch-edit-fields" disabled><div class="launch-body"><div class="launch-code/.test(html),
      "a locked assembly's offer stands in its disabled settings: released, it is pressed");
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
  const kept = { cellId: "c5e6f7a8b", phase: "stopped", slotConfig: { RUNNER: "llama-server", CTX_SIZE: "8192" }, slotValues: { "u-window": "16384" } };
  const reuse = (build) => new LaunchTarget({
    launch: () => ({ host: "box", runner: "llama-server", file: files.none, name: "M", fields: {} }),
    config: async () => ({ config: { RUNNER: "llama-server" }, cacheModels: false }), same: async () => ({ cellId: "c5e6f7a8b" }),
    map: () => ({ node: { box: 1 }, launch: {}, sameQuestion: () => "start the kept one?" }), seen: (id) => (id === "c5e6f7a8b" ? kept : null),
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
          "Settings step says a model's own code and offers the trust the operator alone turns on, and the Power is refused before anything "
          "is saved")
    return 0


if __name__ == "__main__":
    sys.exit(main())
