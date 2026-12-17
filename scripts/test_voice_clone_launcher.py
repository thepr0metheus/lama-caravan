#!/usr/bin/env python3
"""The voice clone's launcher (engines/voice-clone/run_tts.sh, issue #229) runs the engine a cell names in that engine's venv of the
version its start names (CARAVAN_ENGINE_HOME: venv-<engine>, CosyVoice's source in CosyVoice/), else in the venv of before the package
(~/tts-<engine>, ~/CosyVoice), else refuses in words, and installs no engine. It fetches no weights (#310): CosyVoice2's model came
from ModelScope at a first start that found none until then, and now nothing does — the server reads every engine's weights from the
library by its table (tts_weights.json), the folder of before of CosyVoice2 included, and Hugging Face is told to stay offline.

The launcher runs as a scout runs it, from a $HOME where its files lie side by side; a venv's Python is a stand-in that writes down what
it was asked and the environment it was given.

Run: python3 scripts/test_voice_clone_launcher.py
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

#: What a venv's Python writes down: its argv, then the variables the launcher hands the server.
PYTHON = """#!/bin/sh
printf '%s\\n' "$0 $*" >> "$TTS_ASKED"
printf 'PYTHONPATH=%s COSYVOICE_MODEL=%s COQUI_TOS_AGREED=%s HF_HUB_OFFLINE=%s TRANSFORMERS_OFFLINE=%s\\n' "$PYTHONPATH" "$COSYVOICE_MODEL" "$COQUI_TOS_AGREED" "$HF_HUB_OFFLINE" "$TRANSFORMERS_OFFLINE" >> "$TTS_ASKED"
"""
ENGINES = ("xtts", "cosyvoice", "f5", "mock")


class VoiceCloneLauncher(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="caravan-voice-clone-")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        for name in ("run_tts.sh", "engine_home.sh", "tts_server.py"):
            shutil.copy2(CellFiles.named(name), self.home / name)
        self.asked = self.root / "asked.txt"
        self.model = self.home / "CosyVoice/pretrained_models/CosyVoice2-0.5B"

    @staticmethod
    def python(venv):
        path = venv / "bin/python"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(PYTHON)
        path.chmod(0o755)
        return path

    def version(self):
        """The folder of a version the scout installed: its mark, a venv an engine, CosyVoice's source in CosyVoice/."""
        folder = self.home / "engines/voice-clone/074ca6d"
        for engine in ENGINES:
            self.python(folder / f"venv-{engine}")
        (folder / "CosyVoice/third_party/Matcha-TTS").mkdir(parents=True)
        (folder / ".caravan-engine.json").write_text("{}")
        return folder

    def start(self, engine, env_more=None):
        self.asked.unlink(missing_ok=True)
        env = {"HOME": str(self.home), "PATH": "/usr/bin:/bin", "TTS_ASKED": str(self.asked), **(env_more or {})}
        ran = subprocess.run(["bash", str(self.home / "run_tts.sh"), "22021", engine], env=env, cwd=self.root, text=True,
                             capture_output=True, timeout=30)
        return ran, self.asked.read_text().splitlines() if self.asked.exists() else []

    def test_each_engine_runs_in_its_venv_of_the_version_its_start_names(self):
        version = self.version()
        self.model.mkdir(parents=True)
        for engine in ENGINES:
            with self.subTest(engine):
                ran, asked = self.start(engine, {"CARAVAN_ENGINE_HOME": str(version)})
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertEqual(asked[0], f"{version / f'venv-{engine}/bin/python'} {self.home / 'tts_server.py'} 22021 {engine}")
                self.assertIn("COQUI_TOS_AGREED=1", asked[1])
                self.assertIn("HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1", asked[1], "Hugging Face told to stay offline (#310)")

    def test_cosyvoice_runs_on_the_source_of_the_version_with_matcha_beside_it(self):
        version = self.version()
        self.model.mkdir(parents=True)
        ran, asked = self.start("cosyvoice", {"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn(f"PYTHONPATH={version / 'CosyVoice'}:{version / 'CosyVoice/third_party/Matcha-TTS'}:", asked[1])
        self.assertIn("COSYVOICE_MODEL= ", asked[1], "the launcher names no model folder: the server finds it by its table")
        self.assertEqual(len(asked), 2, "the server alone ran: nothing fetched")

    def test_no_engine_fetches_its_weights_at_a_start_that_finds_none(self):
        """Until #310 a first start of CosyVoice that found no model fetched it from ModelScope; now nothing is fetched by any engine."""
        version = self.version()
        for engine in ENGINES:
            with self.subTest(engine):
                ran, asked = self.start(engine, {"CARAVAN_ENGINE_HOME": str(version)})
                self.assertEqual(ran.returncode, 0, ran.stderr)
                python = version / f"venv-{engine}/bin/python"
                self.assertEqual(asked[0], f"{python} {self.home / 'tts_server.py'} 22021 {engine}", "the server, first and alone")
                self.assertEqual(len(asked), 2)
        self.assertFalse(self.model.exists(), "negative: no folder of before was made")

    def test_the_version_wins_over_the_venv_of_before(self):
        version = self.version()
        old = self.python(self.home / "tts-xtts")
        ran, asked = self.start("xtts", {"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{version / 'venv-xtts/bin/python'} "), asked)
        self.assertNotIn(str(old), "\n".join(asked))

    def test_a_start_that_names_no_version_runs_the_venv_and_the_checkout_of_before(self):
        old = self.python(self.home / "tts-cosyvoice")
        (self.home / "CosyVoice/third_party/Matcha-TTS").mkdir(parents=True)
        self.model.mkdir(parents=True)
        ran, asked = self.start("cosyvoice")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(asked[0].startswith(f"{old} "), asked)
        self.assertIn(f"PYTHONPATH={self.home / 'CosyVoice'}:{self.home / 'CosyVoice/third_party/Matcha-TTS'}:", asked[1])

    def test_no_venv_anywhere_refuses_in_words_and_installs_nothing(self):
        for engine in ENGINES:
            with self.subTest(engine):
                ran, asked = self.start(engine)
                self.assertEqual(ran.returncode, 1)
                self.assertIn("install the package voice-clone on this machine", ran.stderr)
                self.assertEqual(asked, [], "nothing ran: no venv made")
                self.assertFalse((self.home / f"tts-{engine}").exists(), "negative: no venv of before is made")

    def test_a_version_without_the_engine_s_venv_says_to_install_it_again(self):
        version = self.version()
        shutil.rmtree(version / "venv-f5")
        ran, asked = self.start("f5", {"CARAVAN_ENGINE_HOME": str(version)})
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"the package's version at {version} has no venv-f5/bin/python", ran.stderr)
        self.assertEqual(asked, [])

    def test_an_engine_it_does_not_know_is_refused(self):
        ran, asked = self.start("bark", {"CARAVAN_ENGINE_HOME": str(self.version())})
        self.assertEqual(ran.returncode, 1)
        self.assertIn("unknown engine 'bark'", ran.stderr)
        self.assertEqual(asked, [])

    def test_the_folder_of_before_is_the_server_s_alone_and_the_launcher_names_no_fetcher(self):
        """One folder in one file: CosyVoice2's folder of before lives in the server's engine (CosyVoiceEngine.BEFORE, #518), not in
        the package's table, whose rows are the common format's alone; and the launcher keeps no copy of it, nor any way to fetch a
        model."""
        launcher = (ROOT / "engines/voice-clone/run_tts.sh").read_text(encoding="utf-8")
        code = "\n".join(line for line in launcher.splitlines() if not line.lstrip().startswith("#"))
        server = (ROOT / "engines/voice-clone/tts_server.py").read_text(encoding="utf-8")
        self.assertEqual(server.count('BEFORE = "~/CosyVoice/pretrained_models/CosyVoice2-0.5B"'), 1)
        table = (ROOT / "engines/voice-clone/tts_weights.json").read_text(encoding="utf-8")
        self.assertNotIn("pretrained_models", table)
        self.assertNotIn("COSYVOICE_MODEL", table)
        for word in ("snapshot_download", "modelscope", "pretrained_models", "huggingface-cli", "hf_hub_download"):
            self.assertNotIn(word, code)


if __name__ == "__main__":
    os.environ.pop("CARAVAN_ENGINE_HOME", None)
    unittest.main(verbosity=1)
