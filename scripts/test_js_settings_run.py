#!/usr/bin/env python3
"""The settings of an assembly saved over its running process: which two readings say the same settings, and so whether anything waits for a
restart (static/js/settings-run.js over saved-run.js; issue #652).

A record of the board cannot be compared with a record. An assembly of the launch keeps a few fields; the first «Apply» of the settings writes every
field of the form, its defaults among them. On the stand one number changed and changed back left 26 other fields in the record and another start line,
while the form read both records alike. So the operator who brought the former number back would be told to restart a model for nothing.

The line has two forms: «saved», and «saved, waits for a restart». An assembly nothing was saved over since its launch has none (#752: a stopped one, and
one brought back to what it runs, said nothing at all after «Apply»).

The modules are loaded FOR REAL — this one, saved-run.js, the board's rows (remote-cells.js boardCell) and the numbers of the readings (state.js) —
and the board is read as `refreshTopology` reads it: a reading sets out, lands, and is followed. Pinned by value, each with its negative:
  * nothing saved here says nothing, whatever the records say;
  * a save over a running process waits for a restart, and the next readings of the same process keep it so;
  * a save while the model is copied or read waits too, and still does once the model runs: the start had read the settings of before. Brought back to
    those: saved, and nothing waits;
  * a reading that set out before the save's answer lands after it with the settings of before: the line does not blink;
  * the values of the process brought back and saved: nothing waits, now and after the board has read the record in its new words; changed again: it waits;
  * the process ended, another began: no line; what this one runs is what was saved when it began, in whichever of its words;
  * the machine silent: no line, and the same line when it is heard again; an assembly that stands: saved, and nothing waits;
  * settings another hand saved before the form was filled are not what the process runs: brought back to them, the line stays;
  * a save that left the record as it was: nothing waits;
  * what is a setting: a field, a value, the engine ID; not an empty field, not the order, not the role words the controller lays on a record;
  * what the answer of a save says of a restart is said at once, before the board has read the save (#787): a switch said «off» whose command has no word
    for it leaves the line of the start as it was. An answer that says nothing of it leaves the page to its own comparison;
  * the last place that saved has the line: the train's save takes it from the settings, and theirs from the train;
  * an assembly the board does not name says nothing and breaks nothing.

Run: python3 scripts/test_js_settings_run.py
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
import { pathToFileURL } from "node:url";
const load = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}.js`).href);
const { TOPOLOGY_READINGS, setTopology } = await load("state");
const { SavedRun } = await load("saved-run");
const { SettingsRun } = await load("settings-run");
// The controller cannot import the form. A change to either side's default switches must reach both.
const { readFileSync } = await import("node:fs");
const { toggleFields, defaultOnOptionalToggles } = await load("constants");
const source = readFileSync(process.env.JS_ROOT+"/../../rust/crates/admin/src/domain/assembly.rs","utf8");
const defaults = source.match(/const OFF: &\[Field\] = &\[([^\]]*)\]/);
assert.ok(defaults, "the restart comparison names its default-off switches");
assert.deepEqual([...defaults[1].matchAll(/Field::(\w+)/g)].map(match=>match[1]).sort(),
  toggleFields.filter(key=>key!=="OFFLOAD_MMPROJ" && !defaultOnOptionalToggles.includes(key)).sort());
const LATER = "savedAfterRestart", DONE = "saved", RUNS = { phase: "running", pid: 41, startedAt: 1000 }, STANDS = { phase: "stopped", pid: null, startedAt: null };
const pass = [];
const says = (box, line, why) => { assert.equal(box.line, line, why); pass.push(why); };

let count = 0;
/** One assembly on the board. Its record keeps what it was given; the form reads of it every field, the defaults with them; what the form sends is
 *  kept without the word the controller drops (ENABLE_MLOCK, as on the stand). */
class Box {
  constructor(run = RUNS, record = Box.launched("1")) {
    Object.assign(this, { id: `c${++count}`, run, record });
    this.reads();
  }

  static launched(parallel) {
    return { slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m/a.gguf", HOST: "0.0.0.0", roleWords: { parallel } }, slotValues: { context: "8192", parallel }, engineId: "E1" };
  }

  get row() { return { clientId: "box", cellId: this.id, ...this.run, ...this.record }; }
  get line() { return SettingsRun.line(this.id); }

  /** What the form says of the record, `values` changed in it. */
  form(values = {}, fields = {}, engineId = this.record.engineId) {
    const { roleWords, HOST, ...kept } = this.record.slotConfig;
    return { config: { ALIAS: "a", KV_UNIFIED: "0", ENABLE_MLOCK: "0", MMPROJ_FILE: "", ...kept, ...fields }, values: { ...this.record.slotValues, ...values }, engineId };
  }

  land(number, row = this.row) {
    TOPOLOGY_READINGS.land(number, { nodes: [{ id: "other", servers: null }, { id: "box", servers: [row] }] });
    SettingsRun.follow();
  }

  reads() { this.land(TOPOLOGY_READINGS.setOut()); return this; }
  fill() { SettingsRun.filled(this.id, this.form()); return this; }

  /** «Apply»: the controller keeps what the form sent, and the page hears its answer, with what it says of a restart (`pending`). The board's reading of it
   *  comes later (`reads`). */
  apply(values = {}, fields = {}, engineId = this.record.engineId, ...pending) {
    const sent = this.form(values, fields, engineId);
    const { ENABLE_MLOCK, ...config } = sent.config;
    this.record = { slotConfig: { ...config, roleWords: { parallel: sent.values.parallel } }, slotValues: sent.values, engineId };
    this.answer = SettingsRun.saved(this.id, sent, sent, ...pending);
    return this;
  }

  /** Saved by another hand, in the words of the launch. */
  another(parallel) { this.record = Box.launched(parallel); return this; }
}

const reopened = new Box({...RUNS,restartPending:true},Box.launched("2"));
says(reopened, LATER, "the saved settings differ from the launch before this tab opened");
reopened.apply({parallel:"1"});
reopened.run={...RUNS,restartPending:false};
says(reopened.reads(), DONE, "the controller confirms the settings of the running process");
reopened.run={...RUNS,restartPending:true};
says(reopened.another("3").reads(), LATER, "a later save by another hand");

const comparison = new Box({...RUNS,restartPending:false}).fill();
const sentBeforeSave = TOPOLOGY_READINGS.setOut(), earlier = comparison.row;
comparison.apply({parallel:"2"});comparison.land(sentBeforeSave,earlier);
says(comparison,LATER,"a comparison read before the save cannot undo it");

// The answer of a save says whether the process waits for a restart (#787): a switch said «off» that has no word for it leaves the start's line as it was.
const off = { "flash-attention": false }, tells = (pending) => ({ ...RUNS, restartPending: pending });
let told = new Box(tells(false)).fill();
const sentBefore = TOPOLOGY_READINGS.setOut(), asItWas = { ...told.row, restartPending: true };
told.apply(off, {}, "E1", false);
says(told, DONE, "the controller says the line of the start is as it was: nothing waits, before the board has read the save");
assert.equal(told.answer, DONE, "and the hand that saved is told so");
told.land(sentBefore, asItWas);
says(told, DONE, "a reading that set out before the answer cannot undo it");
says(told.reads(), DONE, "the board read the save, and says the same");
told.apply({ parallel: "2" }, {}, "E1", true);
says(told, LATER, "the next save changes the line");
told.apply({ parallel: "1" }, {}, "E1", false);
says(told, DONE, "and the one after brings it back");
told = new Box(tells(true)).fill();
told.apply({}, {}, "E1", true);
says(told, LATER, "saved as it is over a process that waits already, and nobody here saw what that one runs: it waits still");
for (const none of [undefined, null]) {
  told = new Box().fill();
  told.apply(off, {}, "E1", none);
  says(told, LATER, `an answer that says nothing of a restart (${none}): the page weighs the settings itself`);
}
told = new Box(STANDS).fill();
told.apply(off, {}, "E1", null);
says(told, DONE, "an assembly that stands: saved, whatever was changed");
let box = new Box();
says(box, "", "nothing was saved here");
says(box.fill(), "", "the form filled is no save");
says(box.another("7").reads(), "", "another window saved: no save of this page");

box = new Box().fill();
box.apply({ parallel: "2" });
says(box, LATER, "saved over a running process: the line, before the board has read the save");
assert.equal(box.answer, LATER, "and the hand that saved is told the same");
says(box.reads(), LATER, "the board read the save, the same process runs");
says(box.reads(), LATER, "and once more");
box.apply({ parallel: "1" });
says(box, DONE, "the values of the process brought back: nothing waits, though the record keeps fields it did not keep before");
assert.equal(box.answer, DONE, "and the hand that saved is told so");
says(box.reads(), DONE, "the board read the record in its new words: still nothing waits");
says(box.fill(), DONE, "the form filled anew from it");
box.apply({ parallel: "3" });
says(box.reads(), LATER, "changed again: weighed against the process");

for (const [phase, pid] of [["downloading", null], ["starting", null], ["starting", 41], ["loading", null], ["loading", 41]]) {
  const when = `${phase}${pid ? " in its process" : ", no process yet"}: `;
  box = new Box(STANDS).fill();
  box.run = { phase, pid, startedAt: pid ? 1000 : 990 };
  says(box.reads(), "", when + "started, and nothing was saved over it");
  box.apply({ parallel: "2" });
  says(box, LATER, when + "saved: the start had read the settings of before");
  assert.equal(box.answer, LATER, "and the hand that saved is told so");
  says(box.reads(), LATER, when + "the board read the save");
  box.run = RUNS;
  says(box.reads(), LATER, when + "the model runs, on the settings of before");
  box.apply({ parallel: "1" });
  says(box.reads(), DONE, when + "brought back to what it was started with: nothing waits");
  box.apply({ parallel: "2" });
  says(box.reads(), LATER, when + "and changed again");
}

box = new Box().fill();
const late = TOPOLOGY_READINGS.setOut(), before = box.row;
box.apply({ parallel: "2" });
box.land(late, before);
says(box, LATER, "a reading that set out before the save lands after it with the old settings: the line does not blink");
says(box.reads(), LATER, "and the next one says the new ones");

box = new Box().fill();
box.apply({ parallel: "2" }).reads();
box.run = { phase: "stopping", pid: 41, startedAt: 1000 };
says(box.reads(), LATER, "the process is being stopped: it is the same one");
box.run = STANDS;
says(box.reads(), "", "no process: no line");
box.run = { phase: "running", pid: 42, startedAt: 2000 };
says(box.reads(), "", "another process runs what was saved");
box.apply({ parallel: "1" });
says(box.reads(), LATER, "saved over the new process, though the one before ran just that");
box.apply({ parallel: "2" });
says(box.reads(), DONE, "and brought back to what the new one runs");

box = new Box().fill();
box.apply({ parallel: "2" }).reads();
box.run = { phase: "warming", pid: 42, startedAt: 2000 };
says(box.reads(), "", "another process at once, its model still being read: no line");

box = new Box().fill();
box.apply({ parallel: "2" }).reads();
box.run = { ...STANDS, phase: "unknown" };
says(box.reads(), "", "the machine is silent: nobody knows what runs");
box.run = RUNS;
says(box.reads(), LATER, "heard again, the same process: the same line");

box = new Box(STANDS).fill();
box.apply({ parallel: "2" });
says(box, DONE, "saved while it stands: nothing waits");
assert.equal(box.answer, DONE, "and the hand that saved is told so");
box.reads();
box.run = RUNS;
says(box.reads(), "", "started: it runs what was saved");

box = new Box();
box.another("5").reads().fill();
box.apply({ parallel: "2" }).reads();
box.apply({ parallel: "5" });
says(box.reads(), LATER, "brought back to what another hand saved over the process: the process does not run it");

box = new Box().fill();
box.apply({ parallel: "2" }).reads();
box.apply({ parallel: "1" }).reads();
box.run = { phase: "running", pid: 50, startedAt: 5000 };
box.reads();
box.apply({ parallel: "2" }).reads();
box.record = Box.launched("1");
says(box.reads(), DONE, "the words of the launch and the words of the form are one and the same, whichever the process began with");

box = new Box().fill();
box.apply({ parallel: "2" }).reads();
says(box.another("1").reads(), DONE, "another hand brought back what the process runs: nothing waits");
box.apply({ parallel: "2" });
says(box, LATER, "saved here once more: a save is weighed against the first reading after it, and what another hand saved later is not taken for it");

box = new Box().fill();
const kept = box.record;
box.apply({ parallel: "2" });
box.record = kept;
says(box, LATER, "saved: the controller has not shown the record yet");
says(box.reads(), DONE, "the save left the record as it was: nothing waits");

for (const [change, line, why] of [
  [[{}, { MMPROJ_FILE: null }], DONE, "an empty field and no field are one"],
  [[{}, { THREADS: "8" }], LATER, "a field"],
  [[{ parallel: undefined }], LATER, "a value taken away"],
  [[{ "flash-attention": false }], LATER, "a switch said «off» that was not said"],
  [[{}, {}, "E5"], LATER, "the engine ID"],
]) {
  box = new Box().fill();
  box.apply(...change);
  says(box, line, `what is a setting: ${why}`);
}
box = new Box().fill();
box.apply({ parallel: "2" }).reads();
box.record = { ...box.record, slotConfig: Object.fromEntries(Object.entries(box.record.slotConfig).reverse()) };
box.apply({ parallel: "1" }).reads();
box.record = { ...box.record, slotConfig: Object.fromEntries(Object.entries({ ...box.record.slotConfig, roleWords: { parallel: "1", context: "8192" } }).reverse()) };
says(box.reads(), DONE, "the order of the fields and the role words laid on the record are no settings");

box = new Box().fill();
const train = SavedRun.of("box", box.id);
train.note("train", "one");
box.apply({ parallel: "2" }).reads();
train.save("train");
train.note("train", "two");
says(box, "", "the train saved last: the line is the train's");
assert.equal(train.line("train"), LATER, "the train says it");
box.apply({ parallel: "3" });
says(box, LATER, "the settings saved last: the line is theirs");
assert.equal(train.line("train"), "", "and the train is silent");

setTopology(null);
SettingsRun.follow();
assert.deepEqual([SettingsRun.line("c404"), SettingsRun.saved("c404", box.form()), SettingsRun.filled("c404", box.form()), SettingsRun.line("new:box")], ["", "", undefined, ""]);
pass.push("an assembly the board does not name: nothing said, nothing broken");
const out = { claims: pass.length };
''' + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js settings-run: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_settings_run.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, cwd=ROOT, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if done.returncode:
        print(f"js settings-run: FAILED\n{done.stderr.strip()[:2500]}")
        return 1
    print(f"js settings-run: OK — {json.loads(done.stdout.strip().splitlines()[-1])['claims']} claims")
    return 0


if __name__ == "__main__":
    sys.exit(main())
