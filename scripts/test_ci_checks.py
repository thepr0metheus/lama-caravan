#!/usr/bin/env python3
"""scripts/ci_checks.py, the step of the `checks` job that runs the guards and the tests, seen on a made-up tree (issue #759).

Run one after another, no script could be lost: a loop has no way to. Run beside each other they are held here: each runs once, a failed
one fails the run and is told whole, the lines stand in the order of the names, and the two long ones have the machine to themselves.

Run: python3 scripts/test_ci_checks.py
"""
import contextlib
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest
from concurrent.futures import wait
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ci_checks import Checks, Ended  # noqa: E402
from test_rust_alone import until  # noqa: E402
from test_whole_stories import PATIENCE, pool_that_says  # noqa: E402

#: What every made-up script does first: it says that it runs.
BEGINS = '''import os, sys, time
from pathlib import Path
with open(Path(__file__).resolve().parent.parent / "ran", "a") as ran:
    ran.write(Path(__file__).name + "\\n")
'''


class MadeUpTree:
    """A tree with scripts of its own: name -> what the script does after it said that it runs."""

    def __init__(self, folder, scripts):
        self.root = Path(folder)
        (self.root / "scripts").mkdir()
        (self.root / "ran").touch()
        for name, does in scripts.items():
            (self.root / "scripts" / name).write_text(BEGINS + does)

    def ran(self):
        """The scripts that ran."""
        return (self.root / "ran").read_text().split()


class ChecksTest(unittest.TestCase):
    """The program as CI starts it, over a made-up tree: what it runs, what it says, how it ends."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="ci-checks-")
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def told(self, scripts):
        """A run of the program over `scripts`, as CI starts it: (the tree, the exit code, the lines of its log)."""
        tree = MadeUpTree(self.folder, scripts)
        run = subprocess.run([sys.executable, HERE / "ci_checks.py", "--root", tree.root], capture_output=True, text=True, timeout=60)
        self.assertEqual(run.stderr, "")
        return tree, run.returncode, run.stdout.splitlines()

    def test_each_script_runs_once_and_its_line_stands_in_the_order_of_the_names(self):
        # The first ends last, so an order of ends would be seen.
        waits = {"check_a.py": 0.4, "check_b.py": 0.0, "check_c.py": 0.2, "test_a.py": 0.1, "test_b.py": 0.0, "test_c.py": 0.0}
        tree, code, lines = self.told({name: f"print('first')\nprint('{name} measured 7')\ntime.sleep({wait})\n"
                                       for name, wait in reversed(waits.items())})
        self.assertEqual(code, 0)
        self.assertEqual([line for line in lines if line.startswith(("ok ", "FAIL"))],
                         [f"ok   scripts/{name}: {name} measured 7" for name in waits])
        self.assertEqual(sorted(tree.ran()), sorted(waits))

    def test_a_failed_script_is_told_whole_and_the_run_goes_on_and_fails(self):
        tree, code, lines = self.told({
            "check_a.py": "print('one')\nprint('two', file=sys.stderr, flush=True)\nprint('three')\nsys.exit(1)\n",
            "check_b.py": "print('fine')\n",
            "test_c.py": "raise ValueError('no such thing')\n",
            "test_d.py": "print('fine too')\n"})
        self.assertEqual(code, 1)
        first = lines.index("FAIL scripts/check_a.py")
        self.assertEqual(sorted(lines[first + 1:first + 4]), ["one", "three", "two"])
        self.assertEqual(lines[first + 4], "ok   scripts/check_b.py: fine")
        second = lines.index("FAIL scripts/test_c.py")
        self.assertEqual(lines[second + 1], "Traceback (most recent call last):")
        self.assertIn("ValueError: no such thing", lines[second:])
        self.assertIn("ok   scripts/test_d.py: fine too", lines)
        self.assertEqual(len(tree.ran()), 4)

    def test_a_script_the_machine_killed_has_failed(self):
        _, code, lines = self.told({"check_a.py": "print('ok so far', flush=True)\nos.kill(os.getpid(), 9)\n"})
        self.assertEqual(code, 1)
        self.assertEqual(lines[lines.index("FAIL scripts/check_a.py") + 1], "ok so far")

    def test_the_long_ones_fail_the_run_too(self):
        for name in Checks.ALONE:
            with self.subTest(name=name), tempfile.TemporaryDirectory(prefix="ci-checks-") as self.folder:
                _, code, lines = self.told({Path(name).name: "print('its word')\nsys.exit(1)\n", "check_a.py": ""})
                self.assertEqual(code, 1)
                self.assertEqual(lines[lines.index(f"FAIL {name}") + 1], "its word")

    def test_the_last_line_says_where_the_minutes_went(self):
        _, _, lines = self.told({name: "" for name in ("check_a.py", "test_a.py", *(Path(name).name for name in Checks.ALONE))})
        self.assertRegex(lines[-1], rf"^took: 2 short scripts \d+ s, 4 at a time, {Checks.ALONE[0]} \d+ s, {Checks.ALONE[1]} \d+ s$")

    def test_the_scripts_that_need_the_programs_are_named_and_not_run(self):
        reads = "os.environ.get('CARAVAN_RUST_REQUIRED')\n"
        tree, code, lines = self.told({"check_boot.py": reads, "test_rust.py": reads, "check_a.py": "", "check_mr_report.py": "sys.exit(1)\n"})
        self.assertEqual(code, 0)
        self.assertEqual(tree.ran(), ["check_a.py"])
        self.assertIn("not here: 2 scripts need the Rust programs and run in the rust-* jobs: scripts/check_boot.py scripts/test_rust.py", lines)
        self.assertTrue(lines[0].startswith("mr-report: scripts/check_mr_report.py reads MR inputs there"), lines[0])

    def told_by_a_copy(self, **modules):
        """A run of a copy of the program in a tree of its own, where one script fails: (the exit code, the log). `modules` stand there in place
        of the tree's: the program and the script it asks are copied, and nothing else is."""
        tree = MadeUpTree(self.folder, {"check_a.py": "sys.exit(1)\n"})
        for name in ("ci_checks.py", "check_ci_program_scripts.py"):
            shutil.copy(HERE / name, tree.root / "scripts" / name)
        for name, text in modules.items():
            (tree.root / "scripts" / f"{name}.py").write_text(text)
        run = subprocess.run([sys.executable, tree.root / "scripts" / "ci_checks.py"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)
        return run.returncode, run.stdout.splitlines()

    def test_a_module_that_ends_its_process_with_0_is_no_pass(self):
        """scripts/check_ci_merge.py pins the text of this program and not of the files it asks. One of them taken into this process could end it
        with 0 — «no such file here, nothing to check» — and the job would pass with no script run. Asked as a process, it ends without a word."""
        code, lines = self.told_by_a_copy(_ci_file="import sys\nsys.exit(0)\n")
        self.assertEqual(lines, ["FAIL scripts/check_ci_program_scripts.py --list", "It said nothing."])
        self.assertEqual(code, 1)

    def test_a_list_that_cannot_be_asked_fails_the_run(self):
        """Without it the scripts that need the programs would run here and pass with nothing checked (#370)."""
        code, lines = self.told_by_a_copy(_ci_file="raise ValueError('no such job')\n")
        self.assertIn("FAIL scripts/check_ci_program_scripts.py --list", lines)
        self.assertIn("ValueError: no such job", lines)
        self.assertEqual(code, 1)

    def test_words_that_name_no_script_are_no_list(self):
        """The same early end with a word on the way out: the word was taken for a list, and the scripts that need the programs ran here."""
        code, lines = self.told_by_a_copy(_ci_file="import sys\nprint('no such file here, nothing to check')\nsys.exit(0)\n")
        self.assertEqual(lines[:2], ["FAIL scripts/check_ci_program_scripts.py --list", "no such file here, nothing to check"])
        self.assertEqual(code, 1)

    def test_a_script_named_in_a_warning_stays_in_the_run(self):
        """The list is what the process prints. A warning beside it that says «scripts/check_a.py» took that script out of the run, unseen."""
        warns = "import warnings\nwarnings.warn('an old way of reading in scripts/check_a.py', FutureWarning)\n"
        _, lines = self.told_by_a_copy(_ci_file=warns + (HERE / "_ci_file.py").read_text())
        self.assertIn("FAIL scripts/check_a.py", lines)

    def test_a_list_that_never_comes_fails_the_run(self):
        """It is asked before the first line of the log: one that hangs would leave the log empty till the job's own limit."""
        tree = MadeUpTree(self.folder, {"check_a.py": "", "check_ci_program_scripts.py": "time.sleep(10)\n"})
        with (mock.patch("ci_checks.HERE", tree.root / "scripts"), mock.patch.object(Checks, "ANSWERS_IN", 0.5),
              self.assertRaisesRegex(SystemExit, r"^FAIL scripts/check_ci_program_scripts\.py --list\nNo answer in 0\.5 s\.$")):
            Checks(tree.root)

    def test_the_long_ones_are_scripts_of_this_tree(self):
        """Renamed there and not here, a long one would run beside three others, and nothing would say so."""
        self.assertEqual([name for name in Checks.ALONE if not (HERE.parent / name).is_file()], [])

    def test_a_tree_with_no_script_to_run_is_no_pass(self):
        _, code, lines = self.told({})
        self.assertEqual(code, 1)
        self.assertIn("FAIL no scripts/check_*.py and no scripts/test_*.py to run", lines)


class Calls(Checks):
    """The program over scripts that are calls of `does`. They wait for each other and not for a clock: a script that lived 0.15 s on a loaded
    machine was gone before the Python of the one beside it had started."""

    def __init__(self, scripts, does, say=print):
        self.here, self.does, self.say = sorted(scripts), does, say
        self.lock, self.running = threading.Lock(), set()
        #: The scripts that ran while this one did, by script; and the most that ran at once.
        self.beside, self.most = {}, 0

    def run_one(self, script):
        with self.lock:
            self.running.add(script)
            self.most = max(self.most, len(self.running))
            for one in self.running:
                self.beside.setdefault(one, set()).update(self.running - {one})
        try:
            self.does(script)
        finally:
            with self.lock:
                self.running.remove(script)
        return Ended(True, "", 0.0, 0.0)


class BesideEachOther(unittest.TestCase):
    SHORT = [f"scripts/{kind}_{letter}.py" for kind in ("check", "test") for letter in "abcxyz"]

    def test_four_run_at_once(self):
        four = threading.Barrier(4)
        run = Calls(self.SHORT, lambda script: script in self.SHORT[:4] and four.wait(PATIENCE))  # Fewer at once never meet.
        self.assertEqual([script for script, _ in run.ends()], self.SHORT)

    def test_no_more_than_four_run_at_once(self):
        five = threading.Barrier(5)

        def does(_script):
            with contextlib.suppress(threading.BrokenBarrierError):
                five.wait(0.3)  # Five never meet: the four go on once they have waited for a fifth.

        run = Calls(self.SHORT, does)
        self.assertEqual(len(list(run.ends())), len(self.SHORT))
        self.assertLessEqual(run.most, 4)

    def test_a_long_one_runs_alone_once_every_short_one_has_ended(self):
        # The last of the short ones stands behind the long ones in the order of the names. It holds until a long one's turn has come, and
        # that one is made to wait for it (`wait`) or has begun beside it.
        last, last_began, turn = self.SHORT[-1], threading.Event(), threading.Event()

        def does(script):
            if script == last:
                last_began.set()
                turn.wait(PATIENCE)
            elif script in Checks.ALONE:
                last_began.wait(PATIENCE)
                turn.set()

        def waits(scripts, timeout):
            self.assertEqual(len(scripts), len(self.SHORT), "it waits for some of the short ones only")
            turn.set()
            return wait(scripts, timeout)

        run = Calls([*self.SHORT, *Checks.ALONE], does)
        with mock.patch("ci_checks.wait", waits):
            self.assertEqual([script for script, _ in run.ends()], sorted([*self.SHORT, *Checks.ALONE]))
        self.assertEqual({script: run.beside[script] for script in Checks.ALONE}, {script: set() for script in Checks.ALONE})

    def test_a_short_one_that_hangs_while_a_long_one_waits_is_named(self):
        """The log stops at the line before the long one's, and the one that hangs may stand far behind it in the order of the names."""
        last, said, named_twice = self.SHORT[-1], [], threading.Event()

        def say(words):
            said.append(words)
            if said.count(f"still running: {last}") == 2:  # Named, and still waited for.
                named_twice.set()

        run = Calls([*self.SHORT, *Checks.ALONE], lambda script: script == last and named_twice.wait(PATIENCE), say)
        with mock.patch.object(Checks, "SILENT", 0.1):
            self.assertEqual(len(list(run.ends())), len(self.SHORT) + 2)
        self.assertTrue(named_twice.is_set(), said)
        self.assertEqual([run.beside[script] for script in Checks.ALONE], [set(), set()])

    def test_a_run_given_up_starts_no_more_scripts(self):
        began, given_up = set(), threading.Event()

        def does(script):
            began.add(script)
            if script != self.SHORT[0]:
                given_up.wait(PATIENCE)

        with mock.patch("ci_checks.ThreadPoolExecutor", pool_that_says(given_up)):
            ends = Calls(self.SHORT, does).ends()
            next(ends)  # The first has ended: four run, and seven stand in the queue.
            self.assertTrue(until(lambda: len(began) == 5, PATIENCE))
            with self.assertRaises(KeyboardInterrupt):
                ends.throw(KeyboardInterrupt)
        self.assertEqual(began, set(self.SHORT[:5]))


if __name__ == "__main__":
    unittest.main()
