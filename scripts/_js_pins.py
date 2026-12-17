"""Runs a JS snapshot: pins evaluated in node against the real module, twice.

A pin is (id, setup, expression, expected JSON, message). The probe runs every
pin once in order and once in reverse: a pin whose value depends on the pins
before it is a pin that tests the order, not the module, and fails as such.
The loader (_js_harness.mjs) serves the modules named in `stubs` as stubs.

The module stays functions, not a class: it holds rules without state — how a
probe is run and how its answer is written — and a class would only wrap them.
"""
import json
import os
import subprocess
from pathlib import Path

from _node import find_node, node_search_paths, probe_args

ROOT = Path(__file__).resolve().parent.parent


def emit(value):
    """The JS tail that writes a snapshot's answer: JSON.stringify(`value`), by hand, then process.exit(0).

    `value` is the JS expression of the answer — `{ out, rev }`, `out`, `{ pass: pass.length }`,
    a conditional — the writing does not change with it. Every snapshot writes its answer through
    this one place (issue #190): `console.log` plus `process.exit(0)` does not wait for the pending
    write, and one write(2) of 68 KB to a non-blocking pipe answers EAGAIN — a big set of pins then
    comes back as half a JSON line, and the reader blames the module under test. So the answer is
    written in chunks that fit the pipe, retried while the pipe is full; only then is the exit safe.
    """
    return ("\n{ const fs = await import(\"node:fs\"); const s = Buffer.from(JSON.stringify(" + value + ") + \"\\n\");"
            " let off = 0; while (off < s.length) {"
            " try { off += fs.writeSync(1, s, off, Math.min(0x4000, s.length - off)); }"
            " catch (e) { if (e.code !== \"EAGAIN\") throw e; } } } process.exit(0);\n")


#: The two-pass answer of `run` below: the same writing, applied to the { out, rev } shape.
_EMIT = emit("{ out, rev }")


def run(label, tmp_name, preamble, pins, stubs=""):
    node = find_node()
    if not node:
        print(f"{label}: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(items, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.stack || e) }}; }}"
                for pid, setup, expr, _exp, _msg in items]

    probe = (preamble + "\nconst out = {};\n" + "\n".join(blocks(pins, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(pins)), "rev")) + _EMIT)
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / tmp_name
    path.write_text(probe, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": stubs,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        done = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=180)
    finally:
        path.unlink(missing_ok=True)
    if done.returncode != 0:
        print(done.stdout)
        print(done.stderr)
        print(f"{label} FAILED: node вышел с кодом {done.returncode}")
        return 1
    both = json.loads(done.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    failed = []
    for pid, _s, _e, expected, msg in pins:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        ok = have == want
        print(f"  {'ok  ' if ok else 'FAIL'} {msg}")
        if not ok:
            print(f"        ожидалось {json.dumps(want, ensure_ascii=False)[:400]}")
            print(f"        получено  {json.dumps(have, ensure_ascii=False)[:400]}")
            failed.append(msg)
        if have != rev.get(pid, "\0missing"):
            failed.append(f"пин {pid} зависит от порядка")
            print(f"  FAIL пин {pid} зависит от порядка: в обратном порядке {json.dumps(rev.get(pid), ensure_ascii=False)[:300]}")
    print()
    if failed:
        print(f"{label} FAILED ({len(failed)}):")
        for msg in failed:
            print("  - " + msg.splitlines()[0])
        return 1
    print(f"{label} OK: настоящий модуль в node, {len(pins)} пинов значениями")
    return 0
