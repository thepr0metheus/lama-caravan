#!/usr/bin/env python3
"""Moonshine's launcher (engines/moonshine/run_moonshine.sh) runs the venv a start names — the version its package installed
(CARAVAN_ENGINE_HOME, its venv/) — else the venv of before the package (~/moonshine-venv, or the one it made in ~/engines/moonshine
before #420), else refuses in words, and installs nothing (#420). Before, a start with neither made the venv itself, in ~/engines/moonshine,
where the package's versions go: a home of before that the package's install then found in its place.

The launcher runs as a scout runs it, from a $HOME where its files lie side by side; the venv's Python and the machine's python3 are
stand-ins that write down what they were asked.

Run: python3 scripts/test_moonshine_launcher.py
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

LAUNCHER = CellFiles.named("run_moonshine.sh")
#: A Python that writes down how it was run: a venv's, and the machine's python3, which a launcher that makes a venv asks first.
PYTHON = """#!/bin/sh
printf '%s\\n' "$0 $*" >> "$MOONSHINE_ASKED"
"""
#: What the launcher asks of the engine with --install-only: that it loads.
LOADS = "-c from moonshine_voice.transcriber import Transcriber"


class MoonshineLauncher(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="caravan-moonshine-")
        self.addCleanup(temp.cleanup)
        # resolve(): on macOS the temporary folder is a link, and the launcher names its server by the folder's real path.
        self.root = Path(temp.name).resolve()
        self.home = self.root / "home"
        self.home.mkdir()
        # The scout's $HOME: the launcher, the rule of an engine's home and the server, side by side.
        for name in ("run_moonshine.sh", "engine_home.sh", "moonshine_server.py"):
            shutil.copy2(CellFiles.named(name), self.home / name)
        self.asked = self.root / "asked.txt"
        # The machine's python3, first on the PATH.
        self.tools = self.root / "tools"
        self.python(self.tools / "python3")

    def python(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(PYTHON)
        path.chmod(0o755)
        return path

    def venv(self, folder):
        """A venv as far as the launcher looks at one: its Python."""
        self.python(folder / "bin/python")
        return folder

    def version(self, name="0.1.6"):
        """The folder of a version the scout installed: its mark, and its venv in venv/."""
        folder = self.home / "engines/moonshine" / name
        self.venv(folder / "venv")
        (folder / ".caravan-engine.json").write_text("{}")
        return folder

    def start(self, env_more=None, args=("22025", "en"), launcher=None):
        env = {"HOME": str(self.home), "PATH": f"{self.tools}:/usr/bin:/bin", "MOONSHINE_ASKED": str(self.asked), **(env_more or {})}
        ran = subprocess.run(["bash", str(launcher or self.home / "run_moonshine.sh"), *args],
                             env=env, cwd=self.root, text=True, capture_output=True, timeout=30)
        return ran, self.asked.read_text().splitlines() if self.asked.exists() else []

    def served(self, venv):
        """What the venv's Python is asked when the cell starts: the server beside the launcher, the port and the recognizer's language."""
        return f"{venv / 'bin/python'} {self.home / 'moonshine_server.py'} 22025 en"

    def test_a_start_runs_the_venv_of_the_version_its_start_names(self):
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [self.served(version / "venv")])

    def test_the_version_wins_over_the_venv_of_before(self):
        version = self.version()
        old = self.venv(self.home / "moonshine-venv")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [self.served(version / "venv")])
        self.assertNotIn(str(old), "\n".join(asked), "negative: not the venv of before")

    def test_a_start_that_names_no_version_runs_the_venv_of_before(self):
        old = self.venv(self.home / "moonshine-venv")
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [self.served(old)])

    def test_the_venv_the_launcher_made_in_the_engines_folder_before_runs_until_it_is_removed(self):
        made = self.venv(self.home / "engines/moonshine")
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [self.served(made)])

    def test_the_owner_s_venv_wins_over_everything(self):
        mine = self.venv(self.root / "mine")
        self.venv(self.home / "moonshine-venv")
        ran, asked = self.start({"VENV": str(mine), "CARAVAN_ENGINE_HOME": str(self.version())})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [self.served(mine)])

    def test_no_venv_anywhere_refuses_in_words_and_installs_nothing(self):
        for flag in ((), ("--install-only",)):
            with self.subTest(flag=flag):
                ran, asked = self.start(args=("22025", "en", *flag))
                self.assertEqual(ran.returncode, 1, ran.stderr)
                self.assertIn("install the package moonshine on this machine (/engines)", ran.stderr)
                self.assertEqual(asked, [], "negative: no python3 made a venv, no server ran")
                self.assertFalse((self.home / "engines").exists(), "negative: no home of before in ~/engines/moonshine")
                self.assertFalse((self.home / "moonshine-venv").exists(), "negative: no venv of before")

    def test_a_version_without_its_venv_says_to_install_it_again(self):
        version = self.version()
        shutil.rmtree(version / "venv")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"the package's version at {version} has no venv/bin/python — install it again", ran.stderr)
        self.assertEqual(asked, [])
        self.assertFalse((version / "venv").exists(), "negative: nothing is installed into the version")

    def test_a_start_that_names_no_version_beside_the_package_s_versions_is_refused_by_the_rule(self):
        self.version()
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 1, "no home of before is made among a package's versions")
        self.assertIn("holds the versions of a package", ran.stderr)
        self.assertEqual(asked, [])
        self.assertEqual(sorted(path.name for path in (self.home / "engines/moonshine").iterdir()), ["0.1.6"], "nothing made beside the version")

    def test_install_only_asks_whether_the_engine_loads_and_starts_no_server(self):
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)}, args=("22025", "en", "--install-only"))
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked, [f"{version / 'venv/bin/python'} {LOADS}"], "the engine is loaded once, and no server is started")

    def test_run_from_its_package_s_folder_it_finds_the_rule_in_home_and_its_server_beside_itself(self):
        (self.home / "moonshine_server.py").unlink()
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)}, launcher=LAUNCHER)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked[0].split()[1], str(LAUNCHER.parent / "moonshine_server.py"))


if __name__ == "__main__":
    os.environ.pop("CARAVAN_ENGINE_HOME", None)
    unittest.main(verbosity=1)
