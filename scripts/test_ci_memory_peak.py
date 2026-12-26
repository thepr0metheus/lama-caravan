#!/usr/bin/env python3
"""Every CI job's memory peak line (issue #531), run in a shell the way the runner runs a job's script.

GitLab writes a job's before_script and script into one script and runs it in one shell: errexit and pipefail on, every command
inside one `eval` in a subshell of its own (GitLab Runner 19.6, shells/bash.go, BashWriter.Finish). This test runs the first step of
`default: before_script` of .gitlab-ci.yml so, before a script that passes, one that fails, one that exits by itself, and one that
sets a trap of its own as the `mr-report` job does. In each the line must come out once, after the job's own output, say the peak or
«нет данных», and leave the exit code as it was. Where the file is, in a Linux container, the line says a number, or the words that
the peak reached the container's ceiling; on a machine without the file, «нет данных». The ceiling is what the runner lends the job,
never what the job needs, so a test that reads the memory of its own container accepts both forms (#550).

The line needs that subshell. The runner's older form, `: | eval …`, which FF_USE_LEGACY_BASH_EVAL brings back, runs the commands as
a builtin of a pipeline, and bash 3.2 runs no trap on EXIT there (seen on 2026-12-06): a runner switched to that form may print no
line, and the job log then says nothing, not a wrong number.
"""
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_ci_memory_peak import MemoryPeakLine  # noqa: E402
from _ci_file import CiFile  # noqa: E402

_CEILING_RE = MemoryPeakLine.CEILING.replace("/", "\\/")
#: The line as it must come out: a measured peak, the ceiling reached in words, or no data at all.
LINE = re.compile(
    r"^memory\.peak: (?:"
    r"\d+ байт, \d+ МиБ с файловым кэшем, сколько нужно заданию — неизвестно"
    r"|" + MemoryPeakLine.CEILING_WORDS + r" \(" + _CEILING_RE + r"\), сколько нужно заданию — неизвестно"
    r"|нет данных \(/sys/fs/cgroup/memory\.peak не прочитан\))$",
    re.M,
)
#: How GitLab Runner 19.6 runs a job's commands (shells/bash.go, BashWriter.Finish), with FF_USE_LEGACY_BASH_EVAL off, as it is.
RUNNER = """trap 'exit 1' TERM
case "$(set -o)" in *"pipefail"*) set -o pipefail;; esac; set -o errexit
set +o noclobber
(trap 'exit 1' TERM; eval "$JOB") < /dev/null
exit 0
"""


class MemoryPeakLineTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.step = MemoryPeakLine(CiFile()).shell()

    def run_job(self, script):
        done = subprocess.run(["bash", "-c", RUNNER], env={**os.environ, "JOB": f"{self.step}\n{script}"},
                              capture_output=True, text=True, timeout=60)
        return done.returncode, done.stdout

    def assert_said_once_at_the_end(self, out):
        lines = LINE.findall(out)
        self.assertEqual(len(lines), 1, out)
        self.assertTrue(out.rstrip("\n").endswith(lines[0]), out)

    def test_a_script_that_passes_says_the_peak_and_passes(self):
        code, out = self.run_job("echo built")
        self.assertEqual(code, 0)
        self.assertIn("built", out)
        self.assert_said_once_at_the_end(out)

    def test_a_script_that_fails_says_the_peak_and_fails_as_it_did(self):
        code, out = self.run_job("echo built\nfalse\necho never")
        self.assertEqual(code, 1)
        self.assertNotIn("never", out)
        self.assert_said_once_at_the_end(out)

    def test_a_script_that_exits_by_itself_keeps_its_code(self):
        code, out = self.run_job("exit 3")
        self.assertEqual(code, 3)
        self.assert_said_once_at_the_end(out)

    def test_a_trap_of_the_job_that_calls_memory_peak_keeps_both(self):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder) / "work"
            code, out = self.run_job(f"work={work}\nmkdir \"$work\"\ntrap 'rm -rf \"$work\"; memory_peak' EXIT\necho reported")
            self.assertEqual(code, 0)
            self.assertFalse(work.exists())
        self.assert_said_once_at_the_end(out)

    def test_the_line_says_what_the_file_says_or_that_it_is_not_there(self):
        _, out = self.run_job("true")
        peak = Path(MemoryPeakLine.PEAK)
        if peak.is_file():
            # This job's own container: under its ceiling the line says a number, at the ceiling it says the words.
            self.assertRegex(out, rf"memory\.peak: (?:\d+ байт, \d+ МиБ|{MemoryPeakLine.CEILING_WORDS})")
        else:
            self.assertIn(f"memory.peak: {MemoryPeakLine.NO_DATA}", out)

    def run_with_cgroup(self, peak, ceiling):
        # The step of .gitlab-ci.yml, run the runner's way, with only the two cgroup paths moved: a job's container is
        # the only place that has /sys/fs/cgroup, and nothing here may write into it.
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            for name, value in (("memory.peak", peak), ("memory.max", ceiling)):
                if value is not None:
                    (work / name).write_text(value + "\n", encoding="utf-8")
            step = (self.step.replace(MemoryPeakLine.PEAK, str(work / "memory.peak"))
                    .replace(MemoryPeakLine.CEILING, str(work / "memory.max")))
            done = subprocess.run(["bash", "-c", RUNNER], env={**os.environ, "JOB": step + "\ntrue"},
                                  capture_output=True, text=True, timeout=60)
            return done.returncode, done.stdout

    def test_a_peak_under_the_ceiling_says_the_number_it_measured(self):
        code, out = self.run_with_cgroup("1073741824", "4294967296")
        self.assertEqual(code, 0)
        self.assertIn("memory.peak: 1073741824 байт, 1024 МиБ", out)

    def test_even_a_peak_just_below_the_limit_includes_the_file_cache(self):
        for mib in (4078, 397):
            for ceiling in ("4294967296", "max", None):
                with self.subTest(mib=mib, ceiling=ceiling):
                    code, out = self.run_with_cgroup(str(mib * 1048576), ceiling)
                    self.assertEqual(code, 0)
                    self.assertIn(f"{mib} МиБ с файловым кэшем", out)
                    self.assertIn("сколько нужно заданию — неизвестно", out)

    def test_a_peak_that_reached_the_ceiling_says_that_and_prints_no_number(self):
        code, out = self.run_with_cgroup("4294967296", "4294967296")
        self.assertEqual(code, 0)
        self.assertIn(f"memory.peak: {MemoryPeakLine.CEILING_WORDS}", out)
        self.assertIn("сколько нужно заданию — неизвестно", out)
        for said in ("4294967296 байт", "4096 МиБ"):
            self.assertNotIn(said, out)

    def test_a_peak_over_the_ceiling_says_the_same_words(self):
        # A ceiling lifted mid-job leaves a peak above the number now in the file: still no measurement.
        _, out = self.run_with_cgroup("4294967296", "3221225472")
        self.assertIn(MemoryPeakLine.CEILING_WORDS, out)

    def test_a_container_that_names_no_ceiling_leaves_the_number(self):
        for ceiling in ("max", None):
            _, out = self.run_with_cgroup("1073741824", ceiling)
            self.assertIn("memory.peak: 1073741824 байт, 1024 МиБ", out)


if __name__ == "__main__":
    unittest.main()
