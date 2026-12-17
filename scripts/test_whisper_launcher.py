#!/usr/bin/env python3
"""Whisper's launcher (engines/whisper/run_whisper.sh, issue #229) runs the venv a start names — the version its package installed
(CARAVAN_ENGINE_HOME, its venv/) — else the venv of before the package (~/wsr), else refuses in words, and installs nothing. Whatever venv
it takes, NVIDIA's cuDNN and cuBLAS of that venv go on the library path and the Hub stays offline: the model is the library's (#228).

The launcher runs as a scout runs it, from a $HOME where its files lie side by side; the venv's Python is a stand-in that writes down what
it was asked and the environment it was given.

Run: python3 scripts/test_whisper_launcher.py
"""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from _cell_files import CellFiles  # noqa: E402

LAUNCHER = CellFiles.named("run_whisper.sh")
#: What a venv's Python answers `site.getsitepackages()[0]` with, and what it writes down when it is run: its argv, then the two variables.
PYTHON = """#!/bin/sh
if [ "$1" = "-c" ]; then echo "$(cd "$(dirname "$0")/.." && pwd)/lib/python3.12/site-packages"; exit 0; fi
printf '%s\\n' "$0 $*" >> "$WHISPER_ASKED"
printf 'LD_LIBRARY_PATH=%s\\nHF_HUB_OFFLINE=%s\\n' "$LD_LIBRARY_PATH" "$HF_HUB_OFFLINE" >> "$WHISPER_ASKED"
"""


class WhisperLauncher(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="caravan-whisper-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        # The scout's $HOME: the launcher, the rule of an engine's home and the server, side by side.
        for name in ("run_whisper.sh", "engine_home.sh", "whisper_server.py"):
            shutil.copy2(CellFiles.named(name), self.home / name)
        self.asked = self.root / "asked.txt"

    def venv(self, folder):
        """A venv as pip leaves it: a Python, and the site-packages NVIDIA's wheels put their libraries in."""
        python = folder / "bin/python"
        python.parent.mkdir(parents=True, exist_ok=True)
        python.write_text(PYTHON)
        python.chmod(0o755)
        (folder / "lib/python3.12/site-packages/nvidia/cudnn/lib").mkdir(parents=True)
        return folder

    def version(self, name="1.2.1"):
        """The folder of a version the scout installed: its mark, and its venv in venv/."""
        folder = self.home / "engines/whisper" / name
        self.venv(folder / "venv")
        (folder / ".caravan-engine.json").write_text("{}")
        return folder

    def start(self, env_more=None, launcher=None):
        env = {"HOME": str(self.home), "PATH": "/usr/bin:/bin", "WHISPER_ASKED": str(self.asked), **(env_more or {})}
        ran = subprocess.run(["bash", str(launcher or self.home / "run_whisper.sh"), "22001", "large-v3", "/models/whisper/large-v3"],
                             env=env, cwd=self.root, text=True, capture_output=True, timeout=30)
        return ran, self.asked.read_text().splitlines() if self.asked.exists() else []

    def test_a_start_runs_the_venv_of_the_version_its_start_names(self):
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        python = version / "venv/bin/python"
        self.assertEqual(asked[0], f"{python} {self.home / 'whisper_server.py'} 22001 large-v3 /models/whisper/large-v3",
                         "the server beside the launcher, with the port, the size and its folder")
        site = version / "venv/lib/python3.12/site-packages"
        self.assertTrue(asked[1].startswith(f"LD_LIBRARY_PATH={site}/nvidia/cudnn/lib:{site}/nvidia/cublas/lib:"), asked[1])
        self.assertEqual(asked[2], "HF_HUB_OFFLINE=1", "the model is the library's: the Hub is never asked")

    def test_the_version_wins_over_the_venv_of_before(self):
        version = self.version()
        old = self.venv(self.home / "wsr")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{version / 'venv/bin/python'} "), asked[0])
        self.assertNotIn(str(old), "\n".join(asked), "negative: not the venv of before")

    def test_a_start_that_names_no_version_runs_the_venv_of_before(self):
        old = self.venv(self.home / "wsr")
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{old / 'bin/python'} "), asked[0])
        self.assertIn(f"{old}/lib/python3.12/site-packages/nvidia/cudnn/lib", asked[1])

    def test_the_owner_s_venv_wins_over_everything(self):
        mine = self.venv(self.root / "mine")
        self.venv(self.home / "wsr")
        ran, asked = self.start({"VENV": str(mine), "CARAVAN_ENGINE_HOME": str(self.version())})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{mine / 'bin/python'} "), asked[0])

    def test_no_venv_anywhere_refuses_in_words_and_installs_nothing(self):
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 1)
        self.assertIn("install the package whisper on this machine", ran.stderr)
        self.assertEqual(asked, [], "nothing ran")
        self.assertFalse((self.home / "engines").exists(), "negative: no home of before is made")
        self.assertFalse((self.home / "wsr").exists(), "negative: no venv is made")

    def test_a_version_without_its_venv_says_to_install_it_again(self):
        version = self.version()
        shutil.rmtree(version / "venv")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"the package's version at {version} has no venv/bin/python", ran.stderr)
        self.assertEqual(asked, [])

    def test_a_start_that_names_no_version_beside_the_package_s_versions_is_refused_by_the_rule(self):
        self.version()
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 1, "no home of before is made among a package's versions")
        self.assertIn("holds the versions of a package", ran.stderr)
        self.assertEqual(asked, [])

    def test_run_from_its_package_s_folder_it_finds_the_rule_in_home_and_its_server_beside_itself(self):
        (self.home / "whisper_server.py").unlink()
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)}, launcher=LAUNCHER)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked[0].split()[1], str(LAUNCHER.parent / "whisper_server.py"))


if __name__ == "__main__":
    os.environ.pop("CARAVAN_ENGINE_HOME", None)
    unittest.main(verbosity=1)
