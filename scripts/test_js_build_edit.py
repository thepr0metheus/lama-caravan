#!/usr/bin/env python3
"""What a person changed in the settings of a saved assembly, and what of it «Apply» writes (static/js/build-edit.js, train-places.js; issue #750).

The controller keeps a record as it is sent, whole. The settings sent the form whole: a number somebody else had saved a minute before went back to the
one this tab had been opened with, the card the train had chosen for the projector was wiped, and more than a hundred fields of the form came into a
record that had seven. The request is the record saved now with the person's change over it. The change is the difference of two readings of the
form: the one taken when it was filled, and what stands in it now.

The modules are loaded FOR REAL with the page's catalog of aliases and the engines' rows of the controller (contract/controller.json); the records are of
the shape the controller sends: words, `null`, `trainLayout`, a value placed by the train. Every claim compares the whole request, or both sides of it:
  * nothing changed: the record as it is, with the fields the form does not know;
  * one value, one field, an erased field, the engine ID, the cache switch: that one word differs and nothing else;
  * a field the form reads no more goes from the record too (another engine), one it began to read comes in;
  * somebody else's number stays theirs beside the person's own; of a number both changed the person's goes out;
  * a value the train has moved to another place meanwhile takes the person's number in the new place;
  * an assembly on fields is sent no values; put onto values it is sent them; on an engine that starts from fields its values are not sent;
  * another record comes: what the person did not change takes the new word and is no change of theirs; what they typed stays, and the tab knows what is
    saved now; the same number typed ends it; «Apply» of one's own leaves only what was typed meanwhile;
  * a model both changed goes with the files and the name the person's pick gave it;
  * the card of the projector and of the draft stays with an unrelated change, and goes with its part: a place of a part the assembly does not lay on
    a card refuses the save whole.

Run: python3 scripts/test_js_build_edit.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import emit  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
STUBS = ("topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
         "onboarding,topology-dnd,usage-stats,dialog-llamas,models-page,system-page,onboarding-tours")

PROBE = r'''
import "./_js_globals.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const load = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}.js`).href);
const { setState } = await load("state");
const { AliasCatalogReader } = await load("build-values");
const { BuildEdit } = await load("build-edit");
setState({ config: {}, runners: JSON.parse(readFileSync(`${process.env.JS_ROOT}/../../contract/controller.json`, "utf8")).runners, artifacts: [], models: [], paths: {} });

// The aliases of the page: four of the draft, held by their roles, and two numbers. E2 is another engine ID of the same engine, E3 of another one of its family.
const alias = (id, words, role = null) => ({ id, name: id, group: "g", place: 0, role, template: { type: "text" }, commands: { E1: { words }, E2: { words }, E3: { words } } });
const aliases = [alias("wave", ["--wave", "{v}"]), alias("experts", ["--experts", "{v}"]), alias("kind", ["--spec-type", "{v}"], "draft-type"),
  alias("layers", ["--gpu-layers-draft", "{v}"], "draft-layers"), alias("drafter", ["--device-draft", "{v}"], "draft-device")];
AliasCatalogReader.PAGE.data = { ok: true, groups: [{ id: "g", label: "Group" }], aliases, unread: 0,
  roles: aliases.filter((one) => one.role).map((one) => ({ id: one.role, holder: one.id })),
  engineIds: [["E1", "llama-server"], ["E2", "llama-server"], ["E3", "prism"]].map(([number, engine]) => ({ number, engine, name: "", fromCommands: true })) };

const pass = [];
const eq = (got, want, why) => { assert.deepEqual(got, want, why); pass.push(why); };
const clone = (one) => structuredClone(one);

// The record of an assembly on values as the board gives it: seven fields, a word nobody said (`null`), the train's own field.
const SERVER = { cellId: "c1", engineId: "E1", cacheModels: true, slotValues: { wave: "16384", experts: "30", kind: "draft-mtp", layers: "999", drafter: "0" },
  slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", MMPROJ_FILE: "m/p.gguf", OFFLOAD_MMPROJ: "1", SPEC_DRAFT_MODEL_FILE: "m/d.gguf", DEVICE: "CUDA1,CUDA0",
    N_GPU_LAYERS: "999", CHAT_TEMPLATE_FILE: null, trainLayout: { projector: 0, draft: 0 }, roleWords: { "draft-type": "draft-mtp" } } };
const RECORD = BuildEdit.recorded(SERVER);
eq([Object.keys(RECORD), RECORD.config.roleWords, RECORD.values, RECORD.engineId, RECORD.cacheModels], [["config", "values", "engineId", "cacheModels"], undefined, SERVER.slotValues, "E1", true],
  "a record is four parts of the board's row, and the view of the roles is none of them");
eq(BuildEdit.recorded({ cellId: "c2", slotConfig: null, slotValues: null }), { config: {}, values: null, engineId: "", cacheModels: false }, "a row that says nothing of a part says no value, and no switch turned on");
eq([BuildEdit.recorded(null), BuildEdit.recorded({ ...SERVER, startRefusal: { key: "buildAdoptRefused", version: "v1" } }), BuildEdit.recorded({ ...SERVER, startRefusal: { key: "groupStartOff" } })],
  [null, null, RECORD], "an assembly not on the board, or one that waits for a choice, has no record to go by; one that may not start now has its own");

/** What the form reads of a record: every field it has, those the record does not say by the form's own words; it knows no field of the train. */
const reads = ({ config: { trainLayout, ...config }, ...rest }, more = {}) => clone({ ...rest, config: { CTX_SIZE: "", THREADS: "", ENABLE_AGENT: "0", LLAMA_MODELS_DIR: "~/models",
  ...Object.fromEntries(Object.entries(config).map(([key, word]) => [key, word ?? ""])), ...more } });
const opened = (record = RECORD) => new BuildEdit(clone(record), reads(record));
/** The form's reading with a change of the person over it. */
const type = (edit, { config = {}, values, ...rest } = {}) => {
  const now = clone(edit.now);
  Object.assign(now.config, config);
  for (const [key, word] of Object.entries(config)) if (word === undefined) delete now.config[key];
  if (values !== undefined) now.values = values && { ...now.values, ...values };
  for (const [key, word] of Object.entries(values || {})) if (word === undefined) delete now.values[key];
  edit.now = { ...now, ...rest };
  return edit;
};
const names = (edit) => { const { fields, values, id, cache } = edit.mine; return [fields, values, edit.onto, id, cache]; };
const NONE = [[], [], false, false, false];
const but = (record, { config = {}, values = {}, ...rest }) => ({ ...record, config: { ...record.config, ...config }, values: record.values && { ...record.values, ...values }, ...rest });

// ── one change, the whole request ──
eq([names(opened()), opened().pending, opened().over()], [NONE, false, RECORD], "nothing changed: the record as it is, and no word of the form in it");
eq([type(opened(), { values: { wave: "9216" } }).over(), names(type(opened(), { values: { wave: "9216" } }))], [but(RECORD, { values: { wave: "9216" } }), [[], ["wave"], false, false, false]],
  "one value: the request is the record with that number, and nothing else");
eq(type(opened(), { config: { THREADS: "8" } }).over(), but(RECORD, { config: { THREADS: "8" } }), "one field of the second half: the request is the record with that field");
eq(type(opened(), { config: { N_GPU_LAYERS: "" } }).over().config.N_GPU_LAYERS, "", "an erased field goes as the form reads it");
eq(type(opened(), { values: { wave: undefined } }).over(), { ...RECORD, values: { experts: "30", kind: "draft-mtp", layers: "999", drafter: "0" } }, "a value taken away goes from the record");
eq(type(opened(), { engineId: "E2" }).over(), { ...RECORD, engineId: "E2" }, "another engine ID of the same engine: one word");
eq([type(opened(), { cacheModels: false }).over(), type(opened(), { cacheModels: false }).pending], [{ ...RECORD, cacheModels: false }, true], "the switch «keep the model on the disk» is a change by itself");
{
  const other = type(opened(), { engineId: "E9", values: null });
  other.now.config = { RUNNER: "vllm", VLLM_MODEL: "m/x", LLAMA_MODELS_DIR: "~/models" };
  eq(other.over(), { config: { CHAT_TEMPLATE_FILE: null, trainLayout: {}, RUNNER: "vllm", VLLM_MODEL: "m/x" }, values: null, engineId: "E9", cacheModels: true },
    "another engine: the fields the form reads no more go, the new ones come, the values are not sent, and the train's places were of the former engine");
}

// ── somebody else's record under the change ──
const THEIRS = but(RECORD, { config: { N_GPU_LAYERS: "40", THREADS: "12", trainLayout: { projector: 1, draft: 0 } }, values: { wave: "2048" }, cacheModels: false });
eq(type(opened(), { values: { experts: "31" } }).over(THEIRS), but(THEIRS, { values: { experts: "31" } }), "somebody else's numbers and places stay beside the person's one");
eq(type(opened(), { values: { wave: "4096" } }).over(THEIRS).values.wave, "4096", "of a number both changed the person's is written");
eq(type(opened(), { values: { experts: "31" } }).over({ ...RECORD, engineId: "E2" }), but({ ...RECORD, engineId: "E2" }, { values: { experts: "31" } }), "the engine ID somebody else picked stays theirs beside the person's number");
{
  const placed = but(RECORD, { values: { experts: { place: "ram", value: "30" } } });
  const moved = but(placed, { values: { experts: { place: "card", card: 1, value: "24" } } });
  const edit = type(opened(placed), { values: { experts: { place: "ram", value: "31" } } });
  eq([edit.over().values.experts, edit.over(moved).values.experts], [{ place: "ram", value: "31" }, { place: "card", card: 1, value: "31" }],
    "a part the train has moved meanwhile takes the person's number in the new place");
  const gone = but(RECORD, {}); delete gone.values.experts;
  eq(edit.over(gone).values.experts, { place: "ram", value: "31" }, "a value somebody else took away and the person typed is theirs as it was typed");
}

// ── an assembly on its fields ──
const FIELDS = { config: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", CTX_SIZE: "8192" }, values: null, engineId: "", cacheModels: false };
eq(type(opened(FIELDS), { config: { CTX_SIZE: "9216" } }).over(), but(FIELDS, { config: { CTX_SIZE: "9216" } }), "an assembly on fields is sent no values: an empty list would take them away");
{
  const edit = opened(FIELDS);
  edit.now = { ...clone(edit.now), values: { wave: "8192" } };
  eq([edit.onto, edit.pending, edit.over()], [true, true, { ...FIELDS, values: { wave: "8192" } }], "put onto values, the assembly is sent them");
}

// ── another record comes ──
{
  const edit = type(opened(), { values: { experts: "31" }, config: { THREADS: "8" } });
  const told = edit.over(THEIRS);
  edit.stand(clone(THEIRS), reads(told));
  eq([names(edit), edit.now.values.wave, edit.now.values.experts, edit.base.config.THREADS, edit.over()],
    [[["THREADS"], ["experts"], false, false, false], "2048", "31", "12", but(THEIRS, { config: { THREADS: "8" }, values: { experts: "31" } })],
    "another record: what the person did not change took the new word and is no change of theirs; what they typed stays, over the word saved now");
  eq(edit.met, { fields: { THREADS: "12" }, values: {}, id: null },
    "the tab knows what is saved of a word both changed, and only of it");
  type(edit, { config: { THREADS: "12" } });
  eq([names(edit), edit.met.fields], [[[], ["experts"], false, false, false], {}], "the same number typed: the two met, and nothing is said of it");
}
{
  const edit = type(opened(), { values: { wave: "4096" }, engineId: "E2" });
  const taken = { ...clone(RECORD), engineId: "E3" }; delete taken.values.wave;
  edit.stand(taken, reads(edit.over(taken)));
  eq([edit.met, names(edit)], [{ fields: {}, values: { wave: "" }, id: "E3" }, [[], ["wave"], false, true, false]], "a value somebody took away is said as none, and an engine ID both picked by the one saved");
}
{
  // The record says a switch as an agent wrote it, and the form reads it in its own words.
  const edit = type(opened(), { config: { ENABLE_AGENT: "1" } });
  edit.stand(but(RECORD, { config: { ENABLE_AGENT: true } }), clone(edit.now));
  eq([names(edit), edit.over().config.ENABLE_AGENT], [NONE, true], "a switch somebody else turned the same way: nothing is left to apply");
}
{
  const edit = opened(FIELDS), moved = but(FIELDS, {}); moved.values = { wave: "8192" }; moved.engineId = "E1";
  edit.stand(clone(moved), reads(moved));
  eq([names(edit), edit.over()], [NONE, moved], "an assembly somebody else put onto values stands on them, with nothing to apply");
}
{
  const bare = { ...clone(FIELDS), values: {}, engineId: "E1" };
  eq([BuildEdit.any(BuildEdit.between(FIELDS, bare)), opened(FIELDS).over(bare).values, opened().over({ ...RECORD, values: null }).values], [true, {}, null],
    "values that came with none in them, or went whole: a change of the record, and the record as it is where the person has no word in them");
}
{
  // The person picked a model that has no projector; somebody else picked a third one with its own projector and name.
  const edit = type(opened(but(RECORD, { config: { MMPROJ_FILE: "", ALIAS: "a" } })), { config: { MODEL_FILE: "n/b.gguf", ALIAS: "b" } });
  const third = but(RECORD, { config: { MODEL_FILE: "k/c.gguf", ALIAS: "c", MMPROJ_FILE: "k/p.gguf", SPEC_DRAFT_MODEL_FILE: "k/d.gguf", THREADS: "12" } });
  const { MODEL_FILE, ALIAS, MMPROJ_FILE, SPEC_DRAFT_MODEL_FILE, THREADS } = edit.over(third).config;
  eq([MODEL_FILE, ALIAS, MMPROJ_FILE, SPEC_DRAFT_MODEL_FILE, THREADS, names(edit)[0]], ["n/b.gguf", "b", "", "m/d.gguf", "12", ["ALIAS", "MODEL_FILE"]],
    "a model both changed: the person's goes with its own files and name, never with the projector of the other model");
}

// ── one's own «Apply» ──
{
  const edit = type(opened(), { values: { wave: "4096" }, config: { THREADS: "8" } });
  const sent = edit.over(THEIRS);
  type(edit, { values: { wave: "5000" } });
  edit.stand(sent, reads(edit.over(sent)), { own: true });
  eq([names(edit), edit.base.values.wave, edit.now.config.N_GPU_LAYERS, edit.met.values], [[[], ["wave"], false, false, false], "4096", "40", {}],
    "applied: what was sent is saved, somebody else's words among it, and only what was typed meanwhile waits");
}
{
  const edit = type(opened(), { values: { wave: "4096" } });
  edit.stand(clone(THEIRS), reads(edit.over(THEIRS)));
  const said = edit.met.values;
  edit.stand(edit.over(), clone(edit.now), { own: true });
  type(edit, { values: { wave: "5000" } });
  eq([said, names(edit)[1], edit.met.values], [{ wave: "2048" }, ["wave"], {}], "applied over somebody else's number and typed again: what one saved oneself is not said under it");
}
{
  // An agent's record says the window as a number, and the form shows it by words; typed again as the record has it, it is what is saved.
  const agent = but(FIELDS, { config: { CTX_SIZE: " 8192 " } }), edit = new BuildEdit(clone(agent), reads(FIELDS, { CTX_SIZE: "8192" }));
  type(edit, { config: { CTX_SIZE: " 8192 " } });
  edit.stand(edit.over(), clone(edit.now), { own: true });
  eq(names(edit), NONE, "applied, a word that is saved as the form says it leaves nothing to apply, though the record had it so before");
}
{
  const edit = type(opened(), { config: { THREADS: "8" } });
  const sent = edit.over(THEIRS), read = edit.reads(sent);
  eq([read.config.THREADS, read.config.N_GPU_LAYERS, read.config.ENABLE_AGENT, read.values.wave, "trainLayout" in read.config], ["8", "40", "0", "2048", false],
    "what the form reads of a record is said before it is told, and the places it does not know are none of it");
}
{
  // A save on its way holds the change as it stood at the person's word.
  const edit = type(opened(), { config: { THREADS: "8" } }), held = edit.copy();
  type(edit, { config: { THREADS: "9" } });
  edit.stand(clone(THEIRS), reads(edit.over(THEIRS)));
  eq([held.over().config.THREADS, held.record, held.base.values.wave], ["8", RECORD, "16384"], "a copy of the change does not follow what is typed or read after it");
}
{
  // The form as remote-cells.js has it, and as an older one has it: no engine ID said, no switch of the disk.
  const values = { wave: "1" }, form = { read: () => ({ A: "1" }), valuesNow: () => values, engineId: () => "E2", caching: () => true };
  eq([BuildEdit.readBy(form), BuildEdit.readBy({ read: () => ({}), valuesNow: () => null })],
    [{ config: { A: "1" }, values, engineId: "E2", cacheModels: true }, { config: {}, values: null, engineId: "", cacheModels: false }], "the form is read by the four parts of a record");
}

// ── the form is told ──
/** The form's hands as `tell` uses them, over one reading of it. `board`: the record a filling reads. `offers`: the words a list of the form takes till it is filled
 *  again; any other leaves it empty. */
const hands = (record, board, offers = {}) => {
  let now = reads(record);
  const did = [], set = (field, word) => { did.push(`set ${field}`); now.config[field] = !offers[field] || offers[field].includes(word) ? word : ""; };
  return { did, set, now: () => now, runner: () => now.config.RUNNER, read: () => now.config, valuesNow: () => now.values, engineId: () => now.engineId, rolesOf: (config) => config,
    caching: (on = null) => { if (on !== null) now.cacheModels = on; return now.cacheModels; }, pick: (id) => { did.push(`pick ${id}`); now.engineId = id; }, putValues: (values) => { now.values = values; },
    fill: (key) => { did.push(`fill ${key}`); now = reads(board); }, lay: (said) => { did.push("lay"); now = reads(said); } };
};
{
  const edit = opened(), form = hands(RECORD, THEIRS);
  form.set("THREADS", "8");
  const came = edit.tell(form, "c1", clone(THEIRS));
  eq([came, form.now().config.THREADS, form.now().config.N_GPU_LAYERS, form.now().values.wave, names(edit)[0], edit.met.fields, form.did],
    [true, "8", "40", "2048", ["THREADS"], { THREADS: "12" }, ["set THREADS", "set N_GPU_LAYERS"]], "a field both changed is not written: the person's word stays in it, and the others are told one by one, with no filling");
}
{
  const edit = opened(), other = but(RECORD, { config: { DEVICE: "CUDA7" } }), form = hands(RECORD, other, { DEVICE: ["CUDA1,CUDA0"] });
  edit.tell(form, "c1", clone(other));
  eq([form.did, form.now().config.DEVICE, names(edit), edit.over()], [["set DEVICE", "fill c1", "lay"], "CUDA7", NONE, other], "a word the field does not take as it is: the form is filled again, and nothing is left of it to apply");
}

// ── the places the train chose ──
const layout = (change, record = RECORD, saved = record) => { const { config, values } = type(opened(record), change).over(saved); return [config.trainLayout, values?.drafter]; };
const BOTH = { projector: 0, draft: 0 };
eq([layout({ values: { wave: "9216" } }), layout({ config: { THREADS: "8" } }), layout({ config: { MMPROJ_FILE: "m/other.gguf" } }), layout({ values: { layers: "20" } })],
  [[BOTH, "0"], [BOTH, "0"], [BOTH, "0"], [BOTH, "0"]], "a number, another file of the projector, fewer layers of the draft: the parts stay on their cards");
eq([layout({ config: { MMPROJ_FILE: "" } }), layout({ config: { OFFLOAD_MMPROJ: "0" } })], [[{ draft: 0 }, "0"], [{ draft: 0 }, "0"]], "no projector, or one kept in the memory: its card goes, the draft's stays");
eq([layout({ config: { SPEC_DRAFT_MODEL_FILE: "" } }), layout({ values: { kind: "none" } }), layout({ values: { layers: "0" } })],
  [[{ projector: 0 }, undefined], [{ projector: 0 }, undefined], [{ projector: 0 }, undefined]], "no draft, one that is not used, one kept in the memory: its card goes in both words that name it");
eq([layout({ config: { DEVICE: "CUDA0" } }), layout({ config: { N_GPU_LAYERS: "0" } })], [[{}, undefined], [{}, undefined]], "the model on other cards, or on the processor: the places were chosen beside the former ones");
eq(type(opened(), { config: { RUNNER: "prism" }, engineId: "E3" }).over(), { ...but(RECORD, { config: { RUNNER: "prism", trainLayout: {} } }), engineId: "E3", values: { wave: "16384", experts: "30", kind: "draft-mtp", layers: "999" } },
  "another engine of the family: no place of the former one is left in either word that names it, or the controller refuses the save; the other values stay");
{
  const pack = but(RECORD, { config: { trainLayout: { cards: [1, 0], mode: "peer" } } });
  eq([layout({ config: { DEVICE: "CUDA0" } }, pack)[0], layout({ config: { THREADS: "8" } }, but(RECORD, { config: { trainLayout: {} } }))[0]], [{ cards: [1, 0], mode: "peer" }, {}],
    "the cards an engine keeps for the model itself are no place of a part, and an empty list stays one");
  eq(layout({ config: { RUNNER: "vllm" }, engineId: "E9", values: null }, pack)[0], {}, "another engine keeps other places under the same name: those of the former one go whole");
  const plain = but(RECORD, {}); delete plain.config.trainLayout;
  eq(Object.hasOwn(type(opened(plain), { config: { MMPROJ_FILE: "" } }).over().config, "trainLayout"), false, "a record with no places gets none");
}
eq(layout({ values: { wave: "9216" } }, RECORD, THEIRS)[0], { projector: 1, draft: 0 }, "the places are of the record saved now");
{
  // #772: two people make one change, and the first of them chooses the places beside it. The second one's save moves nothing.
  const card = but(RECORD, { config: { DEVICE: "CUDA0", trainLayout: { projector: 1, draft: 0 } } }), engine = { ...but(RECORD, { config: { RUNNER: "prism", trainLayout: { projector: 1 } } }), engineId: "E3" };
  eq(type(opened(), { config: { DEVICE: "CUDA0" } }).over(card), card, "the same card somebody else has just picked: the places they chose beside it stay");
  eq(type(opened(), { config: { RUNNER: "prism" }, engineId: "E3" }).over(engine), engine, "the same engine somebody else has just picked: its places stay");
  eq(layout({ config: { DEVICE: "CUDA7" } }, RECORD, card), [{}, undefined], "negative: another card than theirs moves the model, and the places go");
}

{
  // #787: a record holds a list of places and cards. Two of them are one by their words, not by what a list is called in a string.
  const places = (trainLayout) => BuildEdit.between(RECORD, but(RECORD, { config: { trainLayout } })).fields;
  eq([places({ projector: 1, draft: 0 }), places({ projector: 0 }), places({}), places(undefined), places({ projector: 0, draft: 0 }), places({ draft: 0, projector: 0 })],
    [["trainLayout"], ["trainLayout"], ["trainLayout"], ["trainLayout"], [], []], "another card of one part, a part gone, no places: another record; the same places in another order: the same");
  const cards = (list) => but(RECORD, { config: { trainLayout: { cards: list, mode: "peer" } } });
  eq([[0, 1], [1, 0], [1], undefined].map((list) => BuildEdit.any(BuildEdit.between(cards([1, 0]), cards(list)))), [true, false, true, true], "the cards of a model are a list, and their order says which one is the main");
}
{
  // #787: the record the words were typed over, as the controller said it, goes with a save. What this form sent is no word of the controller.
  const theirs = but(RECORD, { values: { wave: "8192" } }), edit = type(opened(), { values: { experts: "31" } });
  eq([edit.kept, edit.copy().kept, new BuildEdit().kept], [RECORD, RECORD, null], "the record the form was opened on; an assembly not made yet has none");
  edit.stand(theirs, type(opened(theirs), { values: { experts: "31" } }).now);
  eq([edit.kept, edit.mine.values], [theirs, ["experts"]], "somebody else's save read into the form: the words stand on that record now");
  const sent = edit.over(); edit.stand(sent, reads(sent), { own: true });
  eq([edit.kept, edit.pending], [null, false], "saved here: until the controller says what it kept, no record is named");
}

const out = { claims: pass.length };
''' + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js build-edit: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_build_edit.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, cwd=ROOT, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if done.returncode:
        print(f"js build-edit: FAILED\n{done.stderr.strip()[:3000]}")
        return 1
    print(f"js build-edit: OK — {json.loads(done.stdout.strip().splitlines()[-1])['claims']} claims")
    return 0


if __name__ == "__main__":
    sys.exit(main())
