#!/usr/bin/env python3
"""«Saved, and the process still runs on what it was started with»: when a page says it, where, and when it stops (issues #704, #652).

Two places of the page save an assembly — the train under the map and the settings of the assembly — and both forget everything with the board's
next record. static/js/saved-run.js remembers for them, and the module is loaded FOR REAL; the words (i18n) are a stand-in it asks nothing of.

Pinned by value, each claim with its negative:
  * nothing saved here says nothing; a save says its line at the place it was made, and only there; the last save has the line;
  * a launch begins with its start, in whatever phase it is first seen, with a process and without one: the settings were read before that, so a
    save made while the model is copied or read waits for a restart, and its process joins the same launch, however long after;
  * a restart reads the saved settings when it is asked for: what is saved while the process before still runs waits for the restart after it, at its place,
    through a late report too; saved before it was asked, the line ends with that process; refused, it is the old process's line again (issue #787);
  * the line lives as long as the launch: another pid ends it, and so does the same pid started a minute apart, a start seen after a process, and a
    start after one that failed; the seconds a late report moves the start by do not, nor does a record that does not say the time;
  * settings brought back to what the process runs wait for nothing: «Saved.», without the restart, and no word before «Apply»; what it runs is only
    what a place said before anything was saved over it — said later, it is unknown, and the restart is named;
  * no launch: «Saved.», until one is started;
  * a machine that falls silent hides the line and does not end it; a save made while the assembly stands is about no process;
  * one assembly name on two machines is two assemblies.

Run: python3 scripts/test_js_saved_run.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import assert from "node:assert/strict";
const { SavedRun, pendingCellActions } = await import("../static/js/saved-run.js");
const { TOPOLOGY_READINGS } = await import("../static/js/state.js");
/** A reading of the board that set out now: only such a one may overrule a save with the controller's word. */
const reading = (run, row) => { TOPOLOGY_READINGS.land(TOPOLOGY_READINGS.setOut(), {}); run.see(row); };
const pass = [];
const says = (run, train, settings, why) => {
  assert.deepEqual([run.line("train"), run.line("settings")], [train, settings], why);
  pass.push(why);
};
const LATER = "savedAfterRestart", SAVED = "saved", WAITS = "changeAfterRestart";
let cell = 0;
/** An assembly of its own, seen running in process 41 with settings «thirty», as both places word them. */
const running = () => {
  const run = SavedRun.of("box", `c${++cell}`);
  run.see({ pid: 41, startedAt: 1000 });
  run.note("train", "thirty");
  run.note("settings", "30");
  return run;
};

let run = running();
says(run, "", "", "nothing was saved here");
run.note("train", "twenty");
says(run, "", "", "settings another window saved are no save of this page");

run = running();
run.save("train");
run.note("train", "twenty");
says(run, LATER, "", "the train saved over a running process, and only the train says so");
run.see({ pid: 41, startedAt: 1000 });
run.note("train", "twenty");
says(run, LATER, "", "the board's next record of the same process");
assert.equal(SavedRun.of("box", `c${cell}`), run, "asked for again, it is the same memory");
says(SavedRun.of("other", `c${cell}`), "", "", "the same name on another machine is another assembly");
run.see({ pid: 41 });
says(run, LATER, "", "a record that does not say when the process started");
for (const startedAt of [1007, 1000]) {
  run.see({ pid: 41, startedAt });
  says(run, LATER, "", "a late report moves the start by seconds and the next one moves it back: the same process");
}
run.save("train");
run.note("train", "thirty");
says(run, SAVED, "", "back to what the process runs: there is nothing to wait for");
run.save("train");
run.note("train", "ten");
says(run, LATER, "", "changed once more: weighed against the process, not against the last save");
run.save("settings");
run.note("settings", "10");
says(run, "", LATER, "the settings saved last: the line is there, and there is one");
run.see({ pid: 42, startedAt: 2000 });
says(run, "", "", "another process: the line is over");
run.note("train", "ten");
run.save("train");
run.note("train", "five");
says(run, LATER, "", "the new process runs what was saved when it was started");
run.save("train");
run.note("train", "thirty");
says(run, LATER, "", "what the process before ran is nothing to this one");
run.see({ pid: 42, startedAt: 2600 });
says(run, "", "", "the same number given to another process");
run.note("train", "thirty");
run.save("train");
run.note("train", "forty");
run.see({ pid: 43, startedAt: 2620 });
says(run, "", "", "started again within the minute: another number is another process, however near their starts");

run = running();
run.save("train");
run.note("train", "twenty");
run.see({});
says(run, "", "", "no process is seen: nothing is said of it");
run.note("train", "twenty");
run.see({ pid: 41, startedAt: 1000 });
says(run, LATER, "", "the machine was only silent: the same process, the same line");
run.see({});
run.save("train");
says(run, SAVED, "", "saved while it stands");
run.see({});
says(run, SAVED, "", "and it still stands");
run.see({ pid: 41, startedAt: 1000 });
says(run, "", "", "started: it runs what was saved");

run = SavedRun.of("box", "stands");
run.see({});
says(run, "", "", "an assembly that stands, untouched");
run.save("settings");
says(run, "", SAVED, "saved, with no word of a restart");
run.see({ pid: 7 });
says(run, "", "", "started");

run = SavedRun.of("box", "asking");
run.see({});
pendingCellActions.set("asking", "start");
run.save("settings");
run.note("settings","new");
says(run, "", LATER, "the start asked for settings before the first report");
run.see({});
says(run, "", LATER, "the same start is still pending");
pendingCellActions.delete("asking");
run.see({});
assert.equal(run.ahead("settings"), "", "a refused start leaves no running process");
for (const [now, why] of [[{}, "restarted: no process is seen between the two"], [{ phase: "stopped", pid: null }, "restarted, and the machine says it stands"]]) {
  run = running();
  pendingCellActions.set(run.cell, "restart");
  run.see(now);
  run.save("train");
  run.note("train", "twenty");
  says(run, LATER, "", why);
  run.see({ phase: "loading", pid: 42, startedAt: 2000 });
  pendingCellActions.delete(run.cell);
  says(run, LATER, "", `${why}: the new process read its settings before the save`);
}
// A restart reads the saved settings when it is asked for, and the process it ends runs on for a while (issue #787). What is saved meanwhile is not what the next one runs.
const restarting = (said = "thirty") => {
  const run = running();
  if (said !== "thirty") {
    run.save("train");
    run.note("train", said);
  }
  pendingCellActions.set(run.cell, "restart");
  return run;
};
const OLD = { pid: 41, startedAt: 1000 }, NEW = { pid: 42, startedAt: 2000 }, NONE = { phase: "stopped", pid: null };
const records = (run, rows, train, settings, why) => {
  for (const row of rows) {
    if (row === "answered") pendingCellActions.delete(run.cell);
    else run.see(row);
    says(run, train, settings, `${why} (${JSON.stringify(row)})`);
  }
};
for (const [seen, why] of [[[OLD, { ...OLD, phase: "stopping" }, NONE, { phase: "loading", pid: null }, "answered", NEW, NEW], "the old process ends, and the next one starts"],
                           [[OLD, NEW, "answered", NEW], "the next process is there at the next record"],
                           [[{ ...OLD, phase: "stopping" }, "answered", OLD, { phase: "starting", pid: null }, NEW], "the machine's report is late, and the old process is seen after the answer"],
                           [["answered", OLD, NEW], "answered before any record of the board"]]) {
  run = restarting();
  run.save("train");
  run.note("train", "twenty");
  says(run, LATER, "", `saved while a restart ends the old process: ${why}`);
  records(run, seen, LATER, "", `saved while a restart ends the old process: ${why}`);
  pendingCellActions.delete(run.cell);
  run.see({ pid: 43, startedAt: 3000 });
  says(run, "", "", `${why}, and the launch after runs what was saved`);
}
run = restarting();
run.see(OLD);
pendingCellActions.delete(run.cell);
run.save("settings");
run.note("settings", "20");
records(run, [OLD, NEW], "", LATER, "saved right after the answer, under a report that still names the old process");
run = restarting("twenty");
records(run, [OLD, { ...OLD, phase: "stopping" }], LATER, "", "saved before the restart was asked: the line stands while the old process does");
records(run, [NONE, "answered", NEW], "", "", "and is over with it: the restart took what was saved");
run = restarting("twenty");
assert.deepEqual([run.see(OLD), run.ahead("train", "twenty"), run.ahead("train", "thirty"), run.ahead("train", "ten"), run.ahead("train")], [undefined, "", WAITS, WAITS, WAITS],
  "a change before «Apply» is weighed against what the restart took, not against what the old process runs");
run.save("train");
run.note("train", "thirty");
records(run, [OLD, NONE, NEW], LATER, "", "back to what the old process runs, which is not what the restart took");
run.save("train");
run.note("train", "twenty");
records(run, [NEW, "answered", NEW], SAVED, "", "back to what the restart took: there is nothing to wait for");
run = restarting("twenty");
run.save("train");
run.note("train", "twenty");
records(run, [OLD, NONE, NEW, "answered"], SAVED, "", "what the restart took, saved once more while the old process ends");
run = restarting();
run.said.clear();
run.save("train");
run.note("train", "twenty");
records(run, [OLD, NONE, "answered", NEW], LATER, "", "what the restart took was never said here: the restart is not kept silent");
// Refused, or failed on the way: the old process goes on, and what it runs counts again.
run = restarting("twenty");
run.see(OLD);
run.save("train");
run.note("train", "thirty");
records(run, ["answered", OLD], LATER, "", "refused, and the page cannot tell that from a late report yet");
records(run, [OLD, OLD], SAVED, "", "refused: the old process runs these very settings");
run.save("train");
run.note("train", "ten");
pendingCellActions.set(run.cell, "restart");
records(run, [OLD], LATER, "", "saved after the refusal, and restarted once more");
records(run, [NONE, NEW, "answered"], "", "", "the second restart took what was saved before it");
run = restarting();
run.save("train");
run.note("train", "twenty");
records(run, [OLD, NEW], LATER, "", "saved while the first restart ends the old process");
pendingCellActions.delete(run.cell);
pendingCellActions.set(run.cell, "restart");
records(run, [NEW], LATER, "", "restarted once more before the next record: the line stands with its process");
records(run, [{ pid: 43, startedAt: 3000 }, "answered"], "", "", "the second restart took what was saved over the first");
run = restarting();
run.save("train");
run.note("train", "twenty");
says(run, LATER, "", "saved under a restart that is refused");
pendingCellActions.delete(run.cell);
pendingCellActions.set(run.cell, "restart");
records(run, [OLD], LATER, "", "asked for again before the next record: the old process is still there");
records(run, [NONE, NEW, "answered"], "", "", "and the second restart took what was saved under the refused one");
// The controller's word is of the process seen, and the place is where «Apply» was pressed.
run = restarting();
run.save("train");
run.note("train", "twenty");
reading(run, { ...OLD, restartPending: false });
says(run, LATER, "", "the controller's word is of the old process, which runs these settings, and not of the next one");
reading(run, { ...NEW, restartPending: true });
says(run, LATER, "", "the controller says the same of the next process: the line stays at its place");
reading(run, { ...NEW, restartPending: false });
says(run, SAVED, "", "the controller says that the next process runs these settings");
pendingCellActions.delete(run.cell);
run = running();
pendingCellActions.set("another", "restart");
run.save("train");
run.note("train", "twenty");
run.see(NEW);
says(run, "", "", "a restart of another assembly is not this one's: its new process runs what was saved");
pendingCellActions.delete("another");
run = SavedRun.of("box", "never seen");
pendingCellActions.set(run.cell, "restart");
run.save("settings");
run.note("settings", "20");
records(run, [NONE, NEW, "answered", NEW], "", LATER, "restarted before the page saw any process of it");
run = SavedRun.of("box", "unworded");
run.see({ pid: 8 });
run.save("train");
says(run, LATER, "", "what the process runs was never said: the restart is not kept silent");
run = SavedRun.of("box", "second");
run.see({ pid: 8 });
run.note("train", "thirty");
run.save("train");
run.note("train", "twenty");
run.note("settings", "20");
run.save("settings");
run.note("settings", "10");
run.save("settings");
run.note("settings", "20");
says(run, "", LATER, "the settings opened after the train had saved: what was saved is not taken for what the process runs");
run.save("train");
run.note("train", "thirty");
says(run, SAVED, "", "the train had said it before anything was saved");
// The settings are read before the first phase of a start, so a launch begins there, and its process joins it later.
for (const [phase, pid] of [["resolving"], ["downloading"], ["loading"], ["starting"], ["starting", 50], ["downloading", 50], ["loading", 50], ["warming", 50]]) {
  const when = `${phase}${pid ? " in a process" : ""}: `;
  run = SavedRun.of("box", when);
  run.see({ phase: "stopped", pid: null });
  run.note("train", "thirty");
  assert.equal(run.ahead("train", "twenty"), "", "a change of an assembly that stands waits for nothing");
  run.see({ phase, pid, startedAt: 100 });
  run.note("train", "thirty");
  says(run, "", "", when + "nothing was saved");
  assert.deepEqual([run.ahead("train"), run.ahead("train", "twenty"), run.ahead("train", "thirty")], [WAITS, WAITS, ""],
    when + "a change waits for a restart, weighed or not, unless it is what runs already");
  run.save("train");
  run.note("train", "twenty");
  says(run, LATER, "", when + "saved");
  run.see({ phase: "loading", pid, startedAt: pid ? 100 : 700 });
  says(run, LATER, "", when + "the next phase of the same start");
  run.see({ phase: "running", pid: 50, startedAt: pid ? 100 : 900 });
  says(run, LATER, "", when + "its process, however long after");
  run.save("train");
  run.note("train", "thirty");
  says(run, SAVED, "", when + "back to what it was started with");
  run.save("train");
  run.note("train", "twenty");
  run.see({ phase: "stopping", pid: 50, startedAt: pid ? 100 : 900 });
  says(run, LATER, "", when + "a process on its way out is still there");
  run.see({ phase: "stopping", pid: null });
  says(run, "", "", when + "gone, and only its memory is not free yet");
  run.see({ phase: "resolving", pid: null, startedAt: 2000 });
  says(run, "", "", when + "the next start runs what was saved");
  run.note("train", "twenty");
  run.save("train");
  run.note("train", "ten");
  run.see({ phase: "error", pid: null });
  says(run, "", "", when + "the start failed");
  run.see({ phase: "downloading", pid: null, startedAt: 2000 });
  says(run, "", "", when + "a start after it is another one");
}
run = running();
run.save("train");
run.note("train", "twenty");
run.see({ phase: "downloading", pid: null });
says(run, "", "", "a start seen after a process, its stop unseen, is another launch");
assert.equal(run.ahead("train", "thirty"), WAITS, "what it runs was not said yet");

run = SavedRun.of("box", "late");
run.see({ pid: 9 });
run.see({ pid: 9, startedAt: 500 });
run.save("train");
run.see({ pid: 9, startedAt: 900 });
says(run, "", "", "the time said later counts too");
const out = { claims: pass.length };
'''+ emit("out")


def main():
    node = find_node()
    if node is None:
        print("js saved-run: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_saved_run.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js saved-run: FAILED")
        print(proc.stderr.strip()[:3000])
        return 1
    claims = json.loads(proc.stdout.strip().splitlines()[-1])["claims"]
    print(f"js saved-run: OK — {claims} claims on what was saved over a running process")
    return 0


if __name__ == "__main__":
    sys.exit(main())
