#!/usr/bin/env python3
"""The launchers of SeamlessM4T v2 and NLLB-200 (engines/seamless/run_seamless.sh, engines/translate/run_translate.sh, issue #229) run the
venv a start names — the version each package installed (CARAVAN_ENGINE_HOME, its venv/) — else the venv both ran in before their packages
(~/seamless-venv), else refuse in words, and install nothing: neither makes a venv nor asks pip for anything any more.

The launchers run as a scout runs them, from a $HOME where their files lie side by side; the venv's Python is a stand-in that writes down
what it was asked, and a stand-in pip on the PATH writes down that it was asked at all.

Run: python3 scripts/test_seamless_launchers.py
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

#: What a venv's Python (or a pip anywhere) writes down when it is run: its argv.
RECORDER = """#!/bin/sh
printf '%s\\n' "$0 $*" >> "$LAUNCHER_ASKED"
"""


class Launchers(unittest.TestCase):
    #: (launcher, server, arguments after the port, the engine's id)
    CELLS = {
        "seamless": ("run_seamless.sh", "seamless_server.py", ["/models/seamless/m4t", "deu"]),
        "translate": ("run_translate.sh", "translate_server.py", ["facebook/nllb-200-distilled-600M", "eng_Latn", "rus_Cyrl"]),
    }

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="caravan-seamless-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        # The scout's $HOME: both launchers, the rule of an engine's home and both servers, side by side.
        for launcher, server, _ in self.CELLS.values():
            for name in (launcher, server):
                shutil.copy2(CellFiles.named(name), self.home / name)
        shutil.copy2(CellFiles.named("engine_home.sh"), self.home / "engine_home.sh")
        # A pip and a python3 on the PATH that only write down that they were asked: an install would show here.
        self.tools = self.root / "tools"
        self.tools.mkdir()
        for name in ("pip", "pip3", "python3"):
            self.recorder(self.tools / name)
        self.asked = self.root / "asked.txt"

    def recorder(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(RECORDER)
        path.chmod(0o755)
        return path

    def version(self, engine, name="5.15.0"):
        """The folder of a version the scout installed: its mark, and its venv in venv/."""
        folder = self.home / "engines" / engine / name
        self.recorder(folder / "venv/bin/python")
        (folder / ".caravan-engine.json").write_text("{}")
        return folder

    def start(self, engine, env_more=None, args=None):
        launcher, _, said = self.CELLS[engine]
        env = {"HOME": str(self.home), "PATH": f"{self.tools}:/usr/bin:/bin", "LAUNCHER_ASKED": str(self.asked), **(env_more or {})}
        ran = subprocess.run(["bash", str(self.home / launcher), "22030", *(said if args is None else args)], env=env, cwd=self.root,
                             text=True, capture_output=True, timeout=30)
        return ran, self.asked.read_text().splitlines() if self.asked.exists() else []

    def test_a_start_runs_the_venv_of_the_version_its_start_names(self):
        for engine, (_, server, said) in self.CELLS.items():
            with self.subTest(engine):
                self.asked.unlink(missing_ok=True)
                version = self.version(engine)
                ran, asked = self.start(engine, {"CARAVAN_ENGINE_HOME": str(version)})
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertEqual(asked, [f"{version / 'venv/bin/python'} {self.home / server} 22030 {' '.join(said)}"],
                                 "the server beside the launcher with its arguments, and nothing installed before it")

    def test_the_version_wins_over_the_venv_of_before(self):
        old = self.recorder(self.home / "seamless-venv/bin/python")
        for engine in self.CELLS:
            with self.subTest(engine):
                self.asked.unlink(missing_ok=True)
                version = self.version(engine)
                ran, asked = self.start(engine, {"CARAVAN_ENGINE_HOME": str(version)})
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertTrue(asked[0].startswith(f"{version / 'venv/bin/python'} "), asked)
                self.assertNotIn(str(old), "\n".join(asked), "negative: not the venv of before")

    def test_a_start_that_names_no_version_runs_the_venv_both_shared_before(self):
        old = self.recorder(self.home / "seamless-venv/bin/python")
        for engine in self.CELLS:
            with self.subTest(engine):
                self.asked.unlink(missing_ok=True)
                ran, asked = self.start(engine)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertEqual(len(asked), 1, f"the server alone: {asked}")
                self.assertTrue(asked[0].startswith(f"{old} "), asked)

    def test_no_venv_anywhere_refuses_in_words_and_installs_nothing(self):
        for engine in self.CELLS:
            with self.subTest(engine):
                ran, asked = self.start(engine)
                self.assertEqual(ran.returncode, 1)
                self.assertIn(f"install the package {engine} on this machine", ran.stderr)
                self.assertEqual(asked, [], "nothing ran: no venv made, no pip asked")
                self.assertFalse((self.home / "seamless-venv").exists(), "negative: no venv of before is made")
                self.assertFalse((self.home / "engines").exists(), "negative: no home is made")

    def test_a_version_without_its_venv_says_to_install_it_again(self):
        for engine in self.CELLS:
            with self.subTest(engine):
                version = self.version(engine)
                shutil.rmtree(version / "venv")
                ran, asked = self.start(engine, {"CARAVAN_ENGINE_HOME": str(version)})
                self.assertEqual(ran.returncode, 1)
                self.assertIn(f"the package's version at {version} has no venv/bin/python", ran.stderr)
                self.assertEqual(asked, [])

    def test_a_start_that_names_no_version_beside_the_package_s_versions_is_refused_by_the_rule(self):
        for engine in self.CELLS:
            with self.subTest(engine):
                self.version(engine)
                ran, asked = self.start(engine)
                self.assertNotEqual(ran.returncode, 0, "no home of before is made among a package's versions")
                self.assertIn("holds the versions of a package", ran.stderr)
                self.assertEqual(asked, [])

    def test_seamless_without_a_model_folder_is_refused_before_anything_runs(self):
        ran, asked = self.start("seamless", {"CARAVAN_ENGINE_HOME": str(self.version("seamless"))}, args=[])
        self.assertEqual(ran.returncode, 1)
        self.assertIn("a model directory is required", ran.stderr)
        self.assertEqual(asked, [])

    def test_translate_takes_its_defaults(self):
        version = self.version("translate")
        ran, asked = self.start("translate", {"CARAVAN_ENGINE_HOME": str(version)}, args=[])
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].endswith(" 22030  eng_Latn rus_Cyrl"), f"the server supplies the catalog default: {asked}")

    def test_translate_hands_its_server_one_model_folder(self):
        version = self.version("translate")
        (version / "venv/bin/python").write_text('#!/bin/sh\nprintf \'%s\\n\' "$0" "$@" '
                                                '>> "$LAUNCHER_ASKED"\n')
        folder = "/model library/nllb-200-distilled-600M/facebook/default"
        said = [folder, "eng_Latn", "rus_Cyrl"]
        ran, asked = self.start("translate", {"CARAVAN_ENGINE_HOME": str(version)}, args=said)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        server = self.home / "translate_server.py"
        self.assertEqual(asked, [str(version / "venv/bin/python"), str(server), "22030", *said])


if __name__ == "__main__":
    os.environ.pop("CARAVAN_ENGINE_HOME", None)
    unittest.main(verbosity=1)
