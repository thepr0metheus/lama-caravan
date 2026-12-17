#!/usr/bin/env python3
"""Actual board-heads.js: a column's title names the section its scrolled body shows at its top, by value (issue #83).

The machines' column of the main board holds the cloud providers too, under the machines. Its title stands over the body that scrolls
(the owner, 2026-10-18: "the headings outside the area I scroll, shown always"), and it said "Machines" over the providers' accounts once
the body was scrolled down to them (2026-11-14, on the owner's 1956×866 screen). What is pinned, on the real module:
  - the decision (ColumnHeads.current): the column's first section until the next section's own head reaches the body's top (within a
    pixel: a scroll can stop a fraction short), then that section — the last one reached when there are more; a head below the top,
    or one with no place, has not been reached;
  - the drawing (follow): the title shows the word of its section and hides the others (the machines' tip goes with the machines' word),
    and it goes back when the body is scrolled up again; a body whose column has no such title (the clients'), or no column at all, is let
    be; a scroll that leaves the section where it was writes nothing.

Run: python3 scripts/test_js_board_heads.py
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
const { ColumnHeads, COLUMN_HEADS } = await import(pathToFileURL(process.env.JS_ROOT + "/board-heads.js").href);
const failed = [];
let pins = 0;
const pin = (what, got, want) => {
  pins++;
  const a = JSON.stringify(got), b = JSON.stringify(want);
  console.log(a === b ? `  ok  ${what}` : ` FAIL ${what}\n       got  ${a}\n       want ${b}`);
  if (a !== b) failed.push(what);
};
const P = (at) => [{ name: "providers", at }];

pin("the column's first section while the next one's head is below the top: far below, and 2 px short of it",
  [ColumnHeads.current(P(900), "machines"), ColumnHeads.current(P(2), "machines")], ["machines", "machines"]);
pin("defect-history (issue #83): once the providers' head reaches the top — at it, within a pixel of it, scrolled past it — the title is theirs",
  [ColumnHeads.current(P(0), "machines"), ColumnHeads.current(P(1), "machines"), ColumnHeads.current(P(0.4), "machines"), ColumnHeads.current(P(-300), "machines")],
  ["providers", "providers", "providers", "providers"]);
pin("with more sections, the last one whose head has reached the top",
  [ColumnHeads.current([{ name: "a", at: -500 }, { name: "b", at: -10 }], "first"), ColumnHeads.current([{ name: "a", at: -10 }, { name: "b", at: 50 }], "first")], ["b", "a"]);
pin("negative: no heads, or a head with no place, leave the first section",
  [ColumnHeads.current([], "machines"), ColumnHeads.current(null, "machines"), ColumnHeads.current([{ name: "providers" }], "machines"), ColumnHeads.current([{ name: "providers", at: "x" }], "machines")],
  ["machines", "machines", "machines", "machines"]);

// A column as index.html builds it: the title with a word for each section (the machines' tip goes with their word), the body with the
// providers' head inside; the body's top at 100 px, the head's where the scroll puts it.
const column = () => {
  const word = (of, hidden) => ({ dataset: { boardHeadOf: of }, hidden });
  const words = [word("machines", false), word("providers", true), word("machines", false)];
  const title = { dataset: { boardColHeads: "machines", boardSection: "machines" }, querySelectorAll: (sel) => (sel === "[data-board-head-of]" ? words : []) };
  const at = { top: 900 };
  const head = { dataset: { boardSectionHead: "providers" }, getBoundingClientRect: () => ({ top: at.top }) };
  const col = { querySelector: (sel) => (sel === ":scope > [data-board-col-heads]" ? title : null) };
  const body = { closest: (sel) => (sel === ".board-col" ? col : null), getBoundingClientRect: () => ({ top: 100 }),
                 querySelectorAll: (sel) => (sel === "[data-board-section-head]" ? [head] : []) };
  return { words, title, at, body };
};
const shown = (c) => [c.title.dataset.boardSection, c.words.map((w) => w.hidden)];

const c = column();
const seen = [];
for (const top of [900, 100, 40, 300]) { c.at.top = top; COLUMN_HEADS.follow(c.body); seen.push(shown(c)); }
pin("follow: the machines' word while the providers' head is below the top; theirs once it reaches it and while scrolled past; the machines' again when scrolled back up — the tip goes with the machines' word",
  seen, [["machines", [false, true, false]], ["providers", [true, false, true]], ["providers", [true, false, true]], ["machines", [false, true, false]]]);

const still = column();
still.words.forEach((w) => { w.hidden = "untouched"; });
COLUMN_HEADS.follow(still.body);
pin("negative: a scroll that leaves the section where it was writes nothing", still.words.map((w) => w.hidden), ["untouched", "untouched", "untouched"]);

const clients = column();
clients.body.closest = (sel) => (sel === ".board-col" ? { querySelector: () => null } : null);
clients.at.top = 0;
const lone = (() => { try { COLUMN_HEADS.follow(clients.body); COLUMN_HEADS.follow({ classList: {} }); COLUMN_HEADS.follow(null); return "let be"; } catch (e) { return String(e); } })();
pin("negative: a body whose column has no such title (the clients'), one with no column and none at all are let be",
  [lone, shown(clients)], ["let be", ["machines", [false, true, false]]]);

if (failed.length) { console.log(`\nFAILED (${failed.length}):`); process.exit(1); }
console.log(`js board heads OK: the real module in node, ${pins} pins by value`);
process.exit(0);
'''


def main():
    node = find_node()
    if node is None:
        print("js board heads: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_js_board_heads.tmp.mjs"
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
        print(f"js board heads FAILED: node вышел с кодом {run.returncode}")
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
