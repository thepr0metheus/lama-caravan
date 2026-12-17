#!/usr/bin/env python3
"""Actual board-clock.js and topology-ask.js: the controller's clock as the page counts it, and the board's read that asks with the
version it holds, by value (issue #85, stage 3).

The board's picture says no ages any more (a report's age, a cell's uptime, the schedules' moment moved it every second): it says times,
and the page counts ages from the controller's clock, heard with each picture. And the page reads the picture naming the version it holds;
the controller answers 304 while nothing changed, and the page keeps its copy. What is pinned, on the real modules:
  - the clock: the controller's moment heard runs on the page's own clock; an age from a moment; no moment is "never" (null), not 0;
    a moment ahead clamps to 0; what is no number is not heard;
  - the read's options: the held version as `If-None-Match` (weak), nothing kept by the browser; no version, no tag;
  - what the page holds after the answer: on 304 (`null`) its copy, its moment moved to the controller's now; on a picture, the
    picture, its moment heard by the clock;
  - `api()` gives null for a 304 — no body to read — and the answer for a 200.

Run: python3 scripts/test_js_board_clock.py
"""
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { BoardClock } = await import(pathToFileURL(process.env.JS_ROOT + "/board-clock.js").href);
const { TopologyAsk } = await import(pathToFileURL(process.env.JS_ROOT + "/topology-ask.js").href);
const { api } = await import(pathToFileURL(process.env.JS_ROOT + "/utils.js").href);
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};

let page = 500;  // the page's own clock, seconds
const clock = new BoardClock(() => page);
clock.hear(1000);
page = 530;
pin("the controller's moment heard runs on the page's own clock: heard 1000 at the page's 500, it is 1030 at the page's 530", clock.now(), 1030);
pin("an age is counted from a moment: 1030 − 1000 = 30 s; a moment ahead of now is 0, not a negative age",
  [clock.since(1000), clock.since(1000.4), clock.since(2000), clock.since("1010")], [30, 30, 0, 20]);
pin("negative: no moment is never — null, not 0 (0 would read as a report just now)",
  [clock.since(null), clock.since(undefined), clock.since(""), clock.since(0), clock.since(-5), clock.since("x")], [null, null, null, null, null, null]);
clock.hear(null); clock.hear("x"); clock.hear(undefined);
pin("negative: what is no number is not heard — the clock keeps what it had", clock.now(), 1030);

pin("the read names the version the page holds, weak, and the browser keeps nothing",
  TopologyAsk.options({ stateVersion: "e9-41" }), { headers: { "If-None-Match": "W/\"e9-41\"" }, cache: "no-store" });
pin("negative: a page that holds no version (a first read, or a picture before stage 3) names none",
  [TopologyAsk.options(null), TopologyAsk.options({ nodes: [] })], [{ cache: "no-store" }, { cache: "no-store" }]);

const held = { stateVersion: "e9-41", time: 900, nodes: [] };
const kept = TopologyAsk.landed(held, null, clock);
pin("304: the page keeps its copy — the same object — confirmed at the controller's now", [kept === held, held.time], [true, 1030]);
const fresh = { stateVersion: "e9-42", time: 1100, nodes: [{ id: "box" }] };
page = 540;
const landed = TopologyAsk.landed(held, fresh, clock);
pin("negative: a new picture replaces the copy, and its moment is heard: 10 s on, the clock says its 1100 + 0", [landed === fresh, Math.round(clock.now())], [true, 1100]);

const realFetch = globalThis.fetch;
globalThis.fetch = async () => new Response(null, { status: 304 });
const notModified = await api("/api/topology", { headers: { "If-None-Match": "W/\"e9-42\"" } });
globalThis.fetch = realFetch;
globalThis.__fetchReply["/api/topology"] = { stateVersion: "e9-43", nodes: [] };
const answered = await api("/api/topology");
pin("api(): 304 is null — nothing new, no body to read; negative: a 200 is its answer", [notModified, answered.stateVersion], [null, "e9-43"]);

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js board clock OK: the real modules in node, ${pins} pins by value`);
process.exit(0);
'''


def main():
    node = find_node()
    if node is None:
        print("js board clock: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_js_board_clock.tmp.mjs"
    probe.write_text(PROBE)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True,
                             env=env, cwd=ROOT, timeout=120)
    finally:
        probe.unlink(missing_ok=True)
    print(run.stdout, end="")
    if run.returncode != 0:
        print(run.stderr, end="", file=sys.stderr)
        print(f"js board clock FAILED: node вышел с кодом {run.returncode}")
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
