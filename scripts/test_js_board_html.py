#!/usr/bin/env python3
"""The board's HTML, byte for byte: what every function of static/js/topology-nodes.js says on the 800 cases of test_js_topology_nodes.py.

Why (#687): the board file is cut into classes, and the cut must change how the code is made and nothing of what the board shows. The
pins of test_js_topology_nodes.py look at the pieces of an answer (a chip, a title, a class). This test looks at the whole answer: it
runs the same pins on the real module, writes down every string a function of the module gives (its name, its length and the first
16 hex of its SHA-256) and holds the list to tests/golden-board/topology-nodes.json. A letter that moves in a card, a line, a lane or
a window is a difference here, and the report names the pin, the call and the function.

An answer changed on purpose (the next change of the board, not a cut): run the test with --write. The file's diff in the merge
request says which pins changed. `--dump DIR` writes the whole text of every answer to DIR (one file per pin and call), so the
before and the after of a difference are two folders to `diff -r`.

Run: python3 scripts/test_js_board_html.py [--write] [--dump DIR]
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
import test_js_topology_nodes as board  # noqa: E402


class BoardRecording:
    """The pins of the board's snapshot run once more, with every string answer of the module written down."""

    GOLDEN = ROOT / "tests" / "golden-board" / "topology-nodes.json"
    #: The line of the preamble that loads the module; the recording takes its place.
    LOAD = 'const m = await import(pathToFileURL(process.env.JS_ROOT + "/topology-nodes.js").href);'
    #: A function of the module is wrapped to write what it answers (a string as it is, an object as its JSON); a class, a constant and a set are given as they are.
    WRAP = r"""
import { createHash } from "node:crypto";
const __real = await import(pathToFileURL(process.env.JS_ROOT + "/topology-nodes.js").href);
const __rec = [];
const __dump = process.env.BOARD_DUMP === "1";
const m = new Proxy(__real, { get: (module, key) => {
  const value = module[key];
  if (typeof value !== "function" || /^[A-Z]/.test(String(key))) return value;
  return (...args) => {
    const said = value(...args);
    const text = typeof said === "string" ? said : said !== null && typeof said === "object" ? (() => { try { return JSON.stringify(said); } catch { return undefined; } })() : undefined;
    if (text !== undefined) __rec.push([key, text.length, createHash("sha256").update(text).digest("hex").slice(0, 16), __dump ? text : undefined]);
    return said;
  };
} });
const __note = (key, said) => {
  const text = typeof said === "string" ? said : JSON.stringify(said);
  __rec.push([key, text.length, createHash("sha256").update(text).digest("hex").slice(0, 16), __dump ? text : undefined]);
};
const __answers = {};
"""

    #: What the 807 pins do not call: the functions of the module they never reach, and the parts of the board they only reach through
    #: another. (id, setup, the JS that writes down an answer.) A cell, a machine and its servers are the snapshot's own (`mk`, `node`).
    EXTRA = [
        ("extra_machine_head_html", "const servers = [mk({ phase: \"running\" }), mk({ cellId: \"c22002\", phase: \"stopped\" }), mk({ cellId: \"c22003\", phase: \"error\", lastError: \"boom\" })];",
         "__note(\"machineHeadOf.html\", m.machineHeadOf({ ...node, online: true, servers }, { side: m.machineSideHtml(node, servers) }).html())"),
        ("extra_machine_side", "", "__note(\"machineSideHtml\", m.machineSideHtml({ ...node, online: true }, [mk({ phase: \"running\" })], \"<p>stats</p>\"))"),
        ("extra_launchers", "const servers = [mk({ phase: \"running\" })];", "__note(\"nodeLaunchersHtml\", m.nodeLaunchersHtml({ ...node, online: true, servers }, servers))"),
        ("extra_cell_filter", "const servers = [mk({ phase: \"running\" })];", "__note(\"nodeCellFilter\", m.nodeCellFilter({ ...node, online: true, servers }, servers))"),
        ("extra_sizes", "", "__note(\"engineSizeText\", [m.engineSizeText(0), m.engineSizeText(1234567890), m.engineSizeText(null)])"),
        ("extra_gpu_who", "const g = { index: 0, name: \"RTX\", memoryTotalMiB: 24576, memoryUsedMiB: 9000 };",
         "__note(\"gpuWho\", [m.gpuWhoHtml({ ...node, servers: [mk({ phase: \"running\" })] }, g), m.gpuCellsOn({ ...node, servers: [mk({ phase: \"running\" })] }, g).length])"),
        ("extra_machine_words", "st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, llamas: [], nodes: [{ ...node, controllerMachine: true }] });",
         "__note(\"machineWords\", [m.machineMissingHtml(\"h9\"), m.nodeRoleWord(node), m.nodeGroupName(node), m.isControllerMachine(\"h1\"), m.isControllerMachine(\"h2\"), m.engineRunnerOf(mk({ phase: \"running\" }))])"),
        ("extra_card_only_launcher", "", "__note(\"nodeServerCardHtml.only\", [m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: true, only: \"caravan\" }), m.nodeServerCardHtml(node, mk({ phase: \"running\" }), { fold: true, only: \"vllm\" })])"),
    ]

    def __init__(self):
        self.pins = board.PINS + [(pid, setup, expr, "null", "") for pid, setup, expr in BoardRecording.EXTRA]

    def probe(self):
        """The JS of the run: the preamble with the module wrapped, each pin as the snapshot runs it, and what was written down."""
        if BoardRecording.LOAD not in board.PREAMBLE:
            raise SystemExit("test_js_board_html FAILED: the preamble of test_js_topology_nodes.py does not load the module in the line this test replaces")
        body = []
        # What the record is cleared of is the run before the pin: the setup of a pin draws too (a card in `const h = …`), and its answers are held.
        for pid, setup, expr, _expected, _message in self.pins:
            key = json.dumps(pid)
            body.append(f"try {{ reset(); __rec.length = 0; {setup}\n  ({expr}); }} catch (e) {{ __rec.push([\"__threw\", 0, String(e && e.message || e).slice(0, 80)]); }}\n"
                        f"__answers[{key}] = __rec.splice(0);")
        return board.PREAMBLE.replace(BoardRecording.LOAD, BoardRecording.WRAP) + "\n".join(body) + emit("__answers")

    def run(self, dump):
        node = find_node()
        if node is None:
            print("js board html: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
            return None
        harness = ROOT / "scripts" / "_js_harness.mjs"
        probe = ROOT / "scripts" / ".probe_js_board_html.tmp.mjs"
        probe.write_text(self.probe())
        try:
            env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": board.STUBS, "BOARD_DUMP": "1" if dump else "0",
                   "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
            done = subprocess.run(probe_args(node, harness, probe), capture_output=True, text=True, env=env, cwd=ROOT, timeout=180)
        finally:
            probe.unlink(missing_ok=True)
        if done.returncode != 0:
            print(done.stdout)
            print(done.stderr)
            raise SystemExit(f"js board html FAILED: node вышел с кодом {done.returncode}")
        return json.loads(done.stdout.strip().splitlines()[-1])

    @staticmethod
    def kept(answers):
        """What the file holds of a run: a line a pin, each answer [function, length, hash]."""
        return {pid: [row[:3] for row in rows] for pid, rows in answers.items()}

    def write(self, kept):
        BoardRecording.GOLDEN.parent.mkdir(parents=True, exist_ok=True)
        lines = [json.dumps(pid) + ": " + json.dumps(rows, ensure_ascii=False) for pid, rows in kept.items()]
        BoardRecording.GOLDEN.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")

    @staticmethod
    def differences(want, have):
        out = []
        for pid in sorted(set(want) | set(have)):
            before, after = want.get(pid), have.get(pid)
            if before is None or after is None:
                out.append(f"{pid}: {'нет в эталоне' if before is None else 'нет в прогоне'}")
                continue
            if len(before) != len(after):
                out.append(f"{pid}: ответов было {len(before)}, стало {len(after)}")
                continue
            for at, (a, b) in enumerate(zip(before, after)):
                if a != b:
                    out.append(f"{pid} [вызов {at}] {b[0]}: было {a[1]} знаков {a[2]}, стало {b[1]} знаков {b[2]}")
        return out

    @staticmethod
    def dump(answers, folder):
        folder = Path(folder)
        folder.mkdir(parents=True, exist_ok=True)
        for pid, rows in answers.items():
            for at, row in enumerate(rows):
                if len(row) > 3 and row[3] is not None:
                    (folder / f"{pid}.{at}.{row[0]}.html").write_text(row[3], encoding="utf-8")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="write the golden file again")
    parser.add_argument("--dump", metavar="DIR", help="write the whole text of every answer to DIR")
    args = parser.parse_args()
    rec = BoardRecording()
    answers = rec.run(bool(args.dump))
    if answers is None:
        return 0
    if args.dump:
        BoardRecording.dump(answers, args.dump)
    have = BoardRecording.kept(answers)
    calls = sum(len(rows) for rows in have.values())
    if calls < 500:
        print(f"js board html FAILED: всего {calls} ответов функций доски — прогон пуст или урезан")
        return 1
    threw = [pid for pid, rows in have.items() if any(row[0] == "__threw" for row in rows)]
    # A pin whose probe threw says its message in the answer, and the message is as good a fact as a string.
    if args.write:
        rec.write(have)
        print(f"js board html: written {BoardRecording.GOLDEN.relative_to(ROOT)}: {len(have)} pins, {calls} answers ({len(threw)} threw)")
        return 0
    if not BoardRecording.GOLDEN.exists():
        print("js board html FAILED: эталона нет — запишите его: python3 scripts/test_js_board_html.py --write")
        return 1
    want = json.loads(BoardRecording.GOLDEN.read_text(encoding="utf-8"))
    wrong = BoardRecording.differences(want, have)
    if wrong:
        print(f"js board html FAILED: {len(wrong)} различий с эталоном tests/golden-board/topology-nodes.json")
        for line in wrong[:40]:
            print("  - " + line)
        return 1
    print(f"js board html OK: {len(have)} пинов, {calls} ответов функций доски совпали с эталоном байт в байт")
    return 0


if __name__ == "__main__":
    sys.exit(main())
