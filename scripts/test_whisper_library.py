"""Exercise Whisper's local launch before CUDA initializes, with no Hub or weights.

A size is read from its CTranslate2 folder of the library, <name>/<author>/default, offline. No Hub cache stands in for a folder that is
not there (#436): neither the library's whisper/ of before #228 nor the Hub's own cache (HF_HUB_CACHE, ~/.cache/huggingface/hub).
"""

import importlib.util
import json
import os
from pathlib import Path
import shutil
import socket
import sys
import tempfile
import types
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from _cell_files import CellFiles  # noqa: E402

FOLDER = "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default"
CACHE = "models--mobiuslabsgmbh--faster-whisper-large-v3-turbo"
REVISION = "0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf"


class WhisperLibrary(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.home = Path(scratch.name)
        self.root = self.home / "test library"
        self.offline_env = {"HOME": str(self.home), "LLAMA_MODELS_DIR": str(self.root)}
        # Where a scout lays them, side by side: the server of whisper's package (engines/whisper, #229) and cell_base of cells/.
        for name in ("whisper_server.py", "cell_base.py"):
            shutil.copyfile(CellFiles.named(name), self.home / name)
        shutil.copyfile(CellFiles.named("whisper_models.json"), self.home / "whisper_models.json")
        spec = importlib.util.spec_from_file_location("whisper_fixture", self.home / "whisper_server.py")
        self.module = importlib.util.module_from_spec(spec)
        with patch.object(sys, "path", sys.path.copy()):
            spec.loader.exec_module(self.module)
        self.calls = []
        engine = types.ModuleType("faster_whisper")
        engine.WhisperModel = self.whisper_model
        fake_hub = types.ModuleType("huggingface_hub")
        fake_hub.HfApi = fake_hub.snapshot_download = self.fail_network
        for fixture in (
            patch.dict(sys.modules, {spec.name: self.module, "faster_whisper": engine, "huggingface_hub": fake_hub}),
            patch.dict(os.environ, self.offline_env, clear=True),
            patch.object(socket, "create_connection", self.fail_network),
        ):
            fixture.start()
            self.addCleanup(fixture.stop)

    def whisper_model(self, path, **options):
        self.assertEqual(os.environ["HF_HUB_OFFLINE"], "1")
        self.assertEqual(options, {"device": "cuda", "compute_type": "float16", "local_files_only": True})
        self.assertTrue((Path(path) / "tokenizer.json").is_file())
        self.calls.append(path)
        return object()

    def fail_network(self, *_args, **_kwargs):
        self.fail("Whisper consulted the Hub or attempted a network connection")

    @staticmethod
    def put_model(folder, vocabulary="vocabulary.json", missing=""):
        folder.mkdir(parents=True)
        for name in ("config.json", "model.bin", "tokenizer.json", vocabulary):
            if name != missing:
                (folder / name).write_bytes(b"fixture")

    def cached_model(self, root, vocabulary="vocabulary.json"):
        cache = root / CACHE
        blobs = cache / "blobs"
        self.put_model(blobs, vocabulary)
        snapshot = cache / "snapshots" / REVISION
        snapshot.mkdir(parents=True)
        for blob in blobs.iterdir():
            (snapshot / blob.name).symlink_to(Path("../../blobs") / blob.name)
        (cache / "refs").mkdir()
        (cache / "refs/main").write_text(REVISION)
        return snapshot

    def load(self, *args):
        cell = self.module.WhisperCell(["8000", *args])
        cell.load()

    def test_explicit_library_folder_is_passed_to_faster_whisper(self):
        direct = self.root / FOLDER
        self.cached_model(self.root / "whisper")
        self.put_model(direct)
        self.load("large-v3-turbo", str(direct))
        self.load("large-v3-turbo")
        self.assertEqual(self.calls, [str(direct.resolve())] * 2, "the folder, named or by the size, though a cache of before is there")

    def test_launch_uses_the_model_row_declared_by_the_package(self):
        table = {
            "default": "test-size",
            "whole": "ctranslate2",
            "rows": [{"word": "test-size", "label": "Test", "repo": "example/fixture", "variant": "release"}],
            "required": ["config.json", "model.bin", "tokenizer.json"],
            "vocabulary": ["vocabulary.json"],
            "optional": [],
        }
        (self.home / "whisper_models.json").write_text(json.dumps(table), encoding="utf-8")
        direct = self.root / "fixture/example/release"
        self.put_model(direct)
        self.load()
        self.assertEqual(self.calls, [str(direct.resolve())])

    def test_no_hub_cache_stands_in_for_a_missing_folder(self):
        """Issue #436: a whole cache of before — the library's whisper/, the Hub's own where HF_HUB_CACHE points — is read by nothing."""
        self.cached_model(self.root / "whisper", "vocabulary.txt")
        installed = self.home / "existing HF cache"
        os.environ["HF_HUB_CACHE"] = str(installed)
        self.cached_model(installed)
        for args in (("large-v3-turbo",), ("large-v3-turbo", str(self.root / FOLDER))):
            with self.subTest(args), self.assertRaisesRegex(ValueError, f"is missing: .*{FOLDER}. Download the CTranslate2 model in /hf"):
                self.load(*args)
        self.assertEqual(self.calls, [])

    def test_missing_incomplete_and_conflicting_files_refuse_before_engine(self):
        direct = self.root / FOLDER
        with self.assertRaisesRegex(ValueError, "missing.*Download"):
            self.load("large-v3-turbo", str(direct))
        self.cached_model(self.root / "whisper")
        self.put_model(direct, missing="tokenizer.json")
        with self.assertRaisesRegex(ValueError, "missing or empty tokenizer.json"):
            self.load("large-v3-turbo", str(direct))
        with self.assertRaisesRegex(ValueError, "conflicts with folder"):
            self.load("large-v3-turbo", str(direct.parent))
        (direct / "vocabulary.txt").write_bytes(b"second vocabulary")
        with self.assertRaisesRegex(ValueError, "expected exactly one"):
            self.load("large-v3-turbo", str(direct))
        self.assertEqual(self.calls, [])

    def test_a_folder_of_the_library_holds_its_files_itself(self):
        direct = self.root / FOLDER
        self.put_model(direct)
        blobs = self.home / "blobs"
        self.put_model(blobs)
        link = direct / "tokenizer.json"
        link.unlink()
        link.symlink_to(blobs / "tokenizer.json")
        with self.assertRaisesRegex(ValueError, "tokenizer.json links outside"):
            self.load("large-v3-turbo")
        self.assertEqual(self.calls, [])


if __name__ == "__main__":
    unittest.main()
