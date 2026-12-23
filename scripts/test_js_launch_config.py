#!/usr/bin/env python3
"""Value snapshot: the launch builder assembles a cell's config from data (static/js/launch-config.js).

Issue #198: the builder of a machine used to say what a cell to be would be saved with by filling the cell editor's form for it —
`CELL_FORM.fill(key, { pickModel: true, hidden: true })` — and reading the config back out of its inputs. The rules of that config
(the defaults a new cell opens with, what a model pick writes beside the model, how a box stands in a config) live in data now
(cell-config.js, cell-defaults.js), and the builder assembles by them with no form open; the form writes its Save by the same rules.
This snapshot gives the builder a launch and pins by value, each claim with its negative:

  * the engine, the file in the field that engine reads, the alias and the companions the model pick writes, the caravan's defaults,
    the panel's own words, the fields of the set over them — and the machine's cache folder;
  * the same value set the form's Save writes: the fields of CellConfig.FIELDS, with optional placement present when selected, and the config read back
    through the real readConfigForm is the config the builder made, field for field — the cell the form would save;
  * an optional switch the set leaves to the engine stays unstated, not "0" (issue #122); a box the form states says "0";
  * a port is no part of a cell to be: nothing carries the number;
  * negative: the cell window keeps unsaved edits of ANOTHER cell — the launch's config is the same, the builder never asked the form;
  * negative: the module touches no form at all (no fill, no hidden dialog, no CELL_FORM, no input read);
  * negative: no machine, no file, no engine, an engine the caravan does not know, no launch — nothing;
  * the panel's words a new cell holds are the words its markup marks selected — one fact, held to the other.

Run: python3 scripts/test_js_launch_config.py
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _cell_files import CellFiles  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def div_block(markup, marker):
    """The one `<div>` that carries `marker`, whole, from its own tag to its closing one by depth; "" where none does."""
    start = markup.rfind("<div", 0, markup.find(marker)) if marker in markup else -1
    if start < 0:
        return ""
    depth = 0
    for m in re.finditer(r"<div\b|</div>", markup[start:]):
        depth += 1 if m.group(0).startswith("<div") else -1
        if depth == 0:
            return markup[start:start + m.end()]
    return ""


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const real = (name) => import(pathToFileURL(process.env.JS_ROOT + "/" + name).href);
const st = await real("state.js");
const cst = await real("constants.js");
const cd = await real("cell-defaults.js");
const cc = await real("cell-config.js");
const form = await real("form.js");
const rc = await real("remote-cells.js");
const { LaunchConfig } = await real("launch-config.js");
const { SetOnEngine } = await real("launch-sets.js");
const { AliasRoles } = await real("alias-roles.js");
const bv = await real("build-values.js");

const HERMES = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf";
const MM = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/mmproj-Hermes-4-70B-Q4_K_M.gguf";
const DRAFT = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/mtp-hermes-q8_0.gguf";
const UNSLOTH = "Q/unsloth/Q4_K_XL/Flash-Next-Q4_K_XL.gguf";
const IQ = "Q/ISTA/IQ2_XS/Flash-Next-IQ2_XS.gguf";
const STRATA_MTP = "Original/ISTA/IQ2_XS/mtp-q2_0.gguf";
const MANUAL_MTP = "/scout/models/manual-packed.gguf";
const QWEN = "Qwen3-8B/Qwen/BF16";
const DEEPSEEK = "DeepSeek/ISTA/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
const registry = JSON.parse(readFileSync(new URL("../contract/controller.json", import.meta.url), "utf8")).runners;
const STRATA_DS = registry.find((runner) => runner.id === "strata-ds");
// A new cell uses the first ID of its engine.
const BV = JSON.parse(readFileSync(new URL("../contract/build_values.json", import.meta.url), "utf8"));
const CATALOG = { groups: BV.groups, aliases: BV.aliases, roles: [], unread: 0,
                  engineIds: BV.engineIds };
bv.AliasCatalogReader.PAGE.data = CATALOG;
const RUNNERS = [
  { id: "strata", llamaConfig: true, modelField: "MODEL_FILE", sharedPicker: "source" },
  { id: "llama-server", labelKey: "runnerLlama", llamaConfig: true, modelField: "MODEL_FILE", sharedPicker: "source", artifacts: ["llm-gguf"],
    roleFields: registry.find((runner) => runner.id === "llama-server").roleFields },
  { id: "vllm", labelKey: "runnerVllm", modelField: "VLLM_MODEL", artifacts: ["*"] },
  registry.find((runner) => runner.id === "whisper"),
  registry.find((runner) => runner.id === "basalt"),
  STRATA_DS,
];
const MODELS = [
  { path: UNSLOTH, kind: "model", suggestedDraft: DRAFT },
  { path: IQ, kind: "model", suggestedDraft: DRAFT, compatibleStrataDrafts: [STRATA_MTP] },
  { path: STRATA_MTP, kind: "draft" },
  { path: HERMES, kind: "model", ggufMeta: { architecture: "llama", contextLength: 131072 },
    suggestedMmproj: MM, suggestedDraft: DRAFT },
  { path: MM, kind: "mmproj" },
  { path: DRAFT, kind: "draft", ggufMeta: { specBlockSize: 16 } },
];
const ARTIFACTS = [{ path: QWEN, name: "Qwen3-8B", arch: "qwen3", format: "bf16" }];
st.setState({ config: {}, runners: RUNNERS, models: MODELS, artifacts: ARTIFACTS, paths: { modelsDir: "/srv/models" } });

// The config the form would save: the builder's fields put into the form's inputs (a box as a box, an optional one marked as the
// config states it), read back by the form's own Save — readConfigForm, the reader of the real module, over a dict of fake fields.
const readBack = (config) => {
  // The boxes the form draws: the toggles, the trust, and the Loop switch — the field the registry's rows carry the meaning `loop` in (#547).
  const boxes = new Set([...cst.toggleFields, "TRUST_REMOTE_CODE", ...registry.flatMap((row) => row.roleFields?.loop || [])]);
  globalThis.__fields = Object.fromEntries(Object.entries(config).map(([field, value]) => [
    field, boxes.has(field) ? { type: "checkbox", checked: value === "1" } : { value }]));
  cst.dirtyOptionalToggles.clear();
  cst.optionalToggleFields.filter((field) => String(config[field] || "").trim()).forEach((field) => cst.dirtyOptionalToggles.add(field));
  const byForm = form.readConfigForm("");
  return {
    diff: Object.keys({ ...config, ...byForm }).filter((k) => String(config[k]) !== String(byForm[k]))
      .map((k) => [k, config[k], byForm[k]]),
    sameSet: JSON.stringify(Object.keys(byForm).sort()) === JSON.stringify(Object.keys(config).sort()),
  };
};
const out = { panel: cd.NewCellDefaults.PANEL, fields: cc.CellConfig.FIELDS };
{
  // The launch's Start: the cell to be, assembled from the launch's own data. A port handed along is no part of it.
  const built = LaunchConfig.of({ host: "hotel", port: "22077", runner: "llama-server", file: HERMES,
                                  fields: { CTX_SIZE: "65536", TEMPERATURE: "0.6" } });
  out.llama = { ...built, ...readBack(built.config) };
  // An optional switch the launch states nothing of has no key (CellConfig.of, #667): it is the engine's to decide, not a field gone missing.
  out.keys = { missing: cc.CellConfig.FIELDS.filter((k) => !(k in built.config) && !cst.optionalToggleFields.includes(k)),
               unsaid: cst.optionalToggleFields.filter((k) => !(k in built.config)),
               extra: Object.keys(built.config).filter((k) => !cc.CellConfig.FIELDS.includes(k)) };
  // Every field the form's lists name is a field of the config: one vocabulary, not a second one.
  out.lists = [...cst.modelFields, ...cst.numericFields, ...cst.toggleFields, ...cst.runnerPanelFields]
    .filter((field) => !cc.CellConfig.FIELDS.includes(field));
}
{
  // vLLM: its own field keeps its model, and a llama.cpp model, projector and drafter are not carried into the cell.
  const built = LaunchConfig.of({ host: "hotel", runner: "vllm", file: QWEN, fields: { MAX_MODEL_LEN: "8192" } });
  out.vllm = { ...built, ...readBack(built.config) };
}
{
  // Whisper: the carrier word of the picked file, not the path; the library file is no model of llama.cpp's.
  const built = LaunchConfig.of({ host: "hotel", runner: "whisper", file: "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default" });
  out.whisper = { ...built, ...readBack(built.config) };
}
{
  const file = "Vision Test/Fixture/IQ3_XXS/vision-IQ3_XXS.basalt";
  const built = LaunchConfig.of({ host: "hotel", runner: "basalt", file, fields: { BASALT_VISION: "dynamic" } });
  const automatic = LaunchConfig.of({ host: "hotel", runner: "basalt", file });
  const other = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { BASALT_VISION: "dynamic" } });
  out.basalt = { mode: built.config.BASALT_VISION, ...readBack(built.config),
                 automatic: "BASALT_VISION" in automatic.config, other: "BASALT_VISION" in other.config };
}
{
  // #660: a zero of the role cache-ram passes the save of all five engines, in the field each engine's registry row names for the role
  // (`roleFields`) — a build on fields. The page writes no field out of a set any more (#651 step 5.4c); the zero of a set on an engine ID
  // that starts from its values goes as the value of its alias (`out.values.zero`).
  st.state.runners = registry;
  out.cache = ["llama-server", "prism", "basalt", "strata", "strata-ds"].map(runner => {
    const fields = { [AliasRoles.field(registry.find((row) => row.id === runner), AliasRoles.CACHE_RAM)]: "0" };
    const config = LaunchConfig.of({ host: "hotel", runner, file: HERMES, fields }).config;
    return [config.CACHE_RAM, readBack(config).diff];
  });
  out.otherCache = "CACHE_RAM" in cc.CellConfig.of({ RUNNER: "vllm", CACHE_RAM: "8192" }, registry);
  st.state.runners = RUNNERS;
}
{
  // #337: Basalt's budget of experts in RAM. Typed in the Settings step, it reaches the cell to be in the field of its role and the form's
  // Save reads the same; empty is no value, and another engine keeps no such field. A set's value of the alias goes the one way a set is
  // applied (SetOnEngine.apply, #651 step 5.4c): by alias ID on an engine ID that starts from its values, and no field of the cell is
  // written; on an ID still on its fields it is named and not sent — the page writes no field out of a set.
  const file = "Vision Test/Fixture/IQ3_XXS/vision-IQ3_XXS.basalt";
  const alias = BV.aliases.find((one) => one.role === AliasRoles.EXPERTS_IN_RAM_GIB);
  const roles = BV.aliases.filter((one) => one.role).map((one) => ({ id: one.role, holder: one.id }));
  const moved = (numbers) => ({ ...CATALOG, roles,
                                engineIds: CATALOG.engineIds.map((row) => ({ ...row, fromCommands: numbers.includes(row.number) })) });
  const set = { values: { [alias.id]: 30 } };
  const applied = (runner, data) => SetOnEngine.apply(set, runner, bv.BuildAliasValues.onPage("", runner, data));
  const onValues = applied("basalt", moved(["E1", "E3"]));
  const onFields = applied("basalt", moved(["E1"]));
  const otherSet = applied("llama-server", moved(["E1", "E3"]));
  bv.AliasCatalogReader.PAGE.data = moved(["E1", "E3"]);
  const fromSet = LaunchConfig.of({ host: "hotel", runner: "basalt", file, values: onValues.values });
  bv.AliasCatalogReader.PAGE.data = CATALOG;
  const typed = LaunchConfig.of({ host: "hotel", runner: "basalt", file, fields: { BASALT_RESIDENT_GIB: "30" } });
  const empty = LaunchConfig.of({ host: "hotel", runner: "basalt", file, fields: { BASALT_RESIDENT_GIB: "" } });
  const automatic = LaunchConfig.of({ host: "hotel", runner: "basalt", file });
  const other = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { BASALT_RESIDENT_GIB: "30" } });
  out.budget = { typed: typed.config.BASALT_RESIDENT_GIB, ...readBack(typed.config), applied: onValues.values,
                 fromSet: fromSet.values ?? null, fromSetField: "BASALT_RESIDENT_GIB" in fromSet.config,
                 onFields: [onFields.values, onFields.skipped.map((row) => row.why)],
                 empty: "BASALT_RESIDENT_GIB" in empty.config, automatic: "BASALT_RESIDENT_GIB" in automatic.config,
                 other: "BASALT_RESIDENT_GIB" in other.config, otherSkipped: otherSet.skipped.map((row) => row.why),
                 otherValues: otherSet.values, kind: alias.template };
}
{
  // Issue #720: the launch names the engine ID the build window picked (`engineId`), and the build the plan's Start saves names it too
  // (PlannedBuild.made → laid().engineId) while it is an ID of the launch's engine; none, or another engine's ID, is the engine's first.
  const two = { ...CATALOG, engineIds: [...CATALOG.engineIds, { number: "E9", engine: "llama-server", name: "probe" }] };
  bv.AliasCatalogReader.PAGE.data = two;
  const on = (engineId) => LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, engineId }).build?.laid({}).engineId ?? null;
  out.engineId = { picked: on("E9"), none: on(""), other: on("E3") };
  bv.AliasCatalogReader.PAGE.data = CATALOG;
}
{
  // #651 step 5.4c, part 1: a field of one engine's panel is kept by the line that engine starts with — the fields its registry row's
  // `start` reads —, never by a meaning of the dictionary. A row whose line reads the fields keeps them with no carrier said; a row
  // whose carriers name them and whose line does not keeps none; an empty field is no value either way.
  const row = registry.find((runner) => runner.id === "basalt");
  const lined = row;
  const unlined = { ...row, paramCarriers: { budget: { fields: ["BASALT_RESIDENT_GIB", "BASALT_VISION"] } }, start: { ...row.start, fields: row.start.fields.filter((field) => !field.startsWith("BASALT_")) } };
  const said = { RUNNER: "basalt", BASALT_VISION: "dynamic", BASALT_RESIDENT_GIB: "30" };
  const kept = (rows, values = said) => ["BASALT_VISION", "BASALT_RESIDENT_GIB"].map((field) => cc.CellConfig.of(values, rows)[field] ?? null);
  out.carried = { lined: kept([lined]), unlined: kept([unlined]), empty: kept([lined], { ...said, BASALT_RESIDENT_GIB: " " }) };
}
{
  // A build on fields says where its experts lie in the field its registry row names for the role (`roleFields`), with an explicit FIT=0
  // beside it: the cell to be keeps both. The page writes no field out of a set any more (#651 step 5.4c); the box of the other mode,
  // CPU_MOE, says "0" as a box the form states does, and the number field of the other mode stays empty.
  const row = registry.find((one) => one.id === "llama-server");
  out.expertConfig = [["all-experts-in-ram", "1"], ["expert-layers-in-ram", "8"]].map(([role, word]) => {
    const fields = { [AliasRoles.field(row, role)]: word, FIT: "0" };
    const { config } = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields });
    return [config.N_CPU_MOE, config.CPU_MOE, config.FIT];
  });
}
{
  // The cell window keeps unsaved edits of another cell, and would refuse the form: the launch's config is the same — the builder never
  // asks the form, it has nothing to borrow.
  rc.CELL_FORM.held.cellId = "c22007";
  rc.CELL_FORM.keeper = { keeps: () => true, leave: async () => false };
  out.held = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { CTX_SIZE: "65536", TEMPERATURE: "0.6" } });
}
{
  const drafted = (file, fields) => LaunchConfig.of({ host: "hotel", runner: "strata", file, fields }).config.SPEC_DRAFT_MODEL_FILE;
  out.strata = [drafted(UNSLOTH), drafted(IQ), drafted(IQ, { SPEC_DRAFT_MODEL_FILE: DRAFT }),
                drafted(IQ, { SPEC_DRAFT_MODEL_FILE: MANUAL_MTP })];
}
{
  const key = STRATA_DS.vramPlan.deviceField;
  const built = LaunchConfig.of({ host: "hotel", runner: "strata-ds", file: DEEPSEEK, fields: { [key]: "CUDA1" } });
  const automatic = LaunchConfig.of({ host: "hotel", runner: "strata-ds", file: DEEPSEEK });
  const other = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { [key]: "CUDA1" } });
  out.deepseek = { picked: built.config[key], model: built.config.MODEL_FILE, ...readBack(built.config),
                   automatic: key in automatic.config, other: key in other.config };
}
{
  // #547: the Loop switch of a Qwen4-35B-A3B build. A cell keeps it as "1" while the form offers it — the model is a build (its `.strata`
  // file, #529's place in the library) of a runner whose registry row carries the meaning `loop` — and it is said yes, by a set or by the
  // box; no key otherwise: a Flash-Next pack has no Loop (the controller refuses it in words, #530), nor has another engine. The
  // registry is the program's own; the form's Save reads the registry the page holds, so the page is given it too while this runs.
  const QWEN4 = JSON.parse(readFileSync(new URL("./fixtures/strata-qwen4-places.json", import.meta.url), "utf8")).sets.compact
    .find((path) => path.endsWith(".strata"));
  const deps = { ...LaunchConfig.deps(), runners: () => registry };
  const built = (runner, file, fields) => LaunchConfig.of({ host: "hotel", runner, file, fields }, deps).config;
  const held = st.state.runners;
  st.setState({ ...st.state, runners: registry });
  try {
    const on = built("strata", QWEN4, { STRATA_LOOP: "1" });
    // The form's Save of a config, with the Loop box as the operator left it: ticked under a switch the form hides, or not ticked.
    const boxed = (config, ticked) => {
      globalThis.__fields = { ...Object.fromEntries(Object.entries(config).map(([field, value]) => [field, { value }])),
                              STRATA_LOOP: { type: "checkbox", checked: ticked } };
      cst.dirtyOptionalToggles.clear();
      return form.readConfigForm("").STRATA_LOOP ?? null;
    };
    const stale = { id: "legacy", paramCarriers: { loop: { fields: ["STRATA_LOOP"] } } };
    const previous = registry.splice(0, registry.length, stale);
    const ignored = readBack(on).sameSet === false;
    registry.splice(0, registry.length, ...previous);
    out.loop = { ignored, on: on.STRATA_LOOP ?? null, model: on.MODEL_FILE, ...readBack(on),
                 extra: Object.keys(on).filter((key) => !cc.CellConfig.FIELDS.includes(key)),
                 word: built("strata", QWEN4, { STRATA_LOOP: " On " }).STRATA_LOOP ?? null,
                 off: ["0", "", "no"].map((said) => "STRATA_LOOP" in built("strata", QWEN4, { STRATA_LOOP: said })),
                 unsaid: "STRATA_LOOP" in built("strata", QWEN4, {}),
                 pack: "STRATA_LOOP" in built("strata", IQ, { STRATA_LOOP: "1" }),
                 other: "STRATA_LOOP" in built("llama-server", HERMES, { STRATA_LOOP: "1" }),
                 boxed: { build: boxed(built("strata", QWEN4, {}), true), pack: boxed(built("strata", IQ, {}), true),
                          unticked: boxed(built("strata", QWEN4, {}), false) } };
  } finally {
    st.setState({ ...st.state, runners: held });
  }
}
{
  // The depth of the draft is an advice (#651): with no alias of the first ID writing --spec-draft-n-max, and with the aliases unread,
  // the cell to be is made without it — never with a field guessed by its name.
  const noDepth = CATALOG.aliases.map((alias) => alias.id !== "draft-tokens" ? alias
    : { ...alias, commands: Object.fromEntries(Object.entries(alias.commands).filter(([id]) => id !== "E1")) });
  const depthOf = (data) => {
    bv.AliasCatalogReader.PAGE.data = data;
    const { config } = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES });
    return [config.SPEC_TYPE, config.SPEC_DRAFT_N_MAX ?? null];
  };
  out.depth = { placed: depthOf(CATALOG), noAlias: depthOf({ ...CATALOG, aliases: noDepth }), unread: depthOf(null) };
  // R0's other side: where the depth's alias held a role the runner's registry row keeps in a field, the depth would go into that field —
  // the launch names the fields of roles by the row of its runner (LaunchConfig.deps `aliases`). No role of the caravan holds the depth
  // today: the role here is the test's own, `draft-depth`, kept in SPEC_DRAFT_N_MAX.
  const runners = st.state.runners;
  st.setState({ ...st.state, runners: runners.map((row) => row.id !== "llama-server" ? row
    : { ...row, roleFields: { ...row.roleFields, "draft-depth": ["SPEC_DRAFT_N_MAX"] } }) });
  try {
    out.depth.role = depthOf({ ...CATALOG, roles: [{ id: "draft-depth", holder: "draft-tokens" }],
                               aliases: CATALOG.aliases.map((alias) => alias.id === "draft-tokens" ? { ...alias, role: "draft-depth" } : alias) });
  } finally {
    st.setState({ ...st.state, runners });
  }
  bv.AliasCatalogReader.PAGE.data = CATALOG;
}
{
  // #651 step 5.4c: the cell to be says its values by alias ID on the engine ID it is put on — its engine's first — when that ID starts
  // from its values: the caravan's defaults under (`under`), the model pick's advice and the roles of its draft over them, the launch's own
  // values over all (`values`). A value of the launch the ID's aliases do not take is named (`skipped`) and never sent. An ID that starts
  // from its fields, and aliases unread, say no values: the build is saved by its fields alone and stays on them.
  const roles = BV.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id }));
  const moved = { ...CATALOG, roles, engineIds: CATALOG.engineIds.map((row) => ({ ...row, fromCommands: row.number === "E1" })) };
  bv.AliasCatalogReader.PAGE.data = moved;
  const said = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { CTX_SIZE: "32768" },
                                 under: { parallel: 1, "kv-cache": "q8_0", context: 4096 },
                                 values: { context: 32768, "top-p": 1.5, ghost: "1", "kv-cache": "" } });
  // The plan's Start lays its place over them as over a kept build's (build-values.js PlannedBuild): a field of a role goes into the value
  // of its holder, any other field into the config.
  const laid = said.build?.laid?.({ MAIN_GPU: "1", DEVICE: "CUDA0" }) ?? null;
  const exact = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, exact: true, under: { parallel: 1 },
                                  values: { context: 8192 } });
  const strata = LaunchConfig.of({ host: "hotel", runner: "strata", file: IQ, values: { context: 8192 } });
  const over = said.build?.over?.({ RUNNER: "llama-server", KEPT: "1" }) ?? null;
  // #660 on values: a set's zero of the cache-ram alias is a value of the build, not an empty one.
  const zero = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, values: { "cache-ram": 0 } });
  // What the pick writes and the ID takes nowhere is named too: a role no alias holds there, an advice no alias's command writes.
  bv.AliasCatalogReader.PAGE.data = { ...moved, roles: roles.filter((one) => one.id !== "draft-type"),
                                      aliases: moved.aliases.filter((alias) => alias.id !== "draft-tokens") };
  const lacking = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, values: { context: 8192 } });
  // A build on values of an engine whose registry row says no roles is refused before anything is asked, as a kept one is.
  bv.AliasCatalogReader.PAGE.data = { ...moved, engineIds: moved.engineIds.map((row) => ({ ...row, fromCommands: ["E1", "E4"].includes(row.number) })) };
  const unroled = LaunchConfig.of({ host: "hotel", runner: "strata", file: IQ, name: "Flash · IQ2", values: { context: 8192 } });
  out.values = { values: said.values ?? null, skipped: said.skipped ?? null, laid: laid && { values: laid.values, device: laid.config.DEVICE },
                 exact: exact.values ?? null, strata: [strata.values ?? null, strata.skipped ?? null, strata.build?.values ?? null],
                 over: over && { config: over.config, same: JSON.stringify(over.values) === JSON.stringify(said.values) && over.aliases === said.build.aliases },
                 lacking: [lacking.values ?? null, lacking.skipped ?? null],
                 unplaced: [said, lacking, strata].map((one) => one.unplaced ?? null),
                 unroled: [unroled.values ?? null, unroled.build?.refusal ?? null],
                 zero: zero.values?.["cache-ram"] ?? null };
  // #651 step 5.4c, R2: beside its values a cell to be on such an ID keeps only the fields the controller names for its builds on values
  // (`serviceFields`); the role words of its values are laid on its view, for the readers of a role, and never on its config. A launch of
  // a saved build's own card keeps that build's fields (`exact`), and an ID on its fields keeps its config whole.
  const SERVICE = ["RUNNER", "MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE", "ALIAS", "N_GPU_LAYERS", "FIT", "ENABLE_METRICS",
                   "LLAMA_MODELS_DIR"];
  bv.AliasCatalogReader.PAGE.data = { ...moved, engineIds: moved.engineIds.map((row) => row.number === "E1" ? { ...row, serviceFields: SERVICE } : row) };
  const served = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, fields: { CTX_SIZE: "32768", TEMPERATURE: "0.6" },
                                   under: { parallel: 1 }, values: { context: 32768 } });
  const servedExact = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, exact: true, fields: { TEMPERATURE: "0.6" },
                                        values: { context: 8192 } });
  out.service = { keys: Object.keys(served.config).sort(), outside: Object.keys(served.config).filter((key) => !SERVICE.includes(key)),
                  model: served.config.MODEL_FILE ?? null, view: served.view?.[AliasRoles.KEY] ?? null,
                  roleInConfig: AliasRoles.KEY in served.config, exact: servedExact.config.TEMPERATURE ?? null,
                  fieldsWhole: "CTX_SIZE" in strata.config && strata.view === strata.config };
  // #651 step 5.4d: what the caravan sets at a new start — the card «По умолчанию» — is the start's own computation less the launch's own
  // values: its defaults and the words of the model pick, on the same engine ID, whatever the launch's own values and exactness.
  bv.AliasCatalogReader.PAGE.data = moved;
  const asked = { host: "hotel", runner: "llama-server", file: HERMES, under: { parallel: 1, "kv-cache": "q8_0" } };
  out.caravan = {
    said: LaunchConfig.caravan({ ...asked, values: { context: 32768, ghost: "1" }, exact: true }),
    start: LaunchConfig.of({ ...asked, values: {} }).values,
    fields: LaunchConfig.caravan({ host: "hotel", runner: "strata", file: IQ, values: { context: 8192 } }),
    none: LaunchConfig.caravan({ host: "hotel", runner: "llama-server", file: "" }),
  };
  bv.AliasCatalogReader.PAGE.data = null;
  out.caravan.unread = LaunchConfig.caravan(asked);
  const unread = LaunchConfig.of({ host: "hotel", runner: "llama-server", file: HERMES, values: { context: 8192 } });
  out.valuesUnread = [unread.values ?? null, unread.skipped ?? null, unread.build?.values ?? null];
  // The reader's Important 3 on !1149: while the aliases are not read, the cell to be is refused by the plan's Start as a kept one is —
  // which engine ID it is put on and what it starts from are not known —; an ID read to start from its fields goes as before.
  const { t } = await real("i18n.js");
  out.refusals = { unread: unread.build?.refusal ?? null, fields: strata.build?.refusal ?? null,
                   words: t("machinePlanUnread", { cell: HERMES }) };
  bv.AliasCatalogReader.PAGE.data = CATALOG;
}
out.missing = [LaunchConfig.of(null), LaunchConfig.of({ host: "", runner: "llama-server", file: HERMES }),
               LaunchConfig.of({ host: "hotel", runner: "llama-server", file: "" }),
               LaunchConfig.of({ host: "hotel", runner: "", file: HERMES }),
               LaunchConfig.of({ host: "hotel", runner: "no-such-runner", file: HERMES })];
''' + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js launch-config: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_launch_config.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8",
               "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js launch-config: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:3000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])

    HERMES = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/Hermes-4-70B-Q4_K_M.gguf"
    MM = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/mmproj-Hermes-4-70B-Q4_K_M.gguf"
    DRAFT = "Hermes-4-70B-GGUF/lmstudio-community/Q4_K_M/mtp-hermes-q8_0.gguf"
    fc = got["llama"]
    c = fc["config"]
    print("конфиг ячейки to be — из данных запуска:")
    check(c["RUNNER"] == "llama-server" and c["MODEL_FILE"] == HERMES
          and c["ALIAS"] == "hermes-4-70b-q4_k_m" and c["MMPROJ_FILE"] == MM and c["OFFLOAD_MMPROJ"] == "1"
          and c["SPEC_DRAFT_MODEL_FILE"] == DRAFT and c["SPEC_TYPE"] == "draft-mtp" and c["SPEC_DRAFT_N_MAX"] in (None, ""),
          f"движок, файл в его поле, имя и спутники, которые пишет выбор модели (проектор, драфтер, его тип); глубину черновика "
          f"сборка на полях не держит: алиас draft-tokens роли не держит (#651 шаг 5.4c, R0), её держат значения (проверка values); "
          f"negative: рука не пишет то, чего набор не просил (получено {json.dumps({k: c[k] for k in ('ALIAS', 'MMPROJ_FILE', 'SPEC_TYPE', 'SPEC_DRAFT_N_MAX')}, ensure_ascii=False)})")
    lv = got["values"]
    check(lv["values"] == {"parallel": "1", "context": "32768", "draft-type": "draft-mtp", "draft-layers": "999", "draft-tokens": "15"}
          and lv["skipped"] == ["Not sent to E1: Top-p = 1.5 — Out of range: 0–1.",
                                "Not sent to E1: ghost = 1 — no command on this engine ID"],
          "#651 шаг 5.4c: новая сборка на ID движка, что стартует из значений, — значения по ID алиаса словами, как их хранит "
          "контроллер: умолчания каравана снизу, роли черновика и глубина из совета модели над ними, значения запуска сверху, и пустое "
          "значение запуска снимает умолчание, а не названо; значение запуска, которого алиасы ID не берут, названо и не уходит "
          f"(получено {lv['values']}, {lv['skipped']})")
    check(lv["over"] == {"config": {"RUNNER": "llama-server", "KEPT": "1"}, "same": True},
          "#651 шаг 5.4c: сборка, которую сохраняет Старт плана, берёт конфиг, который держит старт, и не теряет значений "
          f"(получено {lv['over']})")
    check(lv["lacking"] == [{"context": "8192", "draft-layers": "999"},
                            ["Not written: no alias on E1 holds the role «Speculation type».",
                             "--spec-draft-n-max 15 — no alias on E1 has the flag --spec-draft-n-max."]],
          "#651 шаг 5.4c: роль выбора модели, которую на ID не держит ни один алиас, и совет, флаг которого не пишет ни одна команда, "
          f"названы и не уходят (получено {lv['lacking']})")
    check(lv["unplaced"] == [[], lv["lacking"][1], []],
          "#752: из неотправленного отдельно названо только то, что пишет выбор модели и ни одна настройка не берёт: значение самого запуска "
          f"стоит в своей строке таблицы и второй раз под командой не сказано (получено {lv['unplaced']})")
    check(lv["unroled"][0] == {"context": "8192"} and str(lv["unroled"][1] or "").startswith("The engine row of strata is not read")
          and "Flash · IQ2" in str(lv["unroled"][1]),
          "#651 шаг 5.4c: сборка на значениях движка, чья строка реестра не называет ролей, отказана словами до вопроса, как "
          f"хранимая (получено {lv['unroled']})")
    check(lv["values"] is not None and lv["laid"] == {"values": {**lv["values"], "primary-gpu": "1"}, "device": "CUDA0"},
          "#651 шаг 5.4c: Старт плана кладёт место на карте в значения новой сборки, как в значения хранимой: поле роли — в значение "
          f"её держателя, другое поле — в конфиг (получено {lv['laid']})")
    check(lv["exact"] == {"context": "8192"},
          "#651 шаг 5.4c: запуск точных настроек несёт свои значения и никаких других — без умолчаний каравана и без слов выбора "
          f"модели, как MachineBuild.kept держит его поля (получено {lv['exact']})")
    sv = got["service"]
    check(sv["outside"] == [] and "CTX_SIZE" not in sv["keys"] and "TEMPERATURE" not in sv["keys"] and sv["model"] == HERMES
          and "N_GPU_LAYERS" in sv["keys"] and sv["roleInConfig"] is False,
          "#651 шаг 5.4c, R2: новая сборка на ID, что стартует из значений, держит рядом со значениями только служебные поля, которые "
          "называет контроллер: поле алиаса (окно, температура) — второе слово того, что говорит значение, и его нет "
          f"(получено {sv['keys']}, лишние {sv['outside']})")
    check(isinstance(sv["view"], dict) and sv["view"].get("context") == "32768" and sv["view"].get("parallel") == "1",
          "#651 шаг 5.4c: слова ролей из значений лежат в виде сборки для читателей роли (проверки старта, потолок памяти), "
          f"а не в её конфиге (получено {sv['view']})")
    check(sv["exact"] == "0.6" and sv["fieldsWhole"] is True,
          "#651 шаг 5.4c, negative: запуск своей карточки сохранённой сборки держит её поля, а ID на полях держит конфиг целиком "
          f"(получено {sv['exact']}, {sv['fieldsWhole']})")
    cv = got.get("caravan") or {}
    check(cv.get("said") == {"state": "values", "id": "E1", "values": cv.get("start")}
          and cv.get("start") == {"parallel": "1", "kv-cache": "q8_0", "draft-type": "draft-mtp", "draft-layers": "999", "draft-tokens": "15"},
          "#651 шаг 5.4d: карточка «По умолчанию» берёт то, что задаёт караван при новом старте, — тем же расчётом, что старт, без своих "
          f"значений запуска и без его точности (получено {cv.get('said')}, старт {cv.get('start')})")
    check(cv.get("fields") == {"state": "fields", "id": "E4", "values": {}} and cv.get("unread") == {"state": "unread", "id": "", "values": {}}
          and cv.get("none") == {"state": "none", "id": "", "values": {}},
          "#651 шаг 5.4d, negative: ID на полях — значений алиасов нет; алиасы не прочитаны — так и сказано; без файла — ничего "
          f"(получено {cv.get('fields')}, {cv.get('unread')}, {cv.get('none')})")
    check(lv["strata"] == [None, [], None] and got["valuesUnread"] == [None, [], None],
          "#651 шаг 5.4c, negative: ID, что стартует по полям, и непрочитанные алиасы — значений нет и ничего не названо: "
          f"сохранение решает по полям, как раньше (получено {lv['strata']}, {got['valuesUnread']})")
    refusals = got["refusals"]
    check(refusals["unread"] == refusals["words"] and "machinePlanUnread" not in refusals["words"] and refusals["fields"] == "",
          "Ревью, Important 3: алиасы не прочитаны — Старт плана отказывает новой сборке, как сохранённой (machinePlanUnread); "
          f"negative: ID, прочитанный на полях, идёт по полям без отказа, как раньше (получено {refusals})")
    depth = got["depth"]
    check(all(depth[case][0] == "draft-mtp" and depth[case][1] in (None, "") for case in ("placed", "noAlias", "unread")),
          "глубина черновика — совет по флагу, и правило совета кладёт её на алиас draft-tokens; у запуска на полях этот алиас роли "
          "не держит, и ни одно поле глубину не держит (#651 шаг 5.4c, R0), включая SPEC_DRAFT_N_MAX; "
          "negative: тип пишется по роли draft-type и без алиаса глубины, и с непрочитанными алиасами; на айдишнике, что стартует "
          f"из значений, глубина уходит значением draft-tokens (проверка values) (получено {depth})")
    check(depth["role"] == ["draft-mtp", "15"],
          "R0, вторая сторона: держи алиас глубины роль, которую строка реестра движка хранит в поле (роль теста draft-depth → "
          "SPEC_DRAFT_N_MAX), — запуск на полях пишет глубину 15 в это поле: сборщик берёт поля ролей по строке своего раннера "
          f"(LaunchConfig.deps aliases) (получено {depth['role']})")
    check(c["CTX_SIZE"] == "65536" and c["TEMPERATURE"] == "0.6" and c["PARALLEL"] == "1" and c["BATCH_SIZE"] == "1024"
          and c["UBATCH_SIZE"] == "1024" and c["N_GPU_LAYERS"] == "999" and c["CACHE_TYPE_K"] == "q8_0"
          and c["CACHE_TYPE_V"] == "q8_0" and c["ENABLE_FLASH_ATTN"] == "1" and c["ENABLE_JINJA"] == "1"
          and c["ENABLE_WEBUI"] == "1" and c["LLAMA_MODELS_DIR"] == "~/llama-model-cache",
          "поля набора поверх значений по умолчанию новой ячейки той же машины; кэш-папка машины, а не контроллера")
    check(c["WHISPER_MODEL"] == "" and c["MOONSHINE_MODEL"] == "en" and c["SEAMLESS_TGT_LANG"] == "rus"
          and c["TRANSLATE_MODEL"] == json.loads(CellFiles.named("nllb_models.json").read_text())["default"] and c["TRANSLATE_SRC_LANG"] == "eng_Latn"
          and c["TRANSLATE_TGT_LANG"] == "rus_Cyrl" and c["TTS_ENGINE"] == "xtts" and c["STRATA_KV"] == "int8"
          and c["STRATA_DRAFT_VOCAB"] == "cyrillic",
          "свои слова панелей движков — те же, с которыми форма открывает новую ячейку (значение движка, а не выдуманное рядом); "
          "модель NLLB — та, что пакет выбирает по умолчанию (nllb_models.json, #228)")
    check("KV_OFFLOAD" not in c and "MMAP" not in c and "ENABLE_METRICS" not in c and c["ENABLE_TOOLS"] == "0",
          "negative: переключатель, оставленный движку, без ключа (#667; не «0» скрытой формы, issue #122); box, который форма "
          "называет сама, говорит «0»")
    check(got["cache"] == [["0", []]] * 5 and not got["otherCache"],
          f"#660: ноль в поле роли cache-ram проходит через сохранение всех пяти движков, у vLLM нет чужого поля {got['cache']}")
    check(got["values"]["zero"] == "0",
          f"#660, #651 5.4c: ноль набора на ID, что стартует из значений, — значение алиаса «0», а не пустое (получено {got['values']['zero']})")
    check(got["expertConfig"] == [["", "1", "0"], ["8", "0", "0"]],
          f"сборка держит только сказанный режим экспертов и явный FIT=0 (получено {got['expertConfig']})")
    check(fc["cacheModels"] is True, "переключатель «держать модели» — как у новой ячейки этой машины")
    check("PORT" not in c and "22077" not in json.dumps(fc),
          "negative: порта нет, даже когда его передали — порт арендует скаут при старте")
    check(fc["diff"] == [] and fc["sameSet"] is True,
          f"тот же конфиг прочитан формой: поля в поле, тот же набор ключей — форма сохранила бы ровно это "
          f"(расхождений {len(fc['diff'])}: {fc['diff'][:4]})")
    stated = ["ENABLE_JINJA", "ENABLE_FLASH_ATTN", "ENABLE_WEBUI", "OFFLOAD_MMPROJ"]  # the launch states these: the defaults of a new cell, and its projector by its model
    unsaid = [f for f in ["CPU_STRICT", "KV_OFFLOAD", "MMAP", "FIT", "CACHE_PROMPT", "ENABLE_PROPS", "ENABLE_SLOTS", "SKIP_CHAT_PARSING", "ENABLE_THINKING",
                          "OP_OFFLOAD", "REPACK", "WARMUP", "ENABLE_METRICS", "ENABLE_JINJA", "ENABLE_FLASH_ATTN", "ENABLE_CONT_BATCHING", "ENABLE_WEBUI",
                          "OFFLOAD_MMPROJ"] if f not in stated]
    check(got["keys"] == {"missing": ["BASALT_VISION", "BASALT_RESIDENT_GIB", "STRATA_DEVICES", "STRATA_LOOP"], "unsaid": unsaid, "extra": []},
          f"тот же набор значений, что пишет Save формы: поля Basalt, DeepSeek и Loop сборки Qwen4 относятся к своим раннерам; "
          f"необязательный переключатель, о котором запуск молчит, без ключа — не пустой (#667) (получено {got['keys']})")
    check(got["lists"] == [],
          f"каждое поле списков формы есть и в конфиге сборки — один словарь полей, не второй (не хватает {got['lists']})")

    print()
    v = got["vllm"]["config"]
    check(v["RUNNER"] == "vllm" and v["VLLM_MODEL"] == "Qwen3-8B/Qwen/BF16" and v["ALIAS"] == "qwen3-8b"
          and v["MODEL_FILE"] == "" and v["MMPROJ_FILE"] == "" and v["SPEC_DRAFT_MODEL_FILE"] == ""
          and v["MAX_MODEL_LEN"] == "8192" and got["vllm"]["diff"] == [] and got["vllm"]["cacheModels"] is True,
          "vLLM: модель в её собственном поле, имя артефакта, а не папки формата; чужие файлы llama.cpp не унесены (issue #122)")
    w = got["whisper"]["config"]
    check(w["RUNNER"] == "whisper" and w["WHISPER_MODEL"] == "large-v3-turbo" and w["MODEL_FILE"] == ""
          and w["ALIAS"] == "faster-whisper-large-v3-turbo" and got["whisper"]["diff"] == [],
          "whisper: слово носителя из выбранного файла, а не путь; библиотека не стала моделью llama.cpp")
    check(got["basalt"] == {"mode": "dynamic", "diff": [], "sameSet": True, "automatic": False, "other": False},
          "Basalt сохраняет режим приёма изображений в конструкторе и редакторе. Поле пишется только при явном выборе для Basalt")
    budget = got["budget"]
    check(budget.get("typed") == "30" and budget["diff"] == [] and budget["sameSet"] is True,
          f"#337: бюджет экспертов, введённый в шаге «Настройки», доходит до конфига сборки, и форма читает тот же конфиг (получено {budget})")
    check(budget["applied"] == {"experts-in-ram-gib": 30} and budget.get("fromSet") == {"experts-in-ram-gib": "30"}
          and budget["fromSetField"] is False,
          "#337, #651 5.4c: значение алиаса experts-in-ram-gib из набора (/params) на ID, что стартует из значений, уходит значением "
          "по ID алиаса, словом, как его хранит контроллер; поля BASALT_RESIDENT_GIB у сборки нет "
          f"(получено {budget['applied']}, {budget.get('fromSet')})")
    check(budget["onFields"] == [{}, ["launchSetOnFields"]],
          "#651 5.4c: на ID, что стоит на полях, значение набора названо (launchSetOnFields) и не уходит: страница не пишет поле "
          f"из набора (получено {budget['onFields']})")
    check(budget["empty"] is False and budget["automatic"] is False,
          "#337: пустое поле — не значение: в конфиге его нет, бюджет считает караван (#327)")
    check(budget["other"] is False and budget["otherSkipped"] == ["launchNoCarrier"] and budget["otherValues"] == {},
          "#337, negative: сборка другого движка поле не хранит, а алиас у llama.cpp пропущен — у него нет команды на этом ID")
    check(got["carried"] == {"lined": ["dynamic", "30"], "unlined": [None, None], "empty": ["dynamic", None]},
          "#651, 5.4c: поле панели одного движка держит строка старта этого движка (`start.fields`), а не смысл словаря. "
          f"Без строки поля нет, пустое поле — не значение (получено {got.get('carried')})")
    panel = div_block((ROOT / "static" / "index.html").read_text(encoding="utf-8"), 'id="tr-basaltFields"')
    field = re.search(r'<input id="tr-BASALT_RESIDENT_GIB"[^>]*>', panel)
    bounds = field and re.search(r'type="number" min="(\d+)" max="(\d+)" step="1"', field.group(0))
    check(bounds is not None and [int(bounds.group(1)), int(bounds.group(2))] == [budget["kind"]["min"], budget["kind"]["max"]],
          f"#337: поле бюджета — целое число внутри панели Basalt, его границы — шаблон алиаса в каталоге ({budget['kind']})")
    check(got["engineId"] == {"picked": "E9", "none": "E1", "other": "E1"},
          "issue #720: запуск несёт айдишник, который выбрали в окне сборки, и сохранение плана называет его; negative: без айдишника "
          f"или с айдишником другого движка — первый айдишник движка запуска (получено {got['engineId']})")
    check(got["strata"] == ["", "Original/ISTA/IQ2_XS/mtp-q2_0.gguf", "Original/ISTA/IQ2_XS/mtp-q2_0.gguf",
                            "/scout/models/manual-packed.gguf"],
          "Strata chooses only a catalogued packed MTP layer, including for a stale override, and keeps an explicit scout path")
    deepseek = got["deepseek"]
    check(deepseek["picked"] == "CUDA1" and deepseek["model"].endswith("-00001-of-00006.gguf")
          and deepseek["sameSet"] is True and deepseek["diff"] == [] and not deepseek["automatic"] and not deepseek["other"],
          "Strata · DeepSeek: запуск без формы сохраняет выбор GPU 1, форма читает тот же конфиг. Без выбора и у других раннеров поля нет")
    loop = got["loop"]
    check(loop["ignored"] and loop["on"] == "1" and loop["word"] == "1" and loop["model"].endswith(".strata") and loop["diff"] == []
          and loop["sameSet"] is True and loop["extra"] == [],
          f"#547: Loop сборки Qwen4-35B-A3B, сказанный набором («1», « On »), — в конфиге сборки «1», и Save формы читает тот же "
          f"конфиг; поле есть в словаре полей конфига (получено {loop})")
    check(loop["off"] == [False, False, False] and loop["unsaid"] is False,
          "#547, negative: Loop выключен («0», пусто, «no») или не сказан — ключа в конфиге нет: у Strata Loop по умолчанию выключен")
    check(loop["pack"] is False and loop["other"] is False,
          "#547, negative: у пакета Flash-Next и у llama.cpp поля нет — пакету контроллер отказал бы словами (#530), у llama.cpp Loop нет")
    check(loop["boxed"] == {"build": "1", "pack": None, "unticked": None},
          f"#547: Save формы — отмеченный переключатель у сборки даёт «1»; negative: отметка под скрытым переключателем (пакет "
          f"Flash-Next) и снятая отметка не дают ничего (получено {loop['boxed']})")
    held = got["held"]
    check(held and held["config"] == got["llama"]["config"] and held["cacheModels"] is True,
          "negative: окно ячейки держит несохранённые правки ДРУГОЙ ячейки — конфиг запуска тот же, форму не спрашивали")
    check(got["missing"] == [None, None, None, None, None],
          "negative: без запуска, машины, файла, движка или с движком, которого караван не знает, — ничего")

    src = (ROOT / "static" / "js" / "launch-config.js").read_text(encoding="utf-8")
    check(not re.search(r"CELL_FORM|hidden:\s*true|\.fill\(|readConfigForm|applyConfigToForm|\$\(?", src),
          "negative: модуль не трогает форму — ни fill, ни скрытого окна, ни CELL_FORM, ни чтения из полей")

    html = (ROOT / "static" / "index.html").read_text(encoding="utf-8")
    drift = []
    for field, word in got["panel"].items():
        i = html.find(f'id="tr-{field}"')
        if i < 0:
            drift.append(f"{field}: поля нет в форме")
            continue
        # Only a select marks its own default (a `selected` option); a typed field says nothing until it is filled from the data.
        if not re.search(r"<select[^>]*$", html[html.rfind("<", 0, i):i + len(f'id="tr-{field}"')]):
            continue
        seg = html[i:html.find("</select>", i)]
        marked = re.findall(r'<option[^>]*value="([^"]*)"[^>]*selected|<option[^>]*selected[^>]*value="([^"]*)"', seg)
        value = next((a or b for a, b in marked), None)
        if value != word:
            drift.append(f"{field}: форма рисует {value!r}, данные говорят {word!r}")
    check(drift == [], f"слова панели — одни и те же в данных и в разметке, которую форма показывает (расхождения: {drift})")

    print()
    if _fail:
        print(f"js launch-config FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js launch-config OK: конфиг ячейки to be собран из данных теми же правилами, что пишет форма — значениями, с негативами")
    return 0


if __name__ == "__main__":
    sys.exit(main())
