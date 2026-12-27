#!/usr/bin/env python3
"""Value snapshot: the board's modules evaluate whole — no module reads a binding before its owner ran.

On 2026-11-20 the board was dead: "This page did not finish loading — scripts did not initialise: Cannot access
'LAUNCH_CATALOG' before initialization". The page is ES modules, and its imports form cycles by design (a class module
imports the words, the words import the form, the form imports the board's renderer, the renderer imports the class module
again). A cycle is harmless until a module USES another module's binding while the graph is still evaluating:
`cell-settings.js` builds its one `CELL_SETTINGS` as it evaluates, and that class read `LAUNCH_CATALOG` in its
constructor's default — a binding whose module had been entered but not finished, so the read hit the temporal dead zone
and the whole page stopped, while every pin in the tree was green: each of them imported its own module with a fake of
the neighbour, and nobody imported the page's own entry in one process.

This is that test: node, a stub of the browser, and one module graph evaluated in a fresh process. It must reach its end
("LOADED"). A binding read before its module ran is the failure this guard is for and it is red; any other error means
the stub lacks something the module wants, and is reported with its words (the guard is not a browser).

The list of graphs to boot is the folder `static/js/**/*.js` — every module of the board, one entry each — and not a
hand-written list of names. That is the whole point: the board died on 2026-11-20 because the only entry anyone booted
was the page's own `main.js`, whose order of evaluation happened to keep the traps apart. A module is not safe because
the page loads it second today; it is safe when its graph is whole whichever way it is entered, so every module is
booted as an entry of its own — and a module added tomorrow is covered the day it lands, with no list to update and
nothing to forget to add. Nothing is picked out, nothing is skipped.

Every entry loads whole today. When one does not, this guard names it instead of quietly not looking: its name goes once
into `RING`, with the place where the read stands. Such a row is the same defect as the board's outage, in the one shape
the accepted fix does not reach: the lazy `get` closes a class built as its module evaluates — those were closed in
issue #206 — but not a module that builds its own singletons while it itself evaluates, where there is no `this` to
hang an accessor on. The last three such rings (cloud.js building POOL_STEPS, POOL_CARDS and RESET_CARDS as it evaluated)
were closed in issue #208 by moving each singleton to the module that owns its class, so `RING` stands empty. A row is
not a pass: it is the absence said out loud, printed on every run. The list cannot rot in either direction — a module
that dies without a row is red, a row whose module loads whole is red (the ring closed, delete the row), a row whose
module is gone is red, and a sweep that found no module at all is red: a guard that booted nothing must not read as one
that checked everything. An empty table is not a blind guard — every module is still booted, and a new ring is red.

`--only MODULE` boots that one entry and says so. It is for the self-test (scripts/test_guards_fail.py): it puts a ring back and
asks the module that dies of it, one node instead of a sweep of them all. The check itself is started with no arguments.

Run: python3 scripts/test_js_boot.py [--only static/js/main.js]
"""
import argparse
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_args, node_search_paths  # noqa: E402

# A browser, enough of one for a module graph to evaluate: every element answers every question a module asks of it.
PROBE = r"""
const element = () => ({
  addEventListener() {}, removeEventListener() {}, dispatchEvent() {}, querySelector: () => null, querySelectorAll: () => [],
  createElement: () => element(), appendChild() {}, append() {}, removeChild() {}, remove() {}, insertBefore() {}, replaceChildren() {},
  setAttribute() {}, removeAttribute() {}, getAttribute: () => null, hasAttribute: () => false, closest: () => null,
  classList: { add() {}, remove() {}, toggle() {}, contains: () => false }, style: {}, dataset: {}, children: [], childNodes: [],
  cloneNode: () => element(), getContext: () => null, focus() {}, blur() {}, click() {}, scrollIntoView() {},
  getBoundingClientRect: () => ({ top: 0, left: 0, width: 0, height: 0, right: 0, bottom: 0 }), offsetWidth: 0, offsetHeight: 0,
  innerHTML: "", textContent: "", value: "", checked: false, selectionStart: 0, selectionEnd: 0, setSelectionRange() {},
});
const listener = () => {};
Object.assign(globalThis, {
  window: globalThis, addEventListener: listener, removeEventListener: listener, dispatchEvent: () => true,
  document: Object.assign(element(), { documentElement: element(), body: element(), head: element(), readyState: "complete" }),
  localStorage: { getItem: () => null, setItem() {}, removeItem() {}, key: () => null, length: 0 },
  sessionStorage: { getItem: () => null, setItem() {}, removeItem() {} },
  location: { href: "http://127.0.0.1/board", pathname: "/board", search: "", hash: "" },
  matchMedia: () => ({ matches: false, addEventListener() {}, addListener() {} }),
  requestAnimationFrame: (fn) => setTimeout(fn, 0), cancelAnimationFrame: () => {},
  fetch: async () => ({ ok: true, status: 200, json: async () => ({}), text: async () => "" }),
  EventSource: class { addEventListener() {} close() {} },
  WebSocket: class { addEventListener() {} close() {} },
  ResizeObserver: class { observe() {} unobserve() {} disconnect() {} },
  IntersectionObserver: class { observe() {} unobserve() {} disconnect() {} },
  MutationObserver: class { observe() {} disconnect() {} takeRecords() { return []; } },
  DOMRect: class {}, CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init && init.detail; } },
  getComputedStyle: () => ({ getPropertyValue: () => "" }),
  innerWidth: 1280, innerHeight: 800, scrollTo() {}, alert() {}, confirm: () => false, prompt: () => null,
});
const timer = setTimeout(() => { console.log("STILL-LOADING"); process.exit(2); }, 15000);
import(new URL(process.argv[2], "file://" + process.cwd() + "/").href).then(
  () => { clearTimeout(timer); console.log("LOADED"); process.exit(0); },
  (error) => {
    clearTimeout(timer);
    const tdz = /before initialization|Cannot access/.test(String(error && error.message));
    console.log((tdz ? "TDZ: " : "THREW: ") + String(error && error.message).split("\n")[0]);
    process.exit(tdz ? 1 : 3);
  },
);
"""

#: Where a module builds — and so reads — another module's class while its own module evaluates, and the trap is still open.
#: Each row would be the same defect as the board's outage, in the shape the lazy `get` does not reach: a singleton built by
#: the module itself at its own evaluation. The table stands EMPTY: the last three rows (cloud.js building POOL_STEPS,
#: POOL_CARDS and RESET_CARDS while it itself evaluated) were closed in issue #208 by moving each singleton to the module
#: that owns its class. An empty table is not a blind guard: every module is still booted, and any new ring is red. A row
#: may be added only as the absence said out loud — and the guard is red if a row stops being true (the module loads whole,
#: or the module is gone), so an excuse cannot outlive the defect it names.
RING = {}


def entries():
    """Every module under `static/js/`, as an entry of its own. The folder is the list: no name is picked by hand, and no
    module of the board is left out — a guard that skips modules is the guard that let the board die with every pin green."""
    return sorted(p.relative_to(ROOT).as_posix() for p in (ROOT / "static" / "js").rglob("*.js"))


def verdict(node, probe, entry):
    """What the graph said when it was evaluated: ("LOADED" | "TDZ" | "THREW" | "STILL-LOADING" | "SILENT" | "TIMEOUT", its words)."""
    try:
        done = subprocess.run(node_args(node, probe, entry), capture_output=True, text=True, timeout=120)
    except subprocess.TimeoutExpired:
        return "TIMEOUT", "node молчит 120 с и не отвечает"
    said = [line for line in (done.stdout or "").strip().splitlines() if line.strip()]
    line = said[-1] if said else ""
    for word in ("LOADED", "TDZ:", "THREW:", "STILL-LOADING"):
        if line.startswith(word):
            return word.rstrip(":"), line
    tail = (done.stderr or "").strip().splitlines()
    return "SILENT", (tail[-1] if tail else "no answer")


def main():
    parser = argparse.ArgumentParser(description="Every module of the board must evaluate whole, booted as an entry of its own.")
    parser.add_argument("--only", metavar="MODULE", help="boot this one module (static/js/…) instead of all of them")
    only = parser.parse_args().only
    node = find_node()
    if node is None:
        print("js boot: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0
    boot = entries()
    if not boot:
        # Nothing booted is not everything checked: a moved folder or a broken glob would read as a green board.
        print("js boot FAILED (1):")
        print("  - ни одного модуля под static/js/ — гард ничего не грузил и потому ничего не проверил")
        return 1
    if only:
        if only not in boot:
            parser.error(f"--only: нет такого модуля: {only}")
        boot = [only]
    probe = ROOT / "scripts" / ".probe_js_boot.tmp.mjs"
    probe.write_text(PROBE)
    try:
        # One node per module, a few of them at a time: 200-odd processes one by one is the slowest thing in the circle,
        # and a module that hangs costs its own 15 s, not the sweep's.
        with ThreadPoolExecutor(max_workers=min(12, max(4, (os.cpu_count() or 4) * 2))) as pool:
            answers = dict(zip(boot, pool.map(lambda entry: verdict(node, probe, "./" + entry), boot)))
    finally:
        probe.unlink(missing_ok=True)

    stale, unknown = [], []
    rang, loaded = [], 0
    for entry in boot:
        said, words = answers[entry]
        reason = RING.get(entry)
        if reason and said == "TDZ":
            rang.append(f"{entry} — {words} — кольцо не закрыто: {reason}")
        elif reason:
            stale.append(f"{entry} — догрузился, а в списке кольца стоит: строку нужно снять")
        elif said != "LOADED":
            unknown.append(f"{entry} — {words}")
        else:
            loaded += 1
    judged = len(rang) + len(stale) + len(unknown) + loaded
    if not only and judged != len(entries()):
        print(f"js boot FAILED: проверено {judged} модулей из {len(entries())} — обход неполный")
        return 1
    missing = sorted(row for row in RING if not (ROOT / row).is_file())
    for row in missing:
        stale.append(f"{row} — в списке кольца стоит модуль, которого нет в дереве")

    for line in rang:
        print(f"  RING {line}")
    for line in stale:
        print(f"  RED  {line} (кольцо закрылось — список врёт)")
    for line in unknown:
        print(f"  RED  {line}")
    red = len(stale) + len(unknown)
    print(f"\njs boot: записей {len(boot)}, догрузились {loaded}, названных колец {len(rang)}, красного {red}")
    if red == 0 and only:
        print(f"js boot OK: собран только {only}, остальные модули не проверены")
        return 0
    if red == 0:
        if rang:
            print("js boot OK: граф каждого модуля, кроме колец из списка выше, собирается целиком — "
                  "ни одна привязка не прочитана до её модуля")
        else:
            print("js boot OK: граф каждого модуля собирается целиком — ни одна привязка не прочитана до её модуля")
        return 0
    print("js boot FAILED:")
    if stale:
        print(f"  - список кольца врёт в {len(stale)} местах (см. RED выше)")
    if unknown:
        print(f"  - {len(unknown)} модулей читают привязку до её модуля (см. RED выше)")
    return 1


if __name__ == "__main__":
    sys.exit(main())
