#!/usr/bin/env python3
"""moonshine reads its models from the caravan's library and fetches nothing (#310, the rule of #228).

A moonshine cell (engines/moonshine/moonshine_server.py) is loaded as a scout lays it — the server, cell_base.py and moonshine_models.json side by
side in a $HOME — with no network: a socket that would connect fails the test, and the engine's own downloader
(moonshine_voice.get_model_for_language, download_tts_assets) fails it too. The engine is a stand-in that writes down what it was asked.

Pinned, each with its negative:
  - the recognizer of the cell's language is read from the library's <model>/moonshine-ai/<build> under LLAMA_MODELS_DIR, with the arch
    of the table; the downloader is never asked;
  - a language whose model is not in the library is refused in words that name the folder and the files to put there, and a cell of
    another language whose model is there loads all the same;
  - until the library holds it, the cache an install of before filled is read, and the log says which of the two was;
  - a file of another size, or of another CRC32C where the venv can take one, is refused with its name and both figures; without
    google_crc32c the size alone is held, and the log says so;
  - a language the table does not hold is refused with the languages it does; a language is picked as the controller picks it
    (rules::model_table, #437): the word as written, the default's for none, the word in any case where the table says so;
  - the voices are read from the library's moonshine-tts folder, else the cache of before, through models_from with no download; a voice
    that is not there is refused with the ones that are; none anywhere is refused before the engine is asked;
  - the table: every language the cell form offers (the `table` of the runner's registry row, which the form reads since #440), an
    arch the engine knows, the files of a streaming or a plain model, sizes and CRC32C
    in moonshine's form; the server never names the downloader;
  - the table's rows, by sample (a language, a voice of a locale): each names its checksum's algorithm and a source that says where and on
    what date its numbers were read (#352);
  - a voice asked by its locale (en-gb) is read in that locale, not in its language's default;
  - the cell reads its files at the places of scripts/fixtures/moonshine-places.json, the same table the controller's import of #352
    puts them by.

Run: python3 scripts/test_moonshine_library.py
"""
import base64
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import types
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from _cell_files import CellFiles  # noqa: E402
from _contract import Contract  # noqa: E402

TABLE = json.loads(CellFiles.named("moonshine_models.json").read_text())


def language_row(lang):
    """The table's row of `lang` (#437: the rows of a package's table of models, each by the word its field takes)."""
    return next(row for row in TABLE["rows"] if row["word"] == lang)


class Crc32cStandIn:
    """google_crc32c, as small as a test needs: the real CRC-32C (Castagnoli, reflected 0x82F63B78) of what it is given."""

    TABLE = []
    for byte in range(256):
        crc = byte
        for _ in range(8):
            crc = (crc >> 1) ^ 0x82F63B78 if crc & 1 else crc >> 1
        TABLE.append(crc)

    class Checksum:
        def __init__(self):
            self.crc = 0xFFFFFFFF

        def update(self, data):
            for byte in data:
                self.crc = Crc32cStandIn.TABLE[(self.crc ^ byte) & 0xFF] ^ (self.crc >> 8)

        def digest(self):
            return (self.crc ^ 0xFFFFFFFF).to_bytes(4, "big")

    @classmethod
    def of(cls, data):
        checksum = cls.Checksum()
        checksum.update(data)
        return base64.b64encode(checksum.digest()).decode("ascii")


class MoonshineLibrary(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory(prefix="caravan-moonshine-")
        self.addCleanup(scratch.cleanup)
        self.home = Path(scratch.name).resolve()
        self.root = self.home / "the library"
        self.cache = self.home / "cache of before"
        for name in ("moonshine_server.py", "cell_base.py", "moonshine_models.json"):
            shutil.copyfile(CellFiles.named(name), self.home / name)
        sys.path.insert(0, str(self.home))
        self.addCleanup(sys.path.remove, str(self.home))
        sys.modules.pop("moonshine_server", None)
        self.calls, self.logged = [], []
        engine = types.ModuleType("moonshine_voice")
        engine.get_model_for_language = self.fail_network
        engine.list_tts_voices = self.fail_network     # the old top-level listing is no way of the cell's any more
        transcriber = types.ModuleType("moonshine_voice.transcriber")
        transcriber.Transcriber = self.transcriber
        api = types.ModuleType("moonshine_voice.moonshine_api")
        api.ModelArch = lambda value: ("ModelArch", value)
        download = types.ModuleType("moonshine_voice.download")
        download.download_tts_assets = self.fail_network
        download.list_tts_languages = lambda root_path=None: ["en_us", "ru_ru", "de_de"]
        download.list_tts_voices = self.voices_listing
        tts = types.ModuleType("moonshine_voice.tts")
        tts.TextToSpeech = self.text_to_speech()
        self.present = {"en_us": ["kokoro_af_heart"], "ru_ru": ["piper_ru_RU-irina-medium"]}
        for fixture in (
            patch.dict(sys.modules, {"moonshine_voice": engine, "moonshine_voice.transcriber": transcriber,
                                     "moonshine_voice.moonshine_api": api, "moonshine_voice.download": download,
                                     "moonshine_voice.tts": tts, "google_crc32c": None, "platformdirs": None}),
            patch.dict(os.environ, {"HOME": str(self.home), "LLAMA_MODELS_DIR": str(self.root),
                                    "MOONSHINE_VOICE_CACHE": str(self.cache)}, clear=True),
            patch.object(socket, "create_connection", self.fail_network),
            patch.object(Path, "home", classmethod(lambda cls: self.home)),
        ):
            fixture.start()
            self.addCleanup(fixture.stop)
        import moonshine_server
        self.module = moonshine_server
        self.addCleanup(sys.modules.pop, "moonshine_server", None)
        patcher = patch.object(self.module, "log", self.logged.append)
        patcher.start()
        self.addCleanup(patcher.stop)

    def fail_network(self, *_args, **_kwargs):
        self.fail("moonshine reached for the network or for its own downloader")

    def transcriber(self, path, arch):
        self.calls.append(("Transcriber", path, arch))
        return object()

    def voices_listing(self, tag, root_path=None, **_):
        self.calls.append(("voices", tag, root_path))
        return {"present": self.present.get(tag, []), "downloadable": ["kokoro_am_adam"]}

    def text_to_speech(self):
        calls = self.calls

        class TextToSpeech:
            def __init__(self, *args, **kwargs):
                if args or kwargs:
                    raise TypeError("TextToSpeech() no longer takes constructor arguments.")
                self.said = {}

            def language(self, tag):
                self.said["language"] = tag
                return self

            def voice(self, voice):
                self.said["voice"] = voice
                return self

            def models_from(self, directory, *, download=False):
                if download:
                    raise AssertionError("the cell asked the engine to download")
                self.said["root"] = directory
                return self

            def load(self):
                calls.append(("TextToSpeech", dict(self.said)))
                return self

            def synthesize(self, text):
                return [0.0, 0.5], 24000

        return TextToSpeech

    def put(self, folder, lang, *, wrong="", content=None):
        """The files of `lang`'s model in `folder`, each of its table's size (sparse: no bytes written); `wrong` one a byte short."""
        folder.mkdir(parents=True)
        for file_row in language_row(lang)["files"]:
            path = folder / file_row["name"]
            if content is not None:
                path.write_bytes(content[file_row["name"]])
                continue
            with open(path, "wb") as file:
                file.truncate(file_row["bytes"] - (1 if file_row["name"] == wrong else 0))
        return folder

    def library(self, lang):
        model, build = language_row(lang)["path"].split("/")[:2]
        return self.root / model / "moonshine-ai" / build

    def before(self, lang):
        return self.cache / "download.moonshine.ai" / "model" / language_row(lang)["path"]

    def load(self, lang):
        cell = self.module.MoonshineCell(["8025", lang])
        cell.load()
        return cell

    def test_explicit_synthesis_locales_use_their_own_cached_voices(self):
        self.module._voices().library.mkdir(parents=True)
        self.present["en_gb"] = ["piper_en_GB-alba-medium"]
        download = sys.modules["moonshine_voice.download"]
        with patch.object(download, "list_tts_languages", return_value=["en_us", "en_gb"]):
            self.module._synthesize("Hello", "en", None)
            self.module._synthesize("Hello", "en-gb", None)
            self.module._synthesize("Hello", "en-US", None)
        self.assertEqual([call[1]["language"] for call in self.calls if call[0] == "TextToSpeech"], ["en_us", "en_gb"])

    def test_offline_the_recognizer_comes_from_the_library_with_its_arch(self):
        folder = self.put(self.library("en"), "en")
        self.load("en")
        self.assertEqual(self.calls, [("Transcriber", str(folder), ("ModelArch", 5))])
        self.assertIn(f"from the library: {folder}", self.logged[-1])
        self.assertIn("size alone (google_crc32c is not in the engine's venv)", self.logged[-1], "the check made, named")
        folder = self.put(self.library("uk"), "uk")
        self.load("uk")
        self.assertEqual(self.calls[-1], ("Transcriber", str(folder), ("ModelArch", 1)), "a plain model: its own arch, BASE")

    def test_the_cell_reads_its_files_where_the_controller_s_import_puts_them(self):
        places = json.loads((ROOT / "scripts/fixtures/moonshine-places.json").read_text())
        models = self.module.MoonshineModels(os.environ, self.home)
        for lang, folder in places["recognizers"].items():
            self.assertEqual(models.folder(models.entry(lang)), self.root / folder, lang)
        voices = self.module._voices()
        self.assertEqual(voices.library, self.root / places["voices"])
        for name, place in places["voice files"].items():
            self.assertEqual(voices.library / name, self.root / place, "the engine reads a voice's file at its table path under the root")
        folder = self.put(self.root / places["recognizers"]["en"], "en")
        self.load("en")
        self.assertEqual(self.calls[-1], ("Transcriber", str(folder), ("ModelArch", 5)))

    def test_a_model_not_in_the_library_is_refused_in_words_and_never_downloaded(self):
        with self.assertRaises(ValueError) as said:
            self.load("es")
        words = str(said.exception)
        self.assertIn(f"put its 8 files into {self.library('es')}", words)
        self.assertIn(f"cache of before {self.before('es')}", words)
        self.assertIn("https://download.moonshine.ai/model/small-streaming-es/quantized_26_08_24/decoder_kv.ort", words)
        self.assertIn("engine_weights_download, engine moonshine, language es", words, "the agent's tool that imports it")
        self.assertIn("the cell fetches nothing", words)
        self.assertEqual(self.calls, [], "negative: the engine was not asked, and nothing downloaded")

    def test_a_language_missing_from_the_library_does_not_stop_another(self):
        self.put(self.library("en"), "en")
        with self.assertRaises(ValueError) as said:
            self.load("ja")
        words = str(said.exception)
        for part in ("moonshine ja", "its recognizer is not in the library", str(self.library("ja")), str(self.before("ja"))):
            self.assertIn(part, words)
        self.load("en")
        self.assertEqual([call[0] for call in self.calls], ["Transcriber"], "the language that is there loads all the same")

    def test_the_cache_of_before_is_read_until_the_library_holds_the_model_and_the_log_says_so(self):
        before = self.put(self.before("vi"), "vi")
        self.load("vi")
        self.assertEqual(self.calls[-1][1], str(before))
        self.assertIn(f"from the cache of before: {before}", self.logged[-1])
        library = self.put(self.library("vi"), "vi")
        self.load("vi")
        self.assertEqual(self.calls[-1][1], str(library), "the library wins once it holds the model")

    def test_a_file_of_another_size_is_refused_with_both_figures(self):
        self.put(self.library("en"), "en", wrong="encoder.ort")
        with self.assertRaisesRegex(ValueError, r"encoder\.ort is 94705335 bytes, the table says 94705336.*put the files again"):
            self.load("en")
        shutil.rmtree(self.library("en"))
        self.put(self.library("en"), "en")
        (self.library("en") / "tokenizer.bin").unlink()
        with self.assertRaisesRegex(ValueError, r"the library folder .* is not the model whole: tokenizer\.bin is missing"):
            self.load("en")
        self.assertEqual(self.calls, [])

    def test_crc32c_is_held_where_the_venv_can_take_it(self):
        data = {"a.ort": b"moonshine", "b.json": b"{}"}
        table = {**TABLE, "default": "xx", "rows": [{
            "word": "xx", "label": "xx", "model": "tiny-xx", "author": "moonshine-ai", "variant": "quantized",
            "path": "tiny-xx/quantized/tiny-xx", "arch": "TINY", "files": [
                {"name": name, "bytes": len(raw), "checksum": {"algorithm": "crc32c", "value": Crc32cStandIn.of(raw)}, "source": "test"}
                for name, raw in data.items()]}]}
        root = self.root / "tiny-xx/moonshine-ai/quantized"
        root.mkdir(parents=True)
        for name, raw in data.items():
            (root / name).write_bytes(raw)
        crc = self.module.Crc32c(Crc32cStandIn)
        models = self.module.MoonshineModels(os.environ, self.home, table=table, crc=crc)
        self.assertEqual(models.resolve("xx"), (root, 0, "library"))
        self.assertEqual(models.checked(), "size and CRC32C")
        (root / "a.ort").write_bytes(b"moonshinf")
        with self.assertRaisesRegex(ValueError, r"a\.ort: CRC32C \S+, the table says " + re.escape(Crc32cStandIn.of(b"moonshine"))):
            models.resolve("xx")
        self.assertEqual(Crc32cStandIn.of(b"123456789"), base64.b64encode(bytes.fromhex("e3069283")).decode(),
                         "the stand-in is CRC-32C itself: its check value of «123456789»")

    def test_a_language_the_table_does_not_hold_is_refused_with_those_it_does(self):
        with self.assertRaisesRegex(ValueError, r"no recognizer of 'ru' here: en, es, zh, ja, ko, vi, uk, ar"
                                    f" — library: {re.escape(str(self.root))}"):
            self.load("ru")

    def test_a_language_is_picked_as_the_controller_picks_it(self):
        models = self.module.MoonshineModels(os.environ, self.home)
        self.assertEqual(models.entry("es")["word"], "es")
        self.assertEqual(models.entry("")["word"], TABLE["default"], "no word: the table's default")
        self.assertEqual(models.entry("KO")["word"], "ko", "the word in another case, where the table says any_case")
        strict = self.module.MoonshineModels(os.environ, self.home, table={**TABLE, "any_case": False})
        with self.assertRaisesRegex(ValueError, r"no recognizer of 'KO' here"):
            strict.entry("KO")

    def test_acceptance_tool_prepares_each_scenario_and_reads_only_local_metadata(self):
        self.put(self.library("en"), "en")
        voice_root = self.root / TABLE["voices"]
        voice_root.mkdir(parents=True)
        manifests = self.home / "manifests"
        manifests.mkdir()
        (manifests / "en.json").write_text(json.dumps({"groups": [{"files": [{"name": "en_us/test.onnx"}]}]}))
        plan = subprocess.run(
            [sys.executable, str(ROOT / "scripts/voice_acceptance.py"), "--library", str(self.root),
             "--second-language", "ja", "--moonshine-cache", str(self.cache), "--voice-manifests", str(manifests)],
            check=True, capture_output=True, text=True,
        ).stdout
        self.assertEqual([line.split()[1] for line in plan.splitlines() if line.startswith("## ")],
                         ["moonshine-en", "moonshine-ja", "voice-clone-xtts", "voice-clone-cosyvoice", "voice-clone-f5"],
                         "the voice clone's engines in the order of its table's rows (#518)")
        self.assertIn("Weights: coqui/XTTS-v2 at 6c2b0d75eae4b7047358e3b6bd9325f857d43f77", plan)
        self.assertIn("Weights: charactr/vocos-mel-24khz at 0feb3fdd929bcd6649e0e7c5a688cf7dd012ef21", plan, "F5's vocoder, its own place")
        self.assertIn("(engine_weights_download, engine voice-clone, model f5)", plan, "the import that brings a missing set")
        self.assertEqual(plan.count("  folder of before: "), 1, "CosyVoice2's alone")
        self.assertIn(f"Recognizer file preflight: library: {self.library('en')}", plan)
        self.assertIn(f"put its 8 files into {self.library('ja')}", plan)
        self.assertIn(f"cache of before {self.before('ja')}", plan)
        self.assertIn("Synthesis files missing or empty: en_us/test.onnx", plan)
        self.assertIn("Unknown until a voice is selected", plan)
        self.assertIn("Without ref_text, expected HTTP 400", plan)
        self.assertIn('"$CELL_URL/v1/audio/transcriptions"', plan)
        self.assertIn('"$CELL_URL/v1/audio/speech"', plan)

    def test_voices_come_from_the_library_through_models_from_without_downloading(self):
        root = self.root / TABLE["voices"]
        root.mkdir(parents=True)
        samples, rate = self.module._synthesize("Привет", "ru", "piper_ru_RU-irina-medium")
        self.assertEqual((samples, rate), ([0.0, 0.5], 24000))
        self.assertEqual(self.calls[-1], ("TextToSpeech", {"language": "ru_ru", "voice": "piper_ru_RU-irina-medium", "root": str(root)}),
                         "the engine's own spelling of the language, the voice, the library's root — no download asked")
        self.assertEqual(self.module._voices().listing("en"), {"present": ["kokoro_af_heart"], "downloadable": ["kokoro_am_adam"],
                                                                "library": str(root), "fetches": False})

    def test_a_voice_that_is_not_there_is_refused_with_those_that_are(self):
        (self.root / TABLE["voices"]).mkdir(parents=True)
        with self.assertRaisesRegex(ValueError, r"voice 'kokoro_am_adam' of en_us is not in .*: kokoro_af_heart — the cell fetches none"):
            self.module._synthesize("Hello", "en", "kokoro_am_adam")
        with self.assertRaisesRegex(ValueError, r"no voice of de_de in .* the cell fetches none"):
            self.module._synthesize("Hallo", "de", None)
        self.assertNotIn("TextToSpeech", [call[0] for call in self.calls], "negative: the engine was never asked to load one")

    def test_no_voices_anywhere_is_refused_before_the_engine_is_asked(self):
        with self.assertRaisesRegex(ValueError, r"moonshine has no voices here: put them into .*moonshine-tts/moonshine-ai/default"):
            self.module._synthesize("Hello", "en", None)
        (self.cache / "download.moonshine.ai" / "tts").mkdir(parents=True)
        self.module._synthesize("Hello", "en", None)
        self.assertEqual(self.calls[-1][1]["root"], str(self.cache / "download.moonshine.ai" / "tts"), "the cache of before, until then")
        self.assertEqual(self.calls[0][0], "voices")


class MoonshineTable(unittest.TestCase):
    """The table itself: what a cell is held to."""

    def test_every_language_the_cell_form_offers_has_its_model(self):
        """The cell form offers the rows of the `table` of Moonshine's registry row (issue #440; scripts/test_js_form.py pins the rows
        it draws from it): the registry row as the program builds it from this file, which contract/controller.json freezes and the
        program is held to (rust/crates/admin/tests/contract.rs). Until #440 the form kept a list of the languages of its own, and this
        test held that copy to the table."""
        row = next(runner for runner in Contract.table("controller")["runners"] if runner["id"] == "moonshine")
        offered = [(entry["word"], entry["path"]) for entry in row["table"]["rows"]]
        folders = [(entry["word"], f"{entry['model']}/{entry['author']}/{entry['variant']}") for entry in TABLE["rows"]]
        self.assertEqual(offered, folders, "the form's languages, in the table's order, each on its folder of the library "
                                           "(<model>/<author>/<variant>, #352), and no other")

    def test_each_model_is_an_arch_the_engine_knows_and_its_files_are_whole(self):
        streaming = ["adapter.ort", "cross_kv.ort", "decoder_kv.ort", "encoder.ort", "frontend.model.ort", "frontend.weights.ort",
                     "streaming_config.json", "tokenizer.bin"]
        plain = ["decoder_model_merged.ort", "encoder_model.ort", "tokenizer.bin"]
        for entry in TABLE["rows"]:
            with self.subTest(entry["word"]):
                self.assertIn(entry["arch"], TABLE["archs"])
                names = [file["name"] for file in entry["files"]]
                self.assertEqual(names, streaming if "STREAMING" in entry["arch"] else plain)
                for file in entry["files"]:
                    self.assertGreater(file["bytes"], 0)
                    self.assertEqual(file["checksum"]["algorithm"], "crc32c", "moonshine's own sum of a model file")
                    self.assertEqual(len(base64.b64decode(file["checksum"]["value"], validate=True)), 4, "a CRC32C in moonshine's base64 form")
                    self.assertEqual(file["source"], "moonshine-v0.1.6")
                model, build = entry["path"].split("/")[:2]
                self.assertEqual((entry["model"], entry["author"], entry["variant"]), (model, "moonshine-ai", build),
                                 "its library folder is the path's model and build, by its author (#352)")
        self.assertEqual(sum(file["bytes"] for file in language_row("en")["files"]), 269306511, "English's default, 269 MB")

    def test_rows_name_their_algorithm_and_a_dated_source_by_sample(self):
        sources = TABLE["sources"]
        for key, source in sources.items():
            self.assertRegex(source["date"], r"^\d{4}-\d{2}-\d{2}$", key)
            self.assertTrue(source["from"].startswith("https://"), key)
            self.assertTrue(source["how"], key)
        for file in language_row("ja")["files"]:
            self.assertEqual((file["checksum"]["algorithm"], file["source"]), ("crc32c", "moonshine-v0.1.6"), file)
        voices = TABLE["voice_assets"]
        for locale, voice in (("en-us", "kokoro_af_heart"), ("en-us", "piper_en_US-amy-low"), ("ru-ru", "piper_ru_RU-irina-medium")):
            names = voices["locales"][locale][voice]
            self.assertTrue(names, voice)
            for name in names:
                with self.subTest(voice=voice, name=name):
                    row = voices["files"][name]
                    self.assertGreater(row["bytes"], 0)
                    self.assertEqual(row["checksum"]["algorithm"], "md5")
                    self.assertRegex(row["checksum"]["value"], r"^[0-9a-f]{32}$")
                    self.assertIn(row["source"], sources)
        shared = set(voices["locales"]["en-us"]["kokoro_af_heart"]) & set(voices["locales"]["en-us"]["piper_en_US-amy-low"])
        self.assertIn("en_us/dict_filtered_heteronyms.tsv", shared, "two voices of a locale share its g2p files")
        self.assertFalse([voice for choices in voices["locales"].values() for voice in choices
                          if not voice.startswith(("kokoro_", "piper_"))], "stock voices only: no ZipVoice clone")

    def test_the_server_never_names_the_downloader(self):
        server = CellFiles.named("moonshine_server.py").read_text()
        code = "\n".join(line for line in server.splitlines() if not line.lstrip().startswith("#"))
        self.assertNotIn("get_model_for_language(", code)
        self.assertNotIn("download_tts_assets", code)
        self.assertNotIn("download=True", code)


if __name__ == "__main__":
    unittest.main()
