#!/usr/bin/env python3
"""The two release builds of the `rust` job at the same time (issue #759): the step of .gitlab-ci.yml itself, run in a shell the way the
runner runs it, with a stand-in for cargo.

One command after another cannot lose a failure: the first that fails ends the job. Two at a time can — the one in the background ends
unseen, or the job ends and leaves it running — and their lines can come out mixed. So here each of the two fails in turn.

Run: python3 scripts/test_ci_release_builds.py
"""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _ci_file import CiFile  # noqa: E402
from test_ci_memory_peak import RUNNER  # noqa: E402

#: It says which build it is, waits until the other one has begun, works a while, says its last words and ends as it was told to: `FAILS`
#: names the builds that fail. What it saw is left in the folder `SEEN`.
CARGO = """#!/bin/bash
case "$*" in *"-p scout"*) me=scout other=programs ;; *) me=programs other=scout ;; esac
echo "$*" > "$SEEN/$me.asked"
echo "${CARGO_TARGET_DIR:-}" > "$SEEN/$me.target"
touch "$SEEN/$me.begun"
echo "$me: compiling" >&2
for _ in $(seq 400); do [ -e "$SEEN/$other.begun" ] && touch "$SEEN/$me.met" && break; sleep 0.05; done
case " $SLOW " in *" $me "*) sleep 0.6 ;; esac
echo "$me: compiled"
touch "$SEEN/$me.ended"
case " $FAILS " in *" $me "*) echo "$me: error: no such thing" >&2; exit 101 ;; esac
exit 0
"""


class ReleaseBuildsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        steps = CiFile().outline("rust").items[("script",)]
        cls.steps = [step for step in steps if "cargo build" in step]

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="release-builds-")
        self.addCleanup(folder.cleanup)
        self.base = Path(folder.name)
        for name in ("bin", "seen", "tree/rust"):
            (self.base / name).mkdir(parents=True)
        (self.base / "bin" / "cargo").write_text(CARGO)
        (self.base / "bin" / "cargo").chmod(0o755)

    def run_step(self, fails="", slow=""):
        """(the exit code, the lines of the log) of the step, the builds named in `fails` failing and those in `slow` ending last."""
        env = {**os.environ, "JOB": self.steps[0] + "\necho the next step", "PATH": f"{self.base}/bin{os.pathsep}{os.environ['PATH']}",
               "SEEN": str(self.base / "seen"), "FAILS": fails, "SLOW": slow}
        done = subprocess.run(["bash", "-c", RUNNER], cwd=self.base / "tree" / "rust", env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              text=True, timeout=60)
        return done.returncode, done.stdout.splitlines()

    def seen(self, name):
        path = self.base / "seen" / name
        return path.read_text().strip() if path.exists() else None

    def test_one_step_builds_all_three_programs(self):
        self.assertEqual(len(self.steps), 1, self.steps)
        self.run_step()
        self.assertEqual(self.seen("programs.asked"), "build --locked --release -p proxy -p admin")
        self.assertEqual(self.seen("scout.asked"), "build --locked --release --target x86_64-unknown-linux-musl -p scout")

    def test_they_run_at_the_same_time_in_folders_of_their_own(self):
        code, lines = self.run_step()
        self.assertEqual((code, lines[-1]), (0, "the next step"))
        self.assertIsNotNone(self.seen("programs.met"), "the scout's build had not begun")
        self.assertIsNotNone(self.seen("scout.met"), "the build of the controller and the proxy had not begun")
        # One folder for both, and cargo makes the second wait for the first: «Blocking waiting for file lock on build directory».
        self.assertEqual((self.seen("programs.target"), self.seen("scout.target")), ("", "target/scout"))

    def test_the_lines_of_the_two_do_not_mix(self):
        for slow in ("programs", "scout"):
            with self.subTest(slow=slow):
                _, lines = self.run_step(slow=slow)
                self.assertEqual(lines, ["programs: compiling", "programs: compiled", "scout: compiling", "scout: compiled", "the next step"])

    def test_either_one_that_fails_fails_the_job_once_both_have_ended(self):
        for fails, slow in (("programs", "scout"), ("scout", "programs"), ("programs", "programs"), ("scout", "scout"), ("programs scout", "scout")):
            with self.subTest(fails=fails, slow=slow):
                for path in (self.base / "seen").iterdir():
                    path.unlink()
                code, lines = self.run_step(fails, slow)
                self.assertNotEqual(code, 0)
                self.assertNotIn("the next step", lines)
                self.assertIsNotNone(self.seen("programs.ended"), "the build of the controller and the proxy was left running")
                self.assertIsNotNone(self.seen("scout.ended"), "the scout's build was left running")
                for name in fails.split():
                    self.assertIn(f"{name}: error: no such thing", lines)

    def test_nothing_is_written_into_the_tree(self):
        """A file git does not know beside the sources, and `ci_rust_cache.py record` keeps no record: the next job builds everything again."""
        self.run_step()
        self.assertEqual([path.name for path in (self.base / "tree").rglob("*")], ["rust"])


if __name__ == "__main__":
    unittest.main()
