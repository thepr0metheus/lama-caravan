#!/usr/bin/env python3
"""Two runs of one page test at once: the second waits for the first, and neither loses its probe (issue #772).

A page test writes its probe into scripts/ under one name and removes it at the end. Two runs of one test begun together shared the file: 10 of 28 runs of
test_js_engine_id_grid.py in pairs ended with «Cannot find module …». scripts/_node.py `OneRun` lets one run of a script go at a time.

Here a made-up test, as small as one can be, holds its probe until it is told to go on, so nothing hangs on how fast the computer is.

Run: python3 scripts/test_node_one_run.py
"""
import subprocess
import sys
import tempfile
import time
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
#: Asks for node, writes its probe, says so, and once it is let go on reads the probe back and removes it. «shared» — as it was before: nothing is held.
TEST = """import sys, time
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import _node
if "shared" in sys.argv: _node.RUN.take = lambda: None
_node.find_node()
probe, go = Path(__file__).with_name(".probe_made_up.tmp.mjs"), Path(__file__).with_name("go")
probe.write_text("the pins")
print("written", flush=True)
while not go.exists(): time.sleep(.01)
time.sleep(.2 if "late" in sys.argv else 0)
probe.read_text()
probe.unlink()
"""


class Runs:
    """The runs of the made-up test in one copy of the tree."""

    def __init__(self):
        self.folder = tempfile.TemporaryDirectory(prefix="caravan-one-run-")
        self.test = Path(self.folder.name) / "test_made_up.py"
        self.test.write_text(TEST, encoding="utf-8")

    def start(self, *words):
        return subprocess.Popen([sys.executable, str(self.test), str(SCRIPTS), *words], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def written(self):
        """A run that has its probe in the folder, and waits to be let go on."""
        run = self.start()
        assert run.stdout.readline() == "written\n", run.stderr.read()
        return run

    def let_go(self):
        self.test.with_name("go").touch()

    @staticmethod
    def ended(run):
        """How the run ended: its code, and the last of what it said of an error."""
        said = run.communicate(timeout=60)[1].strip().splitlines()
        return run.returncode, said[-1] if said else ""


class Checks:
    def __init__(self):
        self.failed = 0

    def check(self, what, got, want):
        self.failed += got != want
        print(f"  {'ok  ' if got == want else 'FAIL'} {what}" + ("" if got == want else f"\n        got {got!r}, expected {want!r}"))

    def waits(self):
        """The second run writes nothing while the first one has its probe, and both end well."""
        runs = Runs()
        first, second = runs.written(), runs.start()
        time.sleep(.6)
        self.check("two runs of one test: the second waits while the first has its probe", [first.poll(), second.poll()], [None, None])
        runs.let_go()
        self.check("… and both end well", [runs.ended(first), (second.stdout.readline(), *runs.ended(second))], [(0, ""), ("written\n", 0, "")])

    def shared(self):
        """What the check above is worth: with nothing held one run takes the probe of the other."""
        runs = Runs()
        both = [runs.start("shared"), runs.start("shared", "late")]
        for run in both:
            run.stdout.readline()
        runs.let_go()
        ends = [runs.ended(run) for run in both]
        self.check("negative: with nothing held the later one loses its probe", [ends[0], ends[1][0], "FileNotFoundError" in ends[1][1]], [(0, ""), 1, True])

    def killed(self):
        """A run that was killed holds nothing any more."""
        runs = Runs()
        first = runs.written()
        first.kill()
        first.wait()
        runs.let_go()
        self.check("the run before was killed: the next one goes at once", runs.ended(runs.start()), (0, ""))

    def apart(self):
        """A copy of the tree is another test: it waits for nobody."""
        here, there = Runs(), Runs()
        first = here.written()
        there.let_go()
        self.check("a run in a copy of the tree ends while the one here goes on", [there.ended(there.start()), first.poll()], [(0, ""), None])
        here.let_go()
        self.check("… and the one here ends well", here.ended(first), (0, ""))


def main():
    checks = Checks()
    for one in (checks.waits, checks.shared, checks.killed, checks.apart):
        one()
    print(f"one run FAILED ({checks.failed})" if checks.failed else "one run OK: two runs of one page test go one after the other")
    return 1 if checks.failed else 0


if __name__ == "__main__":
    sys.exit(main())
