#!/usr/bin/env python3
"""The guards and the tests of scripts/, as the `checks` job of .gitlab-ci.yml runs them: the short ones four at a time, the two long
ones alone (issue #759).

One after another the short ones, about 385, took over 200 s of the job. Each is a process of its own that reads the tree and writes into a
folder of its own, so they run beside each other. The two long ones start four processes at a time themselves and get the machine to
themselves, one after the other: eight at a time would take the cores of the `rust` job on the same machine.

A passing script prints one line — its name and its own last line, so the log says what it measured and not only that it passed (a guard
that could not measure says so there, #363) — a failing one prints its output, and the job fails at the end, so one run shows every red
script and not only the first. The lines stand in the order of the names, whichever script ended first, so the log's own times no longer
say how long a script takes: the last line says where the minutes went.

The scripts that start the Rust programs are left out here (#370): the image of the job has none, and they would pass with nothing checked —
«boot smoke: SKIPPED» read «ok» in every green pipeline. They run in the jobs that have the programs, with CARAVAN_RUST_REQUIRED="1";
scripts/check_ci_program_scripts.py finds them and holds them to those jobs.

This file is the job's step, so it is held as a step is: scripts/check_ci_merge.py knows its text whole, and scripts/test_ci_checks.py what
it does.

Run: python3 scripts/ci_checks.py
"""
import argparse
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor, wait
from pathlib import Path
from typing import NamedTuple

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


class Ended(NamedTuple):
    """How a script ended: whether it passed, what it printed, and when it began and ended, seconds of one clock."""

    passed: bool
    output: str
    began: float
    ended: float


class Checks:
    """Every script of the job, run once each."""

    #: What the job runs, said here and not taken from a file whose text nobody pins.
    GLOBS = ("check_*.py", "test_*.py")
    #: Says which of them need the Rust programs. It is asked as a process of its own, and nothing of the tree is taken into this one: a module
    #: that ends its process would end the job too, with 0 and no script run.
    ASKS = "check_ci_program_scripts.py"
    #: Seconds it has to answer in; it takes one or two. One that hangs would leave the log empty till the job's own limit, half an hour.
    ANSWERS_IN = 60
    #: Reads the notes of the merge request: the `mr-report` job runs it.
    OF_THE_REPORT = "scripts/check_mr_report.py"
    ALONE = ("scripts/test_guards_fail.py", "scripts/test_public_copy_guards.py")
    AT_ONCE = 4
    #: A long one waits for the short ones, and the lines of those behind it in the order of the names are not in the log yet: one that hangs
    #: would leave the log silent and unnamed. Every so many seconds it says which still run.
    SILENT = 60

    def __init__(self, root):
        self.root = root
        self.elsewhere = self.asked()
        found = [path.relative_to(root).as_posix() for glob in self.GLOBS for path in sorted((root / "scripts").glob(glob))]
        self.here = [script for script in found if script != self.OF_THE_REPORT and script not in self.elsewhere]

    def asked(self):
        """The scripts that need the Rust programs. No answer is a failure: they would run here and pass with nothing checked. A tree with none of
        them is answered with an empty line, so silence is a process that ended before it had an answer, whatever its code; so are words that name
        no file. Its warnings are no part of the answer: a script that one of them names would leave the run unseen."""
        try:
            said = subprocess.run([sys.executable, HERE / self.ASKS, "--list", "--root", self.root], stdin=subprocess.DEVNULL,
                                  capture_output=True, encoding="utf-8", errors="replace", timeout=self.ANSWERS_IN)
        except subprocess.TimeoutExpired:
            raise SystemExit(f"FAIL scripts/{self.ASKS} --list\nNo answer in {self.ANSWERS_IN} s.") from None
        named = said.stdout.split()
        if said.returncode or not said.stdout or not all((self.root / script).is_file() for script in named):
            raise SystemExit(f"FAIL scripts/{self.ASKS} --list\n{said.stdout + said.stderr or 'It said nothing.'}")
        return named

    def run_one(self, script):
        began = time.monotonic()
        run = subprocess.run([sys.executable, script], cwd=self.root, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
        return Ended(run.returncode == 0, run.stdout.rstrip("\n"), began, time.monotonic())

    def ends(self):
        """(script, how it ended), in the order of the names. A long one starts when its turn comes and every short one has ended."""
        with ThreadPoolExecutor(max_workers=self.AT_ONCE) as pool:
            short = {script: pool.submit(self.run_one, script) for script in self.here if script not in self.ALONE}
            try:
                for script in self.here:
                    if script in short:
                        yield script, short[script].result()
                    else:
                        while wait(short.values(), self.SILENT).not_done:
                            self.say(f"still running: {', '.join(name for name, end in short.items() if end.running())}")
                        yield script, self.run_one(script)
            finally:
                pool.shutdown(cancel_futures=True)  # A run given up by ^C ends with the scripts that run: the ones in the queue do not start.

    def run(self):
        """Every script told; whether all of them passed."""
        self.say(f"mr-report: {self.OF_THE_REPORT} reads MR inputs there; scripts/test_mr_report_check.py exercises it here")
        ended = {}
        for script, end in self.ends():
            ended[script] = end
            if end.passed:
                self.say(f"ok   {script}: {end.output.rpartition(chr(10))[2]}")
            else:
                self.say(f"FAIL {script}\n{end.output}")
        self.say(f"not here: {len(self.elsewhere)} scripts need the Rust programs and run in the rust-* jobs: {' '.join(self.elsewhere)}")
        if not ended:
            self.say("FAIL no scripts/check_*.py and no scripts/test_*.py to run")
            return False
        self.say(f"took: {', '.join(self.times(ended))}")
        return all(end.passed for end in ended.values())

    def times(self, ended):
        """How long the short ones took together, and each long one, in words."""
        short = [end for script, end in ended.items() if script not in self.ALONE]
        if short:
            yield f"{len(short)} short scripts {max(end.ended for end in short) - min(end.began for end in short):.0f} s, {self.AT_ONCE} at a time"
        for script in self.ALONE:
            if script in ended:
                yield f"{script} {ended[script].ended - ended[script].began:.0f} s"

    @staticmethod
    def say(words):
        print(words, flush=True)


def main():
    parser = argparse.ArgumentParser(description="The guards and the tests of the `checks` job.")
    parser.add_argument("--root", type=Path, default=ROOT, help="the tree whose scripts run (scripts/test_ci_checks.py)")
    return 0 if Checks(parser.parse_args().root.resolve()).run() else 1


if __name__ == "__main__":
    sys.exit(main())
