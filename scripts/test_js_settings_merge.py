#!/usr/bin/env python3
"""«Apply» of the settings writes only what the person changed, over the record as it is saved now (issue #750): the whole way of it, on the real form.

The tab (static/js/cell-settings.js), the form (remote-cells.js `CellForm`, form.js, llama-edit.js), the save and the memory of what waits for a restart
are loaded FOR REAL. Made up are the page's elements, as test_js_remote_cells.py makes them up (`KEPT_FORM`), and the controller: it keeps what it is
sent, and a reading of the board says what it keeps. Every request is compared whole: the record before, one change, the record after.

  * the form of a saved assembly opens on its record alone: no projector, no draft, no alias and no move to the processor of its own;
  * a projector and a draft taken away — here or by somebody else — do not come back into their lists, whatever draws the lists again, and are not weighed;
  * one change, one word of the record: an assembly on values, one on fields, a field of the second half, an erased one, the cache switch, the engine ID,
    another model with what a pick writes; the train's place of the projector stays with the rest;
  * the record is read again after the person's «OK»; read in vain, or the assembly gone, nothing is sent and what was typed waits;
  * a save names the record the person's words were typed over (#787). Another one is saved by then, the form not having read it: nothing is written, what
    changed is named as the page names it, the typed words stay, and the second «Apply» writes them over it and leaves the rest of it;
  * the rules of a save (`cellConfigChecked`) look at what is sent, not at the form;
  * somebody else's number comes into the open tab by itself, with no filling of the form; what the person typed stays, and «Now saved» is said under it;
    «Discard» gives the numbers saved now; a model somebody else changed fills the form again, and the person's words are put back;
  * while the question or the save is on its way nothing comes into the form, and a reading that set out before the save's answer brings nothing back;
  * two tabs of one assembly: each one's «Apply» leaves the other's word;
  * a number changed and changed back over a running process: nothing waits for a restart, though somebody else saved between.

Run: python3 scripts/test_js_settings_merge.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from test_js_remote_cells import KEPT_FORM, PREAMBLE, STUBS, en  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
WORDS = {key: en(key) for key in ("savedAfterRestart", "cwDirtyRunning", "bvSavedNow", "bvSavedNone", "bvSavedOther", "buildRecoveryChanged", "buildChangedMeanwhile", "cwDirtyMore", "bvEngineId", "bvOntoValues",
                                    "pathNodePlace", "partProjector", "partDraft", "saved", "cacheModelsTitle", "bvOn", "bvOff")}

PROBE = PREAMBLE + KEPT_FORM + r"""
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const { CellSettings } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href);
const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);
const memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);
const { CellLines } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-lines.js").href);
const { HeldControl } = await import(pathToFileURL(process.env.JS_ROOT + "/held-control.js").href);
const { SettingsPaint } = await import(pathToFileURL(process.env.JS_ROOT + "/settings-paint.js").href);
const { Page } = await import("./_js_dom.mjs");
const SAVE = "/api/topology/server-cell/save-config", W = __WORDS__;
const pass = [];
const eq = (got, want, why) => { assert.deepEqual(got, want, why); pass.push(why); };
const clone = (one) => structuredClone(one);

const alias = (id, role, template, words, more = {}) => ({ id, name: `The ${id}`, comment: "", group: "g", place: 0, role, template, commands: { E1: { words }, E2: { words }, ...more } });
const NUMBER = { type: "number", integer: true, min: 0 };
const aliases = [alias("wave", "context", NUMBER, ["--ctx-size", "{v}"]), alias("slots", "parallel", NUMBER, ["--parallel", "{v}"]), alias("experts", "experts-in-ram-gib", NUMBER, ["--experts", "{v}"]),
  alias("cache", "kv-cache", { type: "text" }, ["--cache-type-k", "{v}", "--cache-type-v", "{v}"]), alias("kind", "draft-type", { type: "text" }, ["--spec-type", "{v}"]),
  alias("layers", "draft-layers", NUMBER, ["--gpu-layers-draft", "{v}"]),
  { ...alias("flash", "flash-attention", { type: "boolean" }), commands: Object.fromEntries(["E1", "E2"].map((id) => [id, { on: ["--flash-attn", "on"], off: ["--flash-attn", "off"] }])) }];
const ANSWER = { ok: true, groups: [{ id: "g", label: "Group" }], aliases, unread: 0, roles: aliases.map((one) => ({ id: one.role, holder: one.id })),
  engineIds: [...["E1", "E2"].map((number) => ({ number, engine: "llama-server", name: "", version: { kind: "package" }, resolvedVersion: "v1", fromCommands: true })),
    { number: "E3", engine: "prism", name: "", version: { kind: "package" }, resolvedVersion: "v1", fromCommands: true }, { number: "E7", engine: "vllm", name: "", fromCommands: false }] };

const MODELS = [{ kind: "model", path: "m/a.gguf", sizeGb: 1, suggestedMmproj: "m/p.gguf", compatibleMmprojs: ["m/p.gguf"], suggestedDraft: "m/d.gguf", compatibleDrafts: ["m/d.gguf"] },
  { kind: "model", path: "n/b.gguf", sizeGb: 1, suggestedMmproj: "", suggestedDraft: "" },
  { kind: "mmproj", path: "m/p.gguf", sizeGb: 1 }, { kind: "draft", path: "m/d.gguf", sizeGb: 1 }];
// A record an agent made: a few fields, a word nobody said, the train's own field.
const VALUES = { config: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", MMPROJ_FILE: "m/p.gguf", OFFLOAD_MMPROJ: "1", DEVICE: "CUDA1,CUDA0", N_GPU_LAYERS: "999", CHAT_TEMPLATE_FILE: null,
  trainLayout: { projector: 0 } }, values: { wave: "8192", experts: "30", slots: "2" }, engineId: "E1", cacheModels: true };
const FIELDS = { config: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", CTX_SIZE: "8192" }, values: null, engineId: "", cacheModels: false };
const sorted = (one) => (one && typeof one === "object" && !Array.isArray(one) ? Object.fromEntries(Object.entries(one).sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, word]) => [key, sorted(word)])) : one);
const but = (record, { config = {}, values = {}, ...rest } = {}) => ({ ...record, config: { ...record.config, ...config }, values: record.values && { ...record.values, ...values }, ...rest });

/** The page of one saved assembly, open on its settings; `hands` does what the person and the others do. Two pages share nothing. */
const page = (record, hands, { models = MODELS, run = {}, gpus = [], answers = { saved: true } } = {}) => reset() || __kept(record.config, { models, story: async (fake) => {
  const kept = { now: clone(record) };                                     // what the controller keeps
  const row = () => ({ isSlot: true, clientId: "h1", cellId: "c22031", port: null, phase: "running", pid: 41, startedAt: 1000, model: "a", ...run, slotConfig: clone(kept.now.config),
    slotValues: clone(kept.now.values), engineId: kept.now.engineId, cacheModels: kept.now.cacheModels });
  const board = (servers) => ({ ...st.topology, hosts: [{ id: "h1", gpus }], nodes: [{ id: "h1", role: "host", servers }] });
  st.setTopology(board([row()]));
  bv.AliasCatalogReader.PAGE.data = ANSWER;
  // The bar's place as a browser has it: its buttons are made of its markup; one written over leaves the keyboard to nobody, and a shut one takes none.
  const nobody = { dataset: {}, closest: () => null }, ofBar = (one) => one.startsWith("[data-cell-window-foot") || one.startsWith("[data-setting-foot]");
  const bar = () => {
    const el = { dataset: { cellWindowFoot: "c22031", running: "1" }, isConnected: true, html: "", buttons: [], closest: (one) => (one.includes("[data-setting-foot]") ? el : null),
      focus() { doc.activeElement = el; }, querySelector: (one) => (el.html.includes(one.slice(1, -1)) ? {} : null), get innerHTML() { return el.html; }, set innerHTML(html) {
        for (const one of el.buttons) one.isConnected = false;
        if (el.buttons.includes(doc.activeElement)) doc.activeElement = nobody;
        el.html = html;
        el.buttons = [...html.matchAll(/<button[^>]* data-t="([^"]+)" data-t-id="([^"]+)"([^>]*)>/g)].map(([, t, tId, rest]) => {
          const one = { dataset: { t, tId }, disabled: rest.includes("disabled"), isConnected: true, closest: el.closest, focus() { if (!one.disabled) doc.activeElement = one; } };
          return one;
        });
      } };
    return el;
  };
  const doc = { activeElement: nobody, querySelector: (one) => (ofBar(one) && !one.endsWith("> *") ? slot : null), querySelectorAll: (one) => (ofBar(one) ? slot.buttons : []), getElementById: () => null, addEventListener() {} };
  let slot = bar();
  /** The keyboard: put on a button of the bar, taken by a dialog that gives it to nobody, asked where it is; and the block of the build written anew under it. */
  const keys = { on: (name) => slot.buttons.find((one) => one.dataset.t === `cell-window-${name}`).focus(), lost: () => { doc.activeElement = nobody; },
    at: () => (doc.activeElement === slot ? "place" : doc.activeElement.dataset.t?.replace("cell-window-", "") ?? doc.activeElement.id ?? "nobody"),
    anew: () => { const held = HeldControl.in(doc); for (const one of [slot, ...slot.buttons]) one.isConnected = false; keys.lost(); slot = bar(); slot.innerHTML = tab.footHtml("c22031", { running: true }); held?.back(doc); } };
  const lines = [];
  const tab = new CellSettings({ aliases: bv.AliasCatalogReader.PAGE, catalog: { data: {}, read: async () => ({}) }, draft: () => new Promise(() => {}),
    line: async (...asked) => { lines.push(asked); return null; } });
  tab.bind(doc, { form: rc.CELL_FORM, confirm: async () => true });
  const filled = { times: 0 };
  rc.CELL_FORM.on("filled", () => { filled.times += 1; });
  /** A reading of the board: it sets out, lands and is followed, as `refreshTopology` does it. */
  const reads = (servers = [row()], number = st.TOPOLOGY_READINGS.setOut()) => { if (st.TOPOLOGY_READINGS.land(number, board(servers))) tab.followBoard(doc); };
  const order = [];
  globalThis.__stubReturns["dialogs.appConfirm"] = async () => { order.push("asked"); return true; };
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { order.push("read"); reads(); };
  const sent = [], seen = [];                                             // the requests the controller took, and what the page said it had read with each request
  globalThis.__fetchReply[SAVE] = ({ body }) => {
    const { cellId, read, ...said } = JSON.parse(body);
    seen.push(read); assert.equal(cellId, "c22031");
    // The rule of the controller (server_cells/opened.rs, #787): a record that is not the one the page read is written over by nobody.
    if (read && JSON.stringify(sorted(read)) !== JSON.stringify(sorted(kept.now))) {
      order.push("refused");
      return { __status: 409, error: "changed", key: "buildChangedMeanwhile", params: { fields: "as the controller names it" } };
    }
    order.push("sent"); sent.push(said);
    // The controller keeps the config and the values as they are sent, and an engine ID it is not sent stays. A lock said off is no word of its own.
    const { ENABLE_MLOCK, ...config } = said.config;
    kept.now = { config: ENABLE_MLOCK === "0" ? config : said.config, values: said.values ?? kept.now.values, engineId: said.engineId ?? kept.now.engineId, cacheModels: said.cacheModels === true };
    return { ok: true, cellId, ...(answers.saved && { saved: clone(kept.now) }) };
  };
  const set = (field, word) => { rc.CELL_FORM.set(field, word); tab.sync(doc); };
  const foot = () => slot.innerHTML.replace(/<button.*?<\/button>/g, "").replace(/<[^>]*>/g, "").trim();
  const toast = () => { const el = fake("toast"), said = el.innerHTML || el.textContent; Object.assign(el, { innerHTML: "", textContent: "" }); return said; };
  assert.equal(await tab.open("c22031", doc), true);
  return hands({ tab, doc, fake, kept, reads, row, sent, seen, order, set, foot, toast, filled, lines, keys, apply: () => tab.apply(doc), html: () => tab.html("c22031"),
    value: (id) => rc.CELL_FORM.valuesNow()?.[id] ?? null, others: (change) => { kept.now = but(kept.now, change); } });
} });
/** «Apply» of one change over `record`: the record the controller keeps after it. */
const applied = (record, change, options) => page(record, async (all) => {
  await change(all);
  assert.equal(await all.apply(), true, `not applied: ${all.toast()} ${all.order}`);
  assert.equal(all.sent.length, 1);
  assert.equal(all.tab.pending(), false, `nothing is left to apply: ${all.foot()}`);
  const { engineId = "", values = null, ...rest } = all.sent[0];
  return { ...rest, engineId, values };
}, options);
/** Whether `words` stand in the row of alias `id`. */
const NOTE = (words) => words.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const saysUnder = (html, id, words) => new RegExp(`data-cw-alias="${id}"(?:(?!data-cw-alias=)[\\s\\S])*${NOTE(words)}`).test(html);
const COVER = { config: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf" }, values: { wave: "8192" }, engineId: "E1", cacheModels: false };
const [STRATA, PRISM] = ["strata", "prism"].map((id) => JSON.parse(readFileSync(process.env.JS_ROOT + "/../../contract/controller.json", "utf8")).runners.find((row) => row.id === id));

// ── the form of a saved assembly says its record ──
eq(await page(COVER, async ({ fake, tab, foot }) => [["ALIAS", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE", "N_GPU_LAYERS"].map((field) => fake(`tr-${field}`).value), rc.CELL_FORM.valuesNow(), tab.pending(), foot()]),
  [["", "", "", ""], { wave: "8192" }, false, ""], "a record with no projector, draft or alias opens with none, though the library suggests them: the page shows what a start will do");
eq(await page(but(COVER, { config: { N_GPU_LAYERS: "999", DEVICE: "CUDA0" } }), async ({ fake, tab }) => [fake("tr-N_GPU_LAYERS").value, fake("tr-DEVICE").value, tab.pending()],
  { models: [{ ...MODELS[0], capability: "embedding_likely" }], gpus: [{ index: 0, name: "Card", memoryTotalMiB: 24576 }] }), ["999", "CUDA0", false],
  "an embedding model saved on a card is not moved to the processor by being looked at");
for (const record of [but(COVER, { config: { SPEC_DRAFT_MODEL_FILE: "m/d.gguf" } }), { ...COVER, config: { ...COVER.config, SPEC_DRAFT_MODEL_FILE: "m/d.gguf" }, values: null, engineId: "" }])
  eq(await page(record, async ({ fake, tab }) => [fake("tr-SPEC_DRAFT_MODEL_FILE").value, fake("tr-SPEC_TYPE").value, fake("tr-SPEC_DRAFT_N_GPU_LAYERS").value, rc.CELL_FORM.valuesNow(), tab.pending()]),
    ["m/d.gguf", "", "", record.values, false], `a draft saved with no kind of speculation beside it, on ${record.values ? "values" : "fields"}: the page does not add one`);
eq(await page(but(COVER, { config: { MMPROJ_FILE: "other/p.gguf", SPEC_DRAFT_MODEL_FILE: "other/d.gguf" } }), async ({ fake }) => {
  const read = () => ["MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"].map((field) => fake(`tr-${field}`).value), first = read();
  fm.renderModelSelects("tr-");                                         // the machine's list of copies came
  const again = read();
  fake("tr-MODEL_FILE").value = "n/b.gguf"; fm.renderModelSelects("tr-");
  return [first, again, read()];
}), [["other/p.gguf", "other/d.gguf"], ["other/p.gguf", "other/d.gguf"], ["", ""]], "a projector and a draft the assembly is saved with stay, whatever the library pairs with its model; beside another model they are not its own");

eq(await page({ config: { RUNNER: "strata", MODEL_FILE: "m/a.gguf" }, values: null, engineId: "", cacheModels: false }, async ({ fake, tab }) => {
  const list = fake("tr-SPEC_DRAFT_MODEL_FILE"), offered = [];
  st.setState({ ...st.state, runners: [...st.state.runners, STRATA] });
  list.appendChild = (one) => { offered.push(one.value); };
  fm.renderModelSelects("tr-");
  return [offered, list.value, tab.pending()];
}, { models: [{ ...MODELS[0], compatibleStrataDrafts: ["m/d.gguf"] }, ...MODELS.slice(2)] }), [["", "m/d.gguf"], "", false],
  "Strata pairs a draft with the model, and the assembly is saved with none: the list has a row for none, or a browser would show the first draft as the one saved");

// ── a file taken away in its list stays away ──
// The lists are written anew by the machine's answer of its copies of the models, by another engine. An empty list is what the person chose
// («Text only», «No draft»), or what somebody else saved: the file of the record the form was opened on does not come back into it.
const PAIRED = but(VALUES, { config: { SPEC_DRAFT_MODEL_FILE: "m/d.gguf" } }), COPIES = "/api/topology/client-llama/list-cache?hostId=h1";
for (const [field, file, size] of [["MMPROJ_FILE", "m/p.gguf", "mmprojSize"], ["SPEC_DRAFT_MODEL_FILE", "m/d.gguf", "draftSize"]]) {
  // The projector's place goes with the projector, and every place with the engine (train-places.js).
  const without = but(PAIRED, { config: { [field]: "", ...(field === "MMPROJ_FILE" && { trainLayout: {} }) } }), onE3 = { ...but(without, { config: { RUNNER: "prism", trainLayout: {} } }), engineId: "E3" };
  const own = (hands) => page(PAIRED, async (all) => {
    const list = all.fake(`tr-${field}`);
    st.setState({ ...st.state, runners: [...st.state.runners, PRISM] });
    return hands({ ...all, list, clear: () => { fm.mcSelectItem(list, ""); all.tab.sync(all.doc); } });
  });
  eq(await own(async ({ list, clear, tab, doc, foot, apply, kept }) => {
    const opened = list.value; clear(); tab.takeId("E3", doc);
    const seen = [opened, list.value, foot().includes(field)];
    await apply();
    return [seen, kept.now, list.value, tab.pending()];
  }), [[file, "", true], onE3, "", false], `${field} taken away and another engine picked in the same tab: the bar names both, and the record is written without the file`);
  eq(await own(async ({ list, clear, foot, apply, kept }) => {
    clear(); fm.renderModelSelects("tr-");                               // the machine's answer of its copies comes
    const seen = [list.value, foot().includes(field)];
    await apply();
    return [seen, kept.now];
  }), [["", true], without], `${field} taken away before the machine answered what copies it holds: the answer brings no file back`);
  eq(await own(async ({ list, others, reads, tab, doc, foot, apply, kept }) => {
    others({ config: { [field]: "" } }); reads();
    const theirs = list.value; tab.takeId("E3", doc);
    const seen = [theirs, list.value, foot().includes(field)];
    await apply();
    return [seen, kept.now];
  }), [["", "", false], onE3], `${field} taken away by somebody else, and an engine picked here: «Apply» leaves their change in the record`);
  eq(await own(async ({ list, clear, tab }) => {
    const whole = memory.estimateRuntimeMemoryGb("tr-")[size]; clear();
    const less = memory.estimateRuntimeMemoryGb("tr-")[size]; tab.discard();
    return [whole, less, list.value, memory.estimateRuntimeMemoryGb("tr-")[size], tab.pending()];
  }), [1, 0, file, 1, false], `${field}: the memory the build takes is counted without the file taken away, and «Discard» brings both back`);
}

eq(await page({ config: { RUNNER: "llama-server" }, values: null, engineId: "", cacheModels: false }, async ({ fake, tab }) => {
  const seen = () => [fake("tr-MODEL_FILE").value, rc.CELL_FORM.read().MODEL_FILE, memory.estimateRuntimeMemoryGb("tr-").modelSize], first = seen();
  fm.renderModelSelects("tr-");
  return [first, seen(), tab.pending()];
}), [["", "", 0], ["", "", 0], false], "a record that names no model: no model stands in the list, or a browser would show the first one of the library as the build's and weigh it");

// ── one change, one word of the record ──
eq(await applied(VALUES, ({ tab, doc }) => tab.setValue("wave", "9216", doc)), but(VALUES, { values: { wave: "9216" } }), "on values: one number, the rest of the record as it was, the projector's card among it");
eq(await applied(FIELDS, ({ set }) => set("THREADS", "8")), but(FIELDS, { config: { THREADS: "8" } }), "on fields: one field, and no value and no other field of the form");
eq(await applied(VALUES, ({ set }) => set("ENV", "A=1")), but(VALUES, { config: { ENV: "A=1" } }), "the second half of an assembly on values: one field");
eq(await applied(FIELDS, ({ set }) => set("CTX_SIZE", "")), but(FIELDS, { config: { CTX_SIZE: "" } }), "a number erased");
eq(await applied(VALUES, ({ tab, doc }) => tab.setValue("slots", "", doc)), { ...VALUES, values: { wave: "8192", experts: "30" } }, "a value cleared goes from the record");
eq(await applied(FIELDS, ({ fake }) => { const box = fake("tr-ENABLE_WEBUI"); box.checked = true; box.dispatchEvent(new Event("change", { bubbles: true })); }), but(FIELDS, { config: { ENABLE_WEBUI: "1" } }), "a switch pressed");
eq(await page(VALUES, async ({ fake, tab, doc, foot, apply, sent }) => {
  fake("tr-cacheModels").checked = false; tab.sync(doc);
  const said = foot();
  await apply();
  return [said.includes(W.cacheModelsTitle), sent[0].cacheModels, sent[0].config, sent[0].values];
}), [true, false, VALUES.config, VALUES.values], "the switch of the copy on the disk is a change by itself: the bar names it, and it alone is written");
eq(await applied(VALUES, ({ tab, doc }) => tab.takeId("E2", doc)), { ...VALUES, engineId: "E2" }, "another engine ID of the same engine");
{
  const got = await applied(VALUES, ({ fake, tab, doc }) => { fake("tr-MODEL_FILE").value = "n/b.gguf"; fm.maybeAutofillModelHelpersPfx("tr-", { aliasFollow: true }); tab.sync(doc); });
  eq(got, but(VALUES, { config: { MODEL_FILE: "n/b.gguf", ALIAS: got.config.ALIAS, MMPROJ_FILE: "", OFFLOAD_MMPROJ: "0", trainLayout: {} } }),
    "another model: what the pick writes beside it goes too, and the card of a projector it does not have");
  eq(/b/.test(got.config.ALIAS), true, "the model's name is of the picked one");
}
eq(await applied(VALUES, ({ fake }) => { fake("tr-THREADS").value = "6"; }), but(VALUES, { config: { THREADS: "6" } }), "a field written with no word to the page is read again at «Apply»");

// ── read again after «OK» ──
eq(await page(VALUES, async ({ tab, doc, apply, sent, seen, order, foot }) => {
  tab.setValue("experts", "31", doc);
  return [await apply(), order, sent, seen, tab.pending(), foot()];
}), [true, ["asked", "read", "sent", "read"], [but(VALUES, { values: { experts: "31" } })], [VALUES], false, W.savedAfterRestart],
  "«Apply» says, beside what it writes, which record the person's words were typed over");
// Somebody else saved the assembly, and the form has not read it yet (#787). Nothing is written over a record nobody here has seen.
const CHANGED = (names) => W.buildChangedMeanwhile.replace("{fields}", names);
eq(await page(VALUES, async ({ tab, doc, others, apply, sent, seen, order, value, foot, fake, kept, toast, html }) => {
  tab.setValue("wave", "4096", doc);
  others({ values: { wave: "2048" } });
  const theirs = clone(kept.now), first = [await apply(), kept.now, sent.length, toast()];
  const stands = [value("wave"), saysUnder(html(), "wave", W.bvSavedNow.replace("{v}", "2048")), foot().includes("The wave"), tab.pending(), tab.busy];
  const second = [await apply(), kept.now, toast(), order];
  return [first.map((one) => (one === theirs ? "theirs" : one)), theirs, stands, second, seen];
}), [[false, but(VALUES, { values: { wave: "2048" } }), 0, CHANGED("The wave")], but(VALUES, { values: { wave: "2048" } }), ["4096", true, true, true, false],
  [true, but(VALUES, { values: { wave: "4096" } }), "", ["asked", "read", "refused", "read", "asked", "read", "sent", "read"]], [VALUES, but(VALUES, { values: { wave: "2048" } })]],
  "one number changed in two tabs, and this one had not read the other's: the first «Apply» writes nothing, names the number and leaves the typed one in its place; the second writes it over");
eq(await page(VALUES, async ({ tab, doc, others, apply, sent, value, foot, fake, toast }) => {
  tab.setValue("experts", "31", doc);
  others({ values: { wave: "2048" }, config: { THREADS: "12", trainLayout: { projector: 1 } }, cacheModels: false, engineId: "E2" });
  const first = [await apply(), sent.length, toast(), value("wave"), fake("tr-THREADS").value, value("experts"), rc.CELL_FORM.engineId()];
  return [first, await apply(), sent, tab.pending(), foot()];
}), [[false, 0, CHANGED(`${W.bvEngineId} E2, The wave, THREADS ${W.cwDirtyMore.replace("{n}", "2")}`), "2048", "12", "31", "E2"], true,
  [{ ...but(VALUES, { values: { wave: "2048", experts: "31" }, config: { THREADS: "12", trainLayout: { projector: 1 } } }), engineId: "E2", cacheModels: false }], false, W.savedAfterRestart],
  "saved by somebody else a moment before: their words are named, the first of them, and come into the form; the second «Apply» leaves every one of them beside the person's");
for (const [change, names] of [[{ config: { trainLayout: { projector: 1 } } }, `${W.pathNodePlace} · ${W.partProjector}`], [{ config: { trainLayout: { projector: 0, draft: 1 } } }, `${W.pathNodePlace} · ${W.partDraft}`],
  [{ cacheModels: false }, W.cacheModelsTitle], [{ config: { trainLayout: undefined } }, `${W.pathNodePlace} · ${W.partProjector}`], [{ values: { gone: "1" } }, "gone"]])
  eq(await page(VALUES, async ({ tab, doc, others, apply, sent, toast }) => {
    tab.setValue("experts", "31", doc); others(change);
    return [await apply(), sent.length, toast(), await apply(), sent.length];
  }), [false, 0, CHANGED(names), true, 1], `what somebody else changed is called as the page calls it: ${names}`);
eq(await page(FIELDS, async ({ set, others, apply, sent, toast, fake }) => {
  set("THREADS", "8"); others({ config: { THREADS: "12" } });
  return [await apply(), sent.length, toast(), fake("tr-THREADS").value, await apply(), sent[0].config.THREADS];
}), [false, 0, CHANGED("THREADS"), "8", true, "8"], "an assembly on fields: the same");
eq(await page(FIELDS, async ({ set, kept, apply, sent, toast }) => {
  set("THREADS", "8"); kept.now = { ...kept.now, values: {}, engineId: "E1" };
  return [await apply(), sent.length, toast()];
}), [false, 0, CHANGED(`${W.bvEngineId} E1, ${W.bvOntoValues}`)], "somebody else put it onto values, and no number is said yet: that is what is named");
eq(await page(VALUES, async ({ tab, doc, kept, apply, sent, toast, value }) => {
  tab.setValue("wave", "4096", doc);
  const read = globalThis.__stubReturns["topology-render.refreshTopology"];
  // The other tab's «Apply» lands between this page's reading and its request.
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { await read(); if (!kept.other) { kept.other = true; kept.now = but(kept.now, { values: { wave: "2048" } }); } };
  const first = [await apply(), sent.length, toast(), value("wave")];
  return [first, await apply(), sent[0].values.wave];
}), [[false, 0, CHANGED("The wave"), "4096"], true, "4096"], "saved by the other tab after this one had read the record anew: the controller refuses, and the page reads and says what changed");
eq(await page(VALUES, async ({ tab, doc, others, apply, sent, toast, value, order }) => {
  tab.setValue("wave", "4096", doc);
  others({ values: { wave: "2048" } });
  const read = globalThis.__stubReturns["topology-render.refreshTopology"];
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { if (order.includes("refused")) throw new Error("no answer"); order.push("read"); };   // no reading brings their record
  const first = [await apply(), sent.length, toast(), value("wave"), tab.pending()];
  globalThis.__stubReturns["topology-render.refreshTopology"] = read;
  await read();
  return [first, await apply(), sent[0].values.wave];
}), [[false, 0, CHANGED("as the controller names it"), "4096", true], true, "4096"], "the page cannot read what changed: it says what the controller named, and what was typed waits");
for (const said of [true, false]) {
  eq(await page(but(VALUES, { config: { ENABLE_MLOCK: "0" } }), async ({ tab, doc, apply, sent, seen, kept, toast }) => {
    globalThis.__stubReturns["topology-render.refreshTopology"] = async () => {};       // no reading lands between the two
    tab.setValue("wave", "4096", doc); const first = await apply(), after = clone(kept.now);
    tab.setValue("wave", "5000", doc);
    return [first, await apply(), sent.map((one) => one.values.wave), JSON.stringify(seen[1]) === JSON.stringify(said ? after : undefined), toast()];
  }, { answers: { saved: said } }), [true, true, ["4096", "5000"], true, ""], said
    ? "applied twice in a row, before the board has read the first: the controller said what it kept, which is not word by word what was sent, and it is that record the second goes by"
    : "an answer that does not say what was kept: the second «Apply» names no record it has not read, and is taken as before");
}
eq(await page(VALUES, async ({ tab, doc, apply, sent, value, foot }) => {
  tab.setValue("wave", "4096", doc);
  const read = globalThis.__stubReturns["topology-render.refreshTopology"];
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { if (!sent.length) tab.setValue("slots", "3", doc); return read(); };
  await apply();
  return [sent.map((one) => one.values), value("slots"), tab.edit.mine.values, foot().includes("The slots")];
}), [[{ ...VALUES.values, wave: "4096" }], "3", ["slots"], true], "typed after «OK», while the record is read: it is not in the request, and it waits for the next «Apply»");
eq(await page(VALUES, async ({ tab, doc, apply, sent, toast, value }) => {
  tab.setValue("wave", "4096", doc);
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("no answer"); };
  return [await apply(), sent.length, toast().includes("no answer"), value("wave"), tab.pending(), tab.busy];
}), [false, 0, true, "4096", true, false], "the record cannot be read: nothing is sent, the words say why, what was typed waits");
eq(await page(VALUES, async ({ tab, doc, apply, sent, toast, reads }) => {
  tab.setValue("wave", "4096", doc);
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => reads([]);
  return [await apply(), sent.length, toast().includes(W.buildRecoveryChanged)];
}), [false, 0, true], "the assembly is on the board no more: nothing is sent");
eq(await page(VALUES, async ({ tab, doc, apply, sent, order }) => {
  tab.setValue("wave", "4096", doc);
  globalThis.__stubReturns["dialogs.appConfirm"] = async () => { order.push("asked"); return false; };
  return [await apply(), order, sent.length, tab.pending()];
}), [false, ["asked"], 0, true], "«Cancel» of the question: nothing is read or sent, what was typed waits");
eq(await page(VALUES, async ({ tab, doc, others, apply, sent, toast }) => {
  tab.setValue("flash", "0", doc);
  others({ values: { cache: "q8_0" } });
  return [await apply(), sent.length, toast() !== "", tab.pending()];
}), [false, 0, true, true], "the rules of a save look at what is sent: flash attention turned off here and a cache that needs it saved there are refused together");

// ── somebody else's word comes by itself ──
eq(await page(VALUES, async ({ tab, doc, others, reads, value, fake, foot, filled, html, lines }) => {
  others({ values: { wave: "2048" }, config: { THREADS: "12", DEVICE: "CUDA0" }, cacheModels: false });
  reads();
  tab.askLine(doc);
  await new Promise((done) => { setTimeout(done, CellLines.WAIT + 40).ref(); });
  const [config, host, id, values] = lines.at(-1);
  return [value("wave"), fake("tr-THREADS").value, fake("tr-DEVICE").value, fake("tr-cacheModels").checked, tab.pending(), foot(), filled.times, html().includes(">2048<") || html().includes('value="2048"'),
    [config.THREADS, config.trainLayout, host, id, values.wave]];
}), ["2048", "12", "CUDA0", false, false, "", 1, true, ["12", { projector: 0 }, "h1", "E1", "2048"]],
  "saved by another tab: the number, the field and the switch come into the open tab, it has nothing to apply, the form is filled no second time, and the line is asked of the new record");
eq(await page(VALUES, async ({ tab, doc, others, reads, value, foot, html, apply, sent }) => {
  tab.setValue("wave", "4096", doc); tab.setValue("slots", "3", doc);
  others({ values: { wave: "2048", experts: "24" } });
  reads();
  const seen = [value("wave"), value("slots"), value("experts"), saysUnder(html(), "wave", W.bvSavedNow.replace("{v}", "2048")), saysUnder(html(), "slots", W.bvSavedNow.split("{v}")[0]),
    foot().includes("The wave, The slots")];
  await apply();
  return [seen, sent[0].values, html().includes(W.bvSavedNow.split("{v}")[0])];
}), [["4096", "3", "24", true, false, true], { wave: "4096", experts: "24", slots: "3" }, false],
  "one number changed by both: the typed one stays with «Now saved 2048» under it and nowhere else, «Apply» writes it, and the words go");
eq(await page(VALUES, async ({ tab, others, reads, set, fake, foot, apply, sent }) => {
  set("THREADS", "8");
  others({ config: { THREADS: "12", N_GPU_LAYERS: "40" } }); reads();
  const seen = [fake("tr-THREADS").value, fake("tr-N_GPU_LAYERS").value, tab.dirty(), tab.reading("c22031").met.fields, foot().includes("THREADS")];
  await apply();
  return [seen, sent[0]];
}), [["8", "40", ["THREADS"], { THREADS: "12" }, true], but(VALUES, { config: { THREADS: "8", N_GPU_LAYERS: "40" } })],
  "one field of the second half changed by both: the typed word stays in the field, what is saved now is known of it, and «Apply» writes it beside their other field");
eq(await page(VALUES, async ({ tab, doc, others, reads, value, foot, html }) => {
  tab.setValue("wave", "4096", doc);
  others({ values: { wave: "2048" } }); reads();
  tab.setValue("wave", "2048", doc);
  return [value("wave"), tab.pending(), foot(), html().includes(W.bvSavedNow.split("{v}")[0])];
}), ["2048", false, "", false], "the same number typed: the two met, the bar and the words go");
eq(await page(VALUES, async ({ tab, doc, others, reads, value, html, kept }) => {
  tab.setValue("wave", "4096", doc); tab.setValue("slots", "3", doc);
  others({ values: { wave: "2048" } }); delete kept.now.values.slots; reads();
  const none = saysUnder(html(), "slots", W.bvSavedNone);
  tab.discard();
  return [none, value("wave"), value("slots"), tab.pending(), html().includes(W.bvSavedNow.split("{v}")[0])];
}), [true, "2048", null, false, false], "«Discard» gives what is saved now; a value somebody else cleared is said as none");
eq(await page(VALUES, async ({ tab, doc, others, reads, html, kept, foot }) => {
  tab.takeId("E2", doc);
  kept.now.engineId = "E1"; others({ values: { wave: "2048" } }); reads();
  const alone = html().includes('data-saved-now="engine-id"');
  return [alone, rc.CELL_FORM.engineId(), rc.CELL_FORM.valuesNow().wave];
}), [false, "E2", "2048"], "an engine ID picked here stays when somebody else changes a number");
eq(await page(VALUES, async ({ tab, doc, others, reads, value }) => {
  tab.setValue("slots", "3", doc);
  others({ engineId: "E2" }); reads();
  return [rc.CELL_FORM.engineId(), value("slots"), tab.numberOf("c22031"), tab.edit.mine.values, tab.idChanged()];
}), ["E2", "3", "E2", ["slots"], false], "an engine ID changed by another tab comes, and the typed value stays with its alias");
{
  let saved = null;
  const got = await page(VALUES, async ({ tab, doc, others, reads, value, fake, filled, set, apply, sent, kept }) => {
    tab.setValue("wave", "4096", doc); set("THREADS", "8");
    others({ config: { MODEL_FILE: "n/b.gguf", MMPROJ_FILE: "", N_GPU_LAYERS: "40" }, values: { experts: "24" } });
    saved = clone(kept.now); reads();
    const seen = [filled.times, fake("tr-MODEL_FILE").value, fake("tr-MMPROJ_FILE").value, fake("tr-N_GPU_LAYERS").value, value("experts"), value("wave"), fake("tr-THREADS").value,
      tab.dirty(), tab.edit.mine.values];
    await apply();
    return [seen, sent[0]];
  });
  eq(got, [[2, "n/b.gguf", "", "40", "24", "4096", "8", ["THREADS"], ["wave"]], but(saved, { config: { THREADS: "8" }, values: { wave: "4096" } })],
    "a model changed by another tab fills the form again, the person's words are put back over it, and «Apply» writes them alone");
}

// ── the same words under the engine's fields, which no drawing writes ──
{
  const { SavedNow } = await import(pathToFileURL(process.env.JS_ROOT + "/saved-now.js").href);
  const says = (word, options) => SavedNow.words(word, options), said = (word) => W.bvSavedNow.replace("{v}", word);
  eq([says("2048"), says(true), says(false), says({ place: "card", card: 1, value: "24" }), says(""), says("key-1", { secret: true }), says("", { secret: true })],
    [said("2048"), said(W.bvOn), said(W.bvOff), said("24"), W.bvSavedNone, W.bvSavedOther, W.bvSavedNone], "the words: a number, a switch, a part of the train; none; a secret is never written out");
  // The editor's node: three fields, each in its row.
  const rows = {}, editor = { querySelectorAll: () => Object.values(rows).flatMap((one) => (one.note ? [one.note] : [])),
    querySelector: (one) => (one.startsWith("#tr-") ? rows[one.slice(4)]?.control : rows[/"(.*)"/.exec(one)[1]]?.note) ?? null };
  for (const field of ["THREADS", "ENABLE_AGENT", "API_KEY"]) {
    const row = rows[field] = { note: null, aria: null };
    row.control = { closest: () => ({ insertAdjacentHTML: (at, html) => { row.note = { dataset: { savedNow: field }, id: / id="([^"]+)"/.exec(html)[1], hook: / data-t="([^"]+)" data-t-id="([^"]+)"/.exec(html).slice(1),
      textContent: />([^<]*)</.exec(html)[1], remove() { row.note = null; } }; } }), setAttribute: (name, id) => { row.aria = [name, id]; }, removeAttribute: () => { row.aria = null; } };
  }
  const shown = () => Object.values(rows).map(({ note, aria }) => [note && note.textContent, aria?.[0] === "aria-describedby" && aria[1] === note?.id]);
  SavedNow.under(editor, "c22031", { THREADS: "12", ENABLE_AGENT: "0", API_KEY: "key-1" });
  const first = shown(), { hook } = rows.THREADS.note;
  SavedNow.under(editor, "c22031", { THREADS: "16", GONE: "1" });
  const next = shown();
  SavedNow.under(editor, "c22031", {}); SavedNow.under(null, "c22031", { THREADS: "1" });
  eq([first, hook, next, shown()], [[[said("12"), true], [said(W.bvOff), true], [W.bvSavedOther, true]], ["cell-settings-saved-now", "c22031:THREADS"],
    [[said("16"), true], [null, false], [null, false]], [[null, false], [null, false], [null, false]]], "put under its field and read with it, said anew for another word, and taken away with its cause");
}
{
  // The form was filled again under the caret: the field is the same node, its text the same, and the browser had put the caret at its end.
  const field = (value) => ({ id: "tr-THREADS", isConnected: true, value, selectionStart: 1, selectionEnd: 2, dataset: {}, closest: () => ({}), moves: [], focus() { this.moves.push("focus"); },
    setSelectionRange(from, to) { this.moves.push([from, to]); [this.selectionStart, this.selectionEnd] = [from, to]; } });
  const over = (value, write) => { const el = field(value), doc = { activeElement: el }, held = HeldControl.in(doc); write(el); held.back(doc); return [el.value, el.moves]; };
  eq([over("4096", (el) => { el.selectionStart = el.selectionEnd = 4; }), over("4096", () => {}), over("40 ", (el) => { el.value = "40"; el.selectionStart = el.selectionEnd = 2; })],
    [["4096", [[1, 2]]], ["4096", []], ["40 ", [[1, 2]]]], "the caret goes back to its place in a field written under it, and a field nobody wrote is not touched");
}
{
  // «Show all» of the engine IDs' grid in the settings goes with the empty grid it stood in, and nothing names it.
  const id = '<button data-cell-settings-picker="c22031"></button>', doc = new Page(`<section data-setting-room>${id}<div><button data-t="fit-grid-reset"></button></div></section>`);
  doc.hit('[data-t="fit-grid-reset"]').focus();
  SettingsPaint.write(doc, doc.hit("[data-setting-room]"), `<section data-setting-room>${id}</section>`);
  eq(doc.activeElement === doc.hit("[data-cell-settings-picker]"), true, "a press of the grid that the step's own drawing has no more leaves the keyboard on the step, at its first press, and not at the top of the page");
}

// ── while the answer is on its way ──
eq(await page(VALUES, async ({ tab, doc, others, reads, value, apply, order }) => {
  tab.setValue("slots", "3", doc);
  let during = null;
  globalThis.__stubReturns["dialogs.appConfirm"] = async () => { others({ values: { wave: "2048" } }); reads(); during = value("wave"); return false; };
  await apply();
  return [during, value("wave"), value("slots"), tab.pending()];
}), ["8192", "2048", "3", true], "while the question stands the form is not touched; answered «Cancel», somebody else's number comes");
eq(await page(VALUES, async ({ tab, doc, apply, value, sent, foot }) => {
  tab.setValue("wave", "4096", doc);
  const keep = globalThis.__fetchReply[SAVE];
  globalThis.__fetchReply[SAVE] = (call) => { tab.setValue("wave", "5000", doc); return keep(call); };
  await apply();
  return [sent[0].values.wave, value("wave"), tab.edit.mine.values, foot().includes("The wave")];
}), ["4096", "5000", ["wave"], true], "typed while the save is on its way: it waits for the next «Apply»");
eq(await page(VALUES, async ({ tab, doc, apply, value, reads, row }) => {
  const late = st.TOPOLOGY_READINGS.setOut(), before = row();
  tab.setValue("wave", "4096", doc);
  globalThis.__stubReturns["topology-render.refreshTopology"] = async () => {};      // the reading after the save is still on its way
  const answered = globalThis.__fetchReply[SAVE];
  globalThis.__fetchReply[SAVE] = (call) => answered(call);
  await apply();
  tab.setValue("slots", "3", doc);
  reads([before], late);
  const held = [value("wave"), value("slots"), tab.edit.mine.values];
  reads();
  return [held, value("wave"), value("slots"), tab.edit.mine.values];
}), [["4096", "3", ["slots"]], "4096", "3", ["slots"]], "a reading that set out before the save's answer says the former number: it does not come back, and what is typed since stays");

// ── the keyboard on the bar's buttons ──
eq(await page(VALUES, async ({ tab, doc, keys }) => {
  tab.setValue("wave", "4096", doc); keys.on("discard"); tab.discard();
  const at = [keys.at()]; keys.anew(); at.push(keys.at());
  tab.setValue("wave", "4096", doc); at.push(keys.at());
  return at;
}), ["place", "place", "place"], "«Discard» by a key: the bar goes and the keyboard stays in its place, over a drawing of the block and when the bar comes again");
for (const yes of [true, false]) {
  eq(await page(VALUES, async ({ tab, doc, keys, apply }) => {
    const at = [], read = globalThis.__stubReturns["topology-render.refreshTopology"];
    globalThis.__stubReturns["dialogs.appConfirm"] = async () => { at.push(keys.at()); keys.lost(); return yes; };
    globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { at.push(keys.at()); await read(); };
    tab.setValue("wave", "4096", doc); keys.on("apply"); await apply(); at.push(keys.at()); keys.anew(); at.push(keys.at());
    return at;
  }), yes ? ["place", "place", "place", "place", "place"] : ["place", "place", "place"], `«Apply» by a key, answered «${yes ? "OK" : "Cancel"}»: the keyboard waits in the bar's place, comes back there from the dialog and stays`);
}
eq(await page(VALUES, async ({ tab, doc, keys, others, reads, foot }) => {
  tab.setValue("wave", "4096", doc); tab.setValue("slots", "3", doc); keys.on("apply"); const was = foot();
  others({ values: { slots: "3" } }); reads();
  const at = [was !== foot(), keys.at()]; keys.anew(); return [...at, keys.at()];
}), [true, "apply", "apply"], "the bar says another set of names under the hand: the keyboard stays on its button");
eq(await page(VALUES, async ({ tab, doc, keys, apply }) => {
  const keep = globalThis.__fetchReply[SAVE], field = { id: "bv-slots", dataset: {}, isConnected: true, closest: (one) => (one === HeldControl.ROOM ? {} : null) };
  globalThis.__fetchReply[SAVE] = (call) => { doc.activeElement = field; return keep(call); };
  tab.setValue("wave", "4096", doc); keys.on("apply"); await apply();
  return keys.at();
}), "bv-slots", "gone to a field while the save is on its way: the field keeps it");

eq(await page(VALUES, async ({ tab, doc, value }) => {
  tab.setValue("wave", "4096", doc);
  rc.CELL_FORM.emit("saved", but(VALUES, { values: { wave: "1", experts: "7" } }), "c22099");
  return [value("wave"), value("experts"), tab.edit.mine.values];
}), ["4096", "30", ["wave"]], "a save of another assembly, answered after the form came to this one, is no record of this one");

// ── two tabs of one assembly ──
eq(await page(VALUES, async ({ tab, doc, kept, reads, sent, apply, value }) => {
  // The other tab is a form of the same page that has read the same record: here it is the record it leaves.
  tab.setValue("wave", "4096", doc);
  kept.now = but(kept.now, { values: { slots: "4" } }); reads();
  await apply();
  return [sent[0].values, value("slots")];
}), [{ wave: "4096", experts: "30", slots: "4" }, "4"], "the other tab applied its number: this one's «Apply» leaves both in the record");

// ── what waits for a restart ──
eq(await page(FIELDS, async ({ set, apply, foot, reads, others, toast }) => {
  reads();
  set("THREADS", "8"); await apply(); const first = foot();
  others({ config: { BATCH_SIZE: "512" } }); reads();
  others({ config: { BATCH_SIZE: undefined } }); reads();
  set("THREADS", ""); await apply();
  const last = foot(); toast(); reads();
  return [first, last, foot()];
}), [W.savedAfterRestart, W.saved, W.saved], "a number changed and brought back over a running process waits for nothing, whatever others saved between");
eq(await page(but(FIELDS, { config: { ENABLE_AGENT: undefined } }), async ({ fake, apply, foot, reads }) => {
  const press = () => { const box = fake("tr-ENABLE_AGENT"); box.checked = !box.checked; box.dispatchEvent(new Event("change", { bubbles: true })); };
  reads(); press(); await apply(); const on = foot(); press(); await apply();
  return [on, foot()];
}), [W.savedAfterRestart, W.saved], "a switch the record said nothing of, turned on and off again: the same settings, though the record names it now");
{
  const run = {};
  eq(await page(but(FIELDS), async ({ fake, apply, foot, reads, others }) => {
    const press = () => { const box = fake("tr-ENABLE_AGENT"); box.checked = !box.checked; box.dispatchEvent(new Event("change", { bubbles: true })); };
    reads(); others({ config: { BATCH_SIZE: "512" } }); reads();
    Object.assign(run, { pid: 42, startedAt: 9000 }); reads();
    press(); await apply(); const on = foot(); press(); await apply(); reads();
    return [on, foot()];
  }, { run }), [W.savedAfterRestart, W.saved], "started again on what somebody else saved, a switch turned on and off again waits for nothing: their record and the form's reading of it are the same settings");
}
eq(await page(but(FIELDS), async ({ set, apply, foot, reads, others }) => {
  reads(); set("THREADS", "8"); await apply(); others({ config: { trainLayout: {}, THREADS: "" } }); reads();
  return foot();
}), W.saved, "an empty list of places the controller adds is no setting that waits");
eq(await page(VALUES, async ({ tab, doc, apply, foot, reads, others }) => {
  reads(); tab.setValue("wave", "9216", doc); await apply();
  others({ config: { trainLayout: { projector: 1 } } }); reads();
  tab.setValue("wave", "8192", doc); await apply(); reads(); const moved = foot();
  others({ config: { trainLayout: { projector: 0 } } }); reads();
  return [moved, foot()];
}), [W.savedAfterRestart, W.saved], "the number is back, and the projector stands on the card somebody else moved it to: that waits for a restart, though the form has no field for it; moved back, nothing waits");
eq(await page(but(COVER, { config: { THREADS: "4" } }), async ({ set, apply, foot, reads, kept }) => {
  // The model was started with no projector; its file came into the library since.
  reads(); set("THREADS", "8"); await apply(); set("THREADS", "4"); await apply(); reads();
  return [foot(), Object.keys(kept.now.config).sort()];
}), [W.saved, ["MODEL_FILE", "RUNNER", "THREADS"]], "a projector that came into the library after the start comes into no record by an «Apply» of a number");

out.claims = pass.length;
"""


def main():
    node = find_node()
    if node is None:
        print("js settings-merge: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_settings_merge.tmp.mjs"
    probe.write_text(PROBE.replace("__WORDS__", json.dumps(WORDS)) + emit("out"), encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    if done.returncode:
        print(f"js settings-merge: FAILED\n{done.stderr.strip()[:3500]}")
        return 1
    print(f"js settings-merge: OK — {json.loads(done.stdout.strip().splitlines()[-1])['claims']} claims")
    return 0


if __name__ == "__main__":
    sys.exit(main())
