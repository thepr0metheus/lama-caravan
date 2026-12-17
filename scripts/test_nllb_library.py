#!/usr/bin/env python3
"""The NLLB cell reads its checkpoint from the library, offline, and says where it read it (issue #228).

engines/translate/translate_server.py loads the library's folder its line names, which /hf downloads the checkpoint into
(<name>/<author>/default), or a directory of the operator's own; else it refuses in words that name the download. It never downloads:
both offline switches are on before transformers is imported, and the loader is asked for local files alone. The Hugging Face cache the
cell downloaded into by itself before #228 (translate/models--<author>--<name>, the HUGGINGFACE_HUB_CACHE of a line of before) is read by
nothing since #436, whole or not.

What makes a folder one checkpoint is the package's rule, and the server's half of it runs here over the same cases
the program's half runs (contract/nllb_folders.json, rust/crates/admin/tests/contract.rs), the words included.

No torch, no transformers, no weights and no network: the engine is a stand-in that writes down what it was asked, and a connection is a
failure of the test.

Run: python3 scripts/test_nllb_library.py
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
from _contract import Contract  # noqa: E402

REPO = "facebook/nllb-200-distilled-600M"
FOLDER = "nllb-200-distilled-600M/facebook/default"
CACHE = "models--facebook--nllb-200-distilled-600M"
REVISION = "f8d333a098d19b4fd9a8b18f94170487ad3f821d"
#: The least a checkpoint loads with (contract/nllb_folders.json, its second case).
FILES = ("config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin")


class NllbLibrary(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="caravan-nllb-")
        self.addCleanup(scratch.cleanup)
        self.home = Path(scratch.name)
        self.root = self.home / "test library"
        for name in ("translate_server.py", "cell_base.py"):
            shutil.copyfile(CellFiles.named(name), self.home / name)
        # The controller hands a scout the package's table beside its server.
        shutil.copyfile(CellFiles.named("nllb_models.json"), self.home / "nllb_models.json")
        spec = importlib.util.spec_from_file_location("translate_fixture", self.home / "translate_server.py")
        self.module = importlib.util.module_from_spec(spec)
        with patch.object(sys, "path", sys.path.copy()):
            spec.loader.exec_module(self.module)
        self.calls = []
        # The environment of a line of before #436, which named the cache of before: a word nothing reads now.
        environ = {"HOME": str(self.home), "LLAMA_MODELS_DIR": str(self.root),
                   "HUGGINGFACE_HUB_CACHE": str(self.root / "translate")}
        for fixture in (
            patch.dict(sys.modules, {spec.name: self.module, **self.engine()}),
            patch.dict(os.environ, environ, clear=True),
            patch.object(socket, "create_connection", self.fail_network),
            patch.object(self.module, "log", self.logged),
        ):
            fixture.start()
            self.addCleanup(fixture.stop)
        self.lines = []

    def engine(self):
        """torch and transformers as the cell imports them: they write down what they were asked, and what the environment said."""
        test = self

        class Loaded:
            def to(self, _device):
                return self

            def eval(self):
                return self

            def get_vocab(self):
                return {"eng_Latn": 1, "rus_Cyrl": 2, "<pad>": 3}

        def loader(kind):
            def from_pretrained(path, **options):
                test.assertEqual((os.environ.get("HF_HUB_OFFLINE"), os.environ.get("TRANSFORMERS_OFFLINE")), ("1", "1"),
                                 "the engine is asked with both offline switches on")
                test.assertTrue(options.pop("local_files_only"), "and for local files alone")
                test.calls.append((kind, path))
                return Loaded()
            return types.SimpleNamespace(from_pretrained=from_pretrained)

        torch = types.ModuleType("torch")
        torch.cuda = types.SimpleNamespace(is_available=lambda: False)
        torch.float16, torch.float32 = "float16", "float32"
        transformers = types.ModuleType("transformers")
        transformers.AutoTokenizer = loader("tokenizer")
        transformers.AutoModelForSeq2SeqLM = loader("model")
        hub = types.ModuleType("huggingface_hub")
        hub.snapshot_download = hub.hf_hub_download = self.fail_network
        return {"torch": torch, "transformers": transformers, "huggingface_hub": hub}

    def fail_network(self, *_args, **_kwargs):
        self.fail("the NLLB cell asked the hub or opened a connection")

    def logged(self, line):
        self.lines.append(line)

    @staticmethod
    def put(folder, names=FILES, held=b"fixture"):
        folder.mkdir(parents=True, exist_ok=True)
        for name in names:
            (folder / name).write_bytes(held)

    def cached(self, names=FILES):
        """The cache of before, whole, laid out as the hub lays one: blobs, a snapshot of links into them, and refs/main naming it."""
        cache = self.root / "translate" / CACHE
        self.put(cache / "blobs", names)
        snapshot = cache / "snapshots" / REVISION
        snapshot.mkdir(parents=True)
        for blob in (cache / "blobs").iterdir():
            (snapshot / blob.name).symlink_to(Path("../../blobs") / blob.name)
        (cache / "refs").mkdir()
        (cache / "refs/main").write_text(REVISION)
        return snapshot

    def start(self, *args):
        cell = self.module.TranslateCell(["22040", *args])
        cell.load()
        return cell

    def loaded(self, path):
        return [("tokenizer", str(path)), ("model", str(path))]

    def test_the_server_reads_a_folder_by_the_cases_the_program_reads(self):
        files = self.module.NllbFiles(os.environ, self.home)
        for at, case in enumerate(Contract.table("nllb_folders")["folders"]):
            with self.subTest(case["say"]):
                folder = self.home / "cases" / str(at)
                folder.mkdir(parents=True)
                for name, held in case["files"].items():
                    (folder / name).write_text(held, encoding="utf-8")
                try:
                    said = files.weights(folder)
                except self.module.Incomplete as refused:
                    said = refused.why
                self.assertEqual(said, case["loads"] if case["loads"] is not None else case["why"])

    def test_the_library_folder_is_read_first_and_said_so(self):
        folder = self.root / FOLDER
        self.put(folder)
        self.cached()
        cell = self.start(str(folder), "eng_Latn", "rus_Cyrl")
        self.assertEqual(self.calls, self.loaded(folder.resolve()), "the folder, though the cache of before is there too")
        health = cell.extra_health()
        self.assertEqual((health["modelLayout"], health["modelFolder"]), ("library", str(folder.resolve())))
        self.assertIn("from the library's folder", self.lines[0])
        self.assertEqual(cell.model_name, REPO)

    def test_without_the_folder_the_cache_of_before_stands_in_for_nothing(self):
        """Issue #436: a whole cache of before, the one the line of before names, is read by nothing: the cell refuses in words that
        name the download, and loads nothing."""
        self.cached()
        with self.assertRaisesRegex(ValueError, f"not in the library: no .*{FOLDER}. Download {REPO} in /hf: the checkpoint goes to {FOLDER}"):
            self.start(str(self.root / FOLDER), "eng_Latn", "rus_Cyrl")
        self.assertEqual(self.calls, [])

    def test_a_line_of_before_names_no_folder_and_finds_the_library_s(self):
        """An autostart keeps the line it was saved with: the four words of before #228, and the cache it named. Its repository's folder
        is the library's all the same."""
        self.cached()
        folder = self.root / FOLDER
        self.put(folder)
        self.start(REPO, "eng_Latn", "rus_Cyrl")
        self.assertEqual(self.calls, self.loaded(folder.resolve()))

    def test_a_folder_that_is_there_must_be_whole_and_the_cache_does_not_stand_in_for_it(self):
        folder = self.root / FOLDER
        self.put(folder, ("config.json", "tokenizer_config.json", "pytorch_model.bin"))
        self.cached()
        with self.assertRaisesRegex(self.module.Incomplete, "no tokenizer: tokenizer.json or sentencepiece.bpe.model"):
            self.start(REPO, "eng_Latn", "rus_Cyrl", str(folder))
        self.assertEqual(self.calls, [])

    def test_a_folder_the_rule_does_not_give_the_repository_is_refused(self):
        other = self.root / "nllb-200-3.3B/facebook/default"
        self.put(other)
        with self.assertRaisesRegex(ValueError, "conflicts with folder"):
            self.start(REPO, "eng_Latn", "rus_Cyrl", str(other))
        self.assertEqual(self.calls, [])

    def test_a_folder_of_the_library_holds_its_files_itself(self):
        """A link in the folder is no file of its own, though it point into a cache's blobs."""
        snapshot = self.cached()
        folder = self.root / FOLDER
        self.put(folder)
        (folder / "tokenizer.json").unlink()
        (folder / "tokenizer.json").symlink_to(snapshot / "tokenizer.json")
        with self.assertRaisesRegex(self.module.Incomplete, "tokenizer.json links outside its folder"):
            self.start(REPO)
        self.assertEqual(self.calls, [])

    def test_a_link_to_nothing_is_an_empty_file(self):
        folder = self.root / FOLDER
        self.put(folder)
        (folder / "config.json").unlink()
        (folder / "config.json").symlink_to(Path("gone"))
        with self.assertRaisesRegex(self.module.Incomplete, "empty config.json"):
            self.start(REPO)

    def test_a_directory_of_the_operator_s_own_is_read_as_it_is(self):
        directory = self.home / "my nllb"
        self.put(directory)
        cell = self.start(str(directory))
        self.assertEqual(self.calls, self.loaded(directory.resolve()))
        self.assertEqual(cell.extra_health()["modelLayout"], "directory")

    def test_a_word_that_is_no_repository_is_refused(self):
        for word in ("nllb-200-distilled-600M", "facebook/nllb/600M", "facebook/.."):
            with self.subTest(word), self.assertRaisesRegex(ValueError, "neither a Hugging Face repository"):
                self.start(word)
        self.assertEqual(self.calls, [])

    def test_no_model_is_the_table_s_default(self):
        self.put(self.root / FOLDER)
        cell = self.start()
        self.assertEqual(cell.model_name, json.loads(CellFiles.named("nllb_models.json").read_text())["default"])
        self.assertEqual(self.calls, self.loaded((self.root / FOLDER).resolve()))


if __name__ == "__main__":
    unittest.main(verbosity=1)
