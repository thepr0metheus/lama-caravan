#!/usr/bin/env python3
"""Actual topology-merge.js and the change-set path of topology-ask.js, by value (issue #85, stage 4).

The board asks what changed since the version it holds (`?since=`), and the controller answers with the machines, cells and scouts'
reports whose items changed, the other parts that changed, the parts that went and the order of what there is. The page puts them
together with its copy in one place, and the renderers get the same full picture a whole read gives. What is pinned, on the real modules:
  - a changed machine comes without its cells and keeps the held ones; a changed cell replaces its row; a new cell and a new machine
    appear; what the order no longer names goes; the order is the order given;
  - changed parts replace the held ones, gone parts go, the rest is the held copy (shared, not rebuilt); the version and the moment are
    the change set's;
  - a machine whose cells came whole takes them whole;
  - negative: changes reckoned from another version, or naming an item the page does not hold, put nothing together (null), and the
    page then forgets its version so that its next read is a whole one, its copy unconfirmed;
  - the read goes to `?since=<the held version>`; a page with no version reads the whole picture.

Run: python3 scripts/test_js_topology_merge.py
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
const { TopologyMerge } = await import(pathToFileURL(process.env.JS_ROOT + "/topology-merge.js").href);
const { TopologyAsk } = await import(pathToFileURL(process.env.JS_ROOT + "/topology-ask.js").href);
const { BoardClock } = await import(pathToFileURL(process.env.JS_ROOT + "/board-clock.js").href);
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const cell = (cellId, phase) => ({ cellId, phase });
const held = () => ({
  stateVersion: "e-4", time: 100, proxies: [{ id: "p1" }], pools: [{ id: "a" }], reader: { name: null },
  nodes: [{ id: "box", gpus: [1], servers: [cell("c1", "running"), cell("c2", "stopped")] }, { id: "old", gpus: [], servers: [cell("c9", "running")] }],
  hosts: [{ id: "box", lastSeen: 100 }, { id: "old", lastSeen: 90 }],
});
const changes = (extra = {}) => ({
  changesSince: "e-4", stateVersion: "e-5", time: 105,
  nodes: [{ id: "box", gpus: [2] }, { id: "new", gpus: [] }],
  cells: { box: [cell("c2", "running"), cell("c3", "starting")], new: [cell("c7", "running")] },
  hosts: [{ id: "box", lastSeen: 105 }, { id: "new", lastSeen: 105 }],
  parts: { pools: [{ id: "b" }] }, removedParts: ["reader"],
  order: { nodes: ["new", "box"], cells: { new: ["c7"], box: ["c3", "c1", "c2"] }, hosts: ["box", "new"] },
  ...extra,
});

const was = held();
const got = TopologyMerge.apply(was, changes());
pin("the machines in the order given; a changed machine with its new record and its cells; a new machine; the one the order no longer names goes",
  got.nodes.map((n) => [n.id, n.gpus, n.servers.map((s) => `${s.cellId}:${s.phase}`)]),
  [["new", [], ["c7:running"]], ["box", [2], ["c3:starting", "c1:running", "c2:running"]]]);
pin("the reports by the order; changed parts replaced, gone parts gone, the rest the held copy itself; the version and the moment the changes'",
  [got.hosts.map((h) => `${h.id}:${h.lastSeen}`), got.pools, "reader" in got, got.proxies === was.proxies, got.stateVersion, got.time],
  [["box:105", "new:105"], [{ id: "b" }], false, true, "e-5", 105]);
pin("an unchanged cell is the held row itself; the held copy is left as it was", [got.nodes[1].servers[1] === was.nodes[0].servers[0], was.stateVersion, was.nodes.length], [true, "e-4", 2]);
const whole = TopologyMerge.apply(held(), changes({ nodes: [], cells: { box: [cell("x1", "running")] }, order: { nodes: ["box"], cells: { box: null }, hosts: ["box", "old"] } }));
pin("a machine whose cells came whole takes them whole", whole.nodes[0].servers.map((s) => s.cellId), ["x1"]);
pin("negative: changes reckoned from another version put nothing together", TopologyMerge.apply(held(), changes({ changesSince: "e-3" })), null);
pin("negative: changes naming a machine, a cell or a report the page does not hold put nothing together",
  [TopologyMerge.apply(held(), changes({ nodes: [], order: { nodes: ["ghost"], cells: { ghost: [] }, hosts: [] } })),
   TopologyMerge.apply(held(), changes({ cells: {}, order: { nodes: ["box"], cells: { box: ["c404"] }, hosts: [] } })),
   TopologyMerge.apply(held(), changes({ hosts: [], order: { ...changes().order, hosts: ["box", "ghost"] } }))], [null, null, null]);

let page = 0;
const clock = new BoardClock(() => page);
const kept = held();
const landed = TopologyAsk.landed(kept, changes(), clock);
pin("the read lands the changes as the merged picture, its moment heard", [landed.stateVersion, landed === kept, Math.round(clock.now())], ["e-5", false, 105]);
const lost = held();
const after = TopologyAsk.landed(lost, changes({ changesSince: "e-1" }), clock);
pin("negative: changes that do not fit leave the copy unconfirmed and without its version — the next read is a whole one",
  [after === lost, lost.time, "stateVersion" in lost, TopologyAsk.path(lost)], [true, 100, false, "/api/topology"]);
pin("the read asks what changed since the held version; a page that holds none reads the whole picture",
  [TopologyAsk.path({ stateVersion: "e9-41" }), TopologyAsk.path(null)], ["/api/topology?since=e9-41", "/api/topology"]);

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js topology merge OK: the real modules in node, ${pins} pins by value`);
process.exit(0);
'''


def main():
    node = find_node()
    if node is None:
        print("js topology merge: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_js_topology_merge.tmp.mjs"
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
        print(f"js topology merge FAILED: node вышел с кодом {run.returncode}")
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
