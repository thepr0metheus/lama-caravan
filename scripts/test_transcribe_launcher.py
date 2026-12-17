#!/usr/bin/env python3
"""transcribe.cpp's launcher (engines/transcribe/run_transcribe.sh, issue #229) runs the build a start names — the version its package
installed (CARAVAN_ENGINE_HOME: the checkout, libtranscribe in build/, the binding in .venv/) — else the build of before the package
(~/transcribe.cpp and ~/transcribe-venv), else refuses in words, and installs nothing. Whatever it takes, the binding is pointed at the
library of the same build (TRANSCRIBE_LIBRARY).

The launcher runs as a scout runs it, from a $HOME where its files lie side by side; the venv's Python is a stand-in that writes down what
it was asked and the library it was pointed at.

Run: python3 scripts/test_transcribe_launcher.py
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

LAUNCHER = CellFiles.named("run_transcribe.sh")
#: What a venv's Python writes down when it is run: its argv, then the library it was pointed at.
PYTHON = """#!/bin/sh
printf '%s\\n' "$0 $*" >> "$TRANSCRIBE_ASKED"
printf 'TRANSCRIBE_LIBRARY=%s\\n' "$TRANSCRIBE_LIBRARY" >> "$TRANSCRIBE_ASKED"
"""


class TranscribeLauncher(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="caravan-transcribe-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        # The scout's $HOME: the launcher, the rule of an engine's home and the server, side by side.
        for name in ("run_transcribe.sh", "engine_home.sh", "transcribe_server.py"):
            shutil.copy2(CellFiles.named(name), self.home / name)
        self.asked = self.root / "asked.txt"

    @staticmethod
    def python(venv):
        python = venv / "bin/python"
        python.parent.mkdir(parents=True, exist_ok=True)
        python.write_text(PYTHON)
        python.chmod(0o755)
        return python

    @staticmethod
    def library(clone):
        lib = clone / "build/src/libtranscribe.so"
        lib.parent.mkdir(parents=True, exist_ok=True)
        lib.write_text("a library")
        return lib

    def version(self, name="v0.2.0"):
        """The folder of a version the scout installed: its mark, the checkout's build, its binding in .venv/."""
        folder = self.home / "engines/transcribe" / name
        self.library(folder)
        self.python(folder / ".venv")
        (folder / ".caravan-engine.json").write_text("{}")
        return folder

    def before(self):
        """The build of before the package: the clone and the venv apart."""
        return self.library(self.home / "transcribe.cpp"), self.python(self.home / "transcribe-venv")

    def start(self, env_more=None, model="/models/stt/gigaam.gguf"):
        env = {"HOME": str(self.home), "PATH": "/usr/bin:/bin", "TRANSCRIBE_ASKED": str(self.asked), **(env_more or {})}
        ran = subprocess.run(["bash", str(self.home / "run_transcribe.sh"), "22003", *([model] if model else [])], env=env,
                             cwd=self.root, text=True, capture_output=True, timeout=30)
        return ran, self.asked.read_text().splitlines() if self.asked.exists() else []

    def test_a_start_runs_the_build_of_the_version_its_start_names(self):
        version = self.version()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(asked[0], f"{version / '.venv/bin/python'} {self.home / 'transcribe_server.py'} 22003 /models/stt/gigaam.gguf",
                         "the server beside the launcher, with the port and the model")
        self.assertEqual(asked[1], f"TRANSCRIBE_LIBRARY={version / 'build/src/libtranscribe.so'}", "the library of the same build")

    def test_the_version_wins_over_the_build_of_before(self):
        version = self.version()
        lib, python = self.before()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{version / '.venv/bin/python'} "), asked[0])
        self.assertNotIn(str(lib), "\n".join(asked), "negative: not the library of before")
        self.assertNotIn(str(python), "\n".join(asked), "negative: not the venv of before")

    def test_a_start_that_names_no_version_runs_the_build_of_before(self):
        lib, python = self.before()
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{python} "), asked[0])
        self.assertEqual(asked[1], f"TRANSCRIBE_LIBRARY={lib}")

    def test_nothing_anywhere_refuses_in_words_and_installs_nothing(self):
        ran, asked = self.start()
        self.assertEqual(ran.returncode, 3)
        self.assertIn("install the package transcribe on this machine", ran.stderr)
        self.assertEqual(asked, [], "nothing ran")
        self.assertFalse((self.home / "engines").exists(), "negative: no home of before is made")

    def test_a_version_without_its_binding_says_to_install_it_again(self):
        version = self.version()
        shutil.rmtree(version / ".venv")
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 3)
        self.assertIn(f"the package's version at {version} has no .venv/bin/python", ran.stderr)
        self.assertEqual(asked, [])

    def test_a_version_without_its_library_is_refused_by_name(self):
        version = self.version()
        (version / "build/src/libtranscribe.so").unlink()
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 4)
        self.assertIn(f"libtranscribe not found at {version / 'build/src/libtranscribe.so'}", ran.stderr)
        self.assertEqual(asked, [])

    def test_a_start_that_names_no_version_beside_the_package_s_versions_is_refused_by_the_rule(self):
        self.version()
        ran, asked = self.start()
        self.assertNotEqual(ran.returncode, 0, "no home of before is made among a package's versions")
        self.assertIn("holds the versions of a package", ran.stderr)
        self.assertEqual(asked, [])

    def test_no_model_is_refused_before_anything_runs(self):
        ran, asked = self.start({"CARAVAN_ENGINE_HOME": str(self.version())}, model="")
        self.assertEqual(ran.returncode, 2)
        self.assertIn("no model given", ran.stderr)
        self.assertEqual(asked, [])

    def test_run_from_its_package_s_folder_it_finds_its_server_beside_itself(self):
        (self.home / "transcribe_server.py").unlink()
        version = self.version()
        env = {"HOME": str(self.home), "PATH": "/usr/bin:/bin", "TRANSCRIBE_ASKED": str(self.asked), "CARAVAN_ENGINE_HOME": str(version)}
        ran = subprocess.run(["bash", str(LAUNCHER), "22003", "/models/x.gguf"], env=env, cwd=self.root, text=True,
                             capture_output=True, timeout=30)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.asked.read_text().split()[1], str(LAUNCHER.parent / "transcribe_server.py"))


if __name__ == "__main__":
    os.environ.pop("CARAVAN_ENGINE_HOME", None)
    unittest.main(verbosity=1)
