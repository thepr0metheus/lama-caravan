#!/usr/bin/env python3
"""A snapshot's answer bigger than the pipe's buffer arrives whole (issue #190).

The live case: test_js_llama_edit.py — 333 pins, a 68 KB answer. Through a file it parsed; through
the pipe it came back cut at ~64 KB («Unterminated string»), because console.log queues the write
and process.exit(0) does not wait for it. The boundary is the pipe's buffer: a snapshot green today
goes red the day its pins grow past it, and the face of the failure is random.

This pins the shared writer (emit in scripts/_js_pins.py) on a big answer with the pipe FORCED full:
the reader waits for the first bytes and then a little more, so the writer meets EAGAIN for sure —
not by luck. Without the retry the rest of the answer is dropped; without the chunks the one big
write is cut; a cut buffer is a cut answer. Each of those turns this red.

The value is a parameter of the writer, not a second way: the { out, rev } shape, a conditional,
and { pass: ... } all write through the same emit.

Run: python3 scripts/test_js_emit.py
"""
import json
import os
import select
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

#: The pipe buffer the answer used to be cut at (the live case: 68 KB of pins, cut at ~64 KB).
PIPE_LIMIT = 65536

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def run_probe(node, name, probe, hold=False):
    """node on the probe; with `hold`, the reader waits before reading so the pipe fills for sure."""
    path = ROOT / "scripts" / f".probe_{name}.tmp.mjs"
    path.write_text(probe, encoding="utf-8")
    try:
        env = {**os.environ, "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        if not hold:
            done = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path),
                                  capture_output=True, env=env, cwd=ROOT, timeout=120)
            return done.returncode, done.stdout, done.stderr
        proc = subprocess.Popen(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path),
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, cwd=ROOT)
        # The first bytes mean node is up and writing; 0.5 s more and the 64 KB buffer is full for
        # sure — the writer is at EAGAIN while the reader waits. No wall-clock luck about startup.
        select.select([proc.stdout], [], [], 60)
        time.sleep(0.5)
        out, err = proc.communicate(timeout=120)
        return proc.returncode, out, err
    finally:
        path.unlink(missing_ok=True)


def main():
    node = find_node()
    if node is None:
        print("js emit: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0

    # The big case: 333 pins as in the live one, values long enough that the answer is past the buffer.
    big = {f"pin_{i:03d}": f"значение {i} " + "x" * 240 for i in range(333)}
    probe = ("const out = {};\n"
             "for (let i = 0; i < 333; i++) out[`pin_${String(i).padStart(3, '0')}`] = `значение ${i} ` + 'x'.repeat(240);\n"
             "const rev = out;\n" + emit("{ out, rev }"))
    code, out, err = run_probe(node, "js_emit_big", probe, hold=True)
    check(code == 0, f"большой ответ: node вышел с кодом 0 (получен {code}){'' if code == 0 else ': ' + err.decode(errors='replace')[:300]}")
    check(len(out) > PIPE_LIMIT, f"большой ответ больше буфера трубы: {len(out)} байт > {PIPE_LIMIT}")
    try:
        got = json.loads(out.strip().splitlines()[-1])
        check(got == {"out": big, "rev": big},
              f"большой ответ доехал через трубу целиком и распарсился: {len(out)} байт, 333 пина, ни один не потерян")
    except (json.JSONDecodeError, IndexError) as e:
        check(False, f"большой ответ распарсился целиком (получено {len(out)} байт): {e}")

    # The value is a parameter: the conditional shape (test_js_river) writes the same way.
    code, out, err = run_probe(node, "js_emit_cond", "const out = {};\n" + emit("out.v === undefined ? null : out.v"))
    check(code == 0 and json.loads(out.strip().splitlines()[-1]) is None,
          "условное значение: undefined записан как null тем же способом")
    code, out, err = run_probe(node, "js_emit_cond_set", "const out = { v: 42 };\n" + emit("out.v === undefined ? null : out.v"))
    check(code == 0 and json.loads(out.strip().splitlines()[-1]) == 42,
          "условное значение: заданное значение записано как есть")

    # The { pass: ... } shape (test_js_assembly and its twins).
    code, out, err = run_probe(node, "js_emit_pass", "const pass = [1, 2, 3];\n" + emit("{ pass: pass.length }"))
    check(code == 0 and json.loads(out.strip().splitlines()[-1]) == {"pass": 3},
          "форма { pass: pass.length } записана тем же способом")

    print()
    if _fail:
        print(f"js emit FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg.splitlines()[0])
        return 1
    print("js emit OK: ответ больше 64 КБ доезжает через трубу целиком, значение — параметр записи")
    return 0


if __name__ == "__main__":
    sys.exit(main())