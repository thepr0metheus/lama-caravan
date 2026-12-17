#!/usr/bin/env python3
"""A JS snapshot's answer is written in one place: emit() in scripts/_js_pins.py.

The defect (issue #190): the answer printed with console.log of JSON.stringify, then process.exit(0).
console.log queues the write and the exit does not wait for it; one write(2) of a 68 KB answer to a
non-blocking pipe answers EAGAIN, and the snapshot comes back as half a JSON line with exit code 0 —
the reader blames the module under test. 85 scripts carried a copy of that line; the boundary is the
pipe's buffer, so a snapshot green today goes red the day its pins grow past ~64 KB.

What fails:
- a string in scripts/*.py that prints the answer with console.log of JSON.stringify: the answer is
  written by emit(), which writes it in chunks and retries while the pipe is full, and only then exits;
- a string with a write to fd 1 by writeSync outside _js_pins.py: a second copy of the writing loop,
  the fact living in two places again;
- _js_pins.py whose emit() lost the EAGAIN retry, the 16 KB chunks, or the exit after the write.

The needles are assembled from halves so this guard's own strings do not carry the shapes it forbids.

Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_js_emit.py
"""
import ast
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class JsEmit:
    """Every place in scripts/ that writes a snapshot's answer, and whether it goes through emit()."""

    HOME = "_js_pins.py"
    #: The truncating shape of the answer, in halves (the guard must not carry it whole itself).
    ANSWER = "console.log(" + "JSON.stringify"
    #: The writing loop's own write, in halves: it lives once, in emit().
    LOOP = "writeSync(" + "1"

    def __init__(self, root: Path = ROOT):
        self.root = root

    def problems_in(self, rel: str, tree):
        """Every string of one script that writes the answer the old way, as (line, what is wrong)."""
        bad = {}
        for n in ast.walk(tree):
            if not (isinstance(n, ast.Constant) and isinstance(n.value, str)):
                continue
            if self.ANSWER in n.value:
                bad[n.lineno] = ("ответ снимка напечатан через console.log — его пишет emit (scripts/_js_pins.py): "
                                 "console.log не дожидается записи, и труба режет ответ на ~64 КБ (issue #190)")
            elif rel != f"scripts/{self.HOME}" and self.LOOP in n.value:
                bad.setdefault(n.lineno, "вторая копия записи ответа — запись живёт в одном месте, emit (scripts/_js_pins.py)")
        return sorted(bad.items())

    def home_problems(self):
        """What emit() must keep: the chunks, the retry while the pipe is full, and the exit after the write."""
        sys.path.insert(0, str(self.root / "scripts"))
        spec = importlib.util.spec_from_file_location("_js_pins_under_check", self.root / "scripts" / self.HOME)
        home = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(home)
        tail = home.emit("{ out, rev }")
        bad = []
        for part, why in ((self.LOOP, "запись куска в трубу"), ("0x4000", "куски по 16 КБ"),
                          ("EAGAIN", "повтор, пока труба полна"), ("process.exit(0)", "выход после записи")):
            if part not in tail:
                bad.append(f"scripts/{self.HOME}: emit потерял {why} — ответ снова режется трубой (issue #190)")
        if self.LOOP in tail and "process.exit(0)" in tail and tail.index("process.exit(0)") < tail.index(self.LOOP):
            bad.append(f"scripts/{self.HOME}: выход стоит перед записью — ответ не доедет (issue #190)")
        return bad

    def problems(self):
        bad, writes = self.home_problems(), 0
        for path in sorted((self.root / "scripts").glob("*.py")):
            tree = ast.parse(path.read_text(encoding="utf-8"))
            rel = path.relative_to(self.root).as_posix()
            bad += [f"{rel}:{line}: {what}" for line, what in self.problems_in(rel, tree)]
            writes += sum(isinstance(n, ast.Call) and isinstance(n.func, ast.Name) and n.func.id == "emit"
                          for n in ast.walk(tree))
        return bad, writes


def main():
    bad, writes = JsEmit().problems()
    if bad:
        print("js emit: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"js emit OK: {writes} мест пишут ответ через emit (scripts/_js_pins.py), ответа через console.log нет")
    return 0


if __name__ == "__main__":
    sys.exit(main())