#!/usr/bin/env python3
"""Moonshine v2 cell — CPU-only speech recognition AND synthesis, one server.

Dual-role: the same cell answers as an ① recognizer and as a 🗣 voice, so
the voice app's LAN discovery lists it in both sections:

    GET  /health                     200 {"status":"ok","model":"moonshine-<lang>",
                                          "kinds":["asr","tts"]}
                                     | 503 {"status":"loading"} while warming
    POST /v1/audio/transcriptions    multipart: file=wav [, language]
                                     -> {"text": "..."}                    (STT)
    POST /v1/audio/speech            json: {"text": "…", "language": "ru"
                                            [, "voice": "piper_ru_RU-irina-medium"]}
                                     -> audio/wav 16-bit PCM mono          (TTS)
    GET  /v1/audio/voices?language=en   -> {"present": [...], "downloadable": [...]}

«kinds» is what makes the row appear in both sections; a client that predates
it still sees «model» and treats the cell as a recognizer, so deploying this
build never breaks an older client.

A cell holds at most MOONSHINE_TTS_CACHE voices (5 by default), dropping the
least recently used one past that — auditioning many voices cannot balloon the
process. Evicted voices stay on disk, so coming back to one is a local reload.

STT and TTS load independently and lazily: the recognizer is warmed at start,
a TTS voice loads on the first /v1/audio/speech for that language, so a
recognizer-only cell never pays the voice's memory.

Nothing is fetched (#310, the rule of #228: an engine downloads nothing by
itself). The recognizer of the cell's language is read from the caravan's
library, <model>/moonshine-ai/<build> under LLAMA_MODELS_DIR, by the table
moonshine_models.json beside this file — moonshine-voice 0.1.6's default model
of each language, every file with the size and the CRC32C moonshine's own
library carries (its authors publish no SHA-256). Until the library holds it,
the cache an install of before filled (~/.cache/moonshine_voice) is read, and
the log says which of the two it was. A model in neither is refused in words
that name the folder and the files to put there, never downloaded. The voices
are read from the library's moonshine-tts/moonshine-ai/default, else from that
cache's tts folder; a voice in neither is refused, never downloaded. NOT a voice clone — the
TTS speaks Moonshine's STOCK voice (the reference-cloning path in the package
is still rough); voice cloning stays on the xtts/f5/cosyvoice cells.

No GPU needed (medium-streaming-en beats Whisper Large V3 WER at 250M params;
~0.7 s for a 6 s clip on a laptop core).
Languages — STT: en es zh ja ko vi uk ar (NO Russian, keep whisper for RU);
TTS: 20 locales INCLUDING ru-ru and uk-ua, each as its voices are in the library.
Licensing (Moonshine's LICENSE since 2026-08-24): MIT for every streaming model and
every English one; the older non-streaming models of some languages stay under the
Moonshine Community License (free below $1M/yr revenue, registration required,
«Powered by Moonshine AI») — by default today the ko and uk ones. The voices carry
their own licences (Moonshine's core/moonshine-tts/data/README.md).

Usage: moonshine_server.py [port] [language]        # defaults: 8025 en
Setup: the package moonshine, installed on the machine from the controller's
/engines; run_moonshine.sh finds its venv and installs nothing (#420).
"""
# Annotations are not evaluated at import: the macOS client runs stock
# Python 3.9, where `str | None` in a signature is a TypeError the moment the
# def executes — the module never loads, the cell never listens, and the board
# just says it did not come up.
from __future__ import annotations

import base64
import gc
import io
import json
import os
import sys
import threading
import wave
from collections import OrderedDict
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cell_base import CellServer, Form, Recording   # noqa: E402

_lock = threading.Lock()
_transcriber = None
_tts_lock = threading.Lock()
# (locale tag, voice id) -> TextToSpeech, most-recently-used LAST. Each held
# voice costs ~180-275 MB of RSS, and a client that lets a user audition
# voices would otherwise grow the cell without bound — so the cache evicts
# its least-recently-used entry past TTS_CACHE_MAX. An evicted voice stays on
# disk; re-selecting it reloads from there, no CDN round trip.
_tts = OrderedDict()
TTS_CACHE_MAX = int(os.environ.get("MOONSHINE_TTS_CACHE", "5") or 5)

# our 2-letter codes -> Moonshine TTS locales (RU/UK available here even though
# the recognizer has no Russian)
TTS_LOCALE = {
    "en": "en-us", "ru": "ru-ru", "de": "de-de", "fr": "fr-fr", "es": "es-es",
    "it": "it-it", "ja": "ja-jp", "ko": "ko-kr", "zh": "zh-hans", "uk": "uk-ua",
    "tr": "tr-tr", "vi": "vi-vn", "pt": "pt-pt", "hi": "hi-in", "ar": "ar-msa",
    "nl": "nl-nl",
}


def log(msg):
    sys.stderr.write(msg + "\n")
    sys.stderr.flush()


class Crc32c:
    """The CRC32C of a file as moonshine's table writes it: base64 of the big-endian digest. Read with google_crc32c, the
    package moonshine's own downloader checks a fresh file with; where the engine's venv has none, the sum is not taken
    (`of` gives None) and the cell says so, rather than drawing an unchecked file as a checked one."""

    CHUNK = 1 << 20

    def __init__(self, module):
        self.module = module

    @classmethod
    def find(cls):
        try:
            import google_crc32c   # noqa: PLC0415 — the engine's venv may or may not carry it
        except ImportError:
            return cls(None)
        return cls(google_crc32c)

    def of(self, path):
        if self.module is None:
            return None
        checksum = self.module.Checksum()
        with open(path, "rb") as file:
            for chunk in iter(lambda: file.read(self.CHUNK), b""):
                checksum.update(chunk)
        return base64.b64encode(checksum.digest()).decode("ascii")


class MoonshineModels:
    """Where the recognizer of a language lies, read without the network (#310): the library's folder of its model, else
    the cache an install of before filled, each file held to its size — and to its CRC32C where the venv can take one —
    by the table moonshine_models.json. A language the table does not hold, and a model that is in neither place or is
    not whole there, are refused in words; nothing is downloaded."""

    TABLE = "moonshine_models.json"

    def __init__(self, environ, home, table=None, crc=None):
        self.environ = environ
        self.home = Path(home)
        self.table = table if table is not None else json.loads(Path(__file__).with_name(self.TABLE).read_text())
        self.root = Path(environ.get("LLAMA_MODELS_DIR") or self.home / "llama-model-cache").expanduser()
        self.crc = crc if crc is not None else Crc32c.find()

    def entry(self, lang):
        """The table's row of `lang`, as the controller picks it (rules::model_table, `ModelTable::pick`, #437): the row of the word as
        written, the default's for none, else of the word in any case where the table says so."""
        rows, said = self.table["rows"], lang or self.table["default"]
        row = next((row for row in rows if row["word"] == said), None)
        if row is None and self.table.get("any_case"):
            row = next((row for row in rows if row["word"].lower() == said.lower()), None)
        if row is None:
            raise ValueError(f"moonshine has no recognizer of {lang!r} here: {', '.join(row['word'] for row in rows)}"
                             f" — library: {self.root}")
        return row

    def folder(self, entry):
        """The library's folder of a model: <model>/<author>/<variant>, as its row of the table says (#437)."""
        return self.root / entry["model"] / entry["author"] / entry["variant"]

    def cache(self):
        """The cache moonshine's downloader fills: MOONSHINE_VOICE_CACHE, else platformdirs' user cache (XDG's on Linux)."""
        said = self.environ.get("MOONSHINE_VOICE_CACHE")
        if said:
            return Path(said).expanduser()
        try:
            import platformdirs   # noqa: PLC0415 — moonshine-voice's own dependency, absent outside its venv
            return Path(platformdirs.user_cache_dir("moonshine_voice"))
        except ImportError:
            return Path(self.environ.get("XDG_CACHE_HOME") or self.home / ".cache").expanduser() / "moonshine_voice"

    def before(self, entry):
        return self.cache() / "download.moonshine.ai" / "model" / entry["path"]

    def places(self, entry):
        return ((self.folder(entry), "library"), (self.before(entry), "cache of before"))

    def url(self, entry, name):
        return f"{self.table['base']}/{entry['path']}/{name}"

    def flaws(self, folder, entry):
        """What keeps `folder` from being the model whole: a file missing, of another size, of another CRC32C."""
        flaws = []
        for row in entry["files"]:
            path = folder / row["name"]
            if not path.is_file():
                flaws.append(f"{row['name']} is missing")
                continue
            size = path.stat().st_size
            if size != row["bytes"]:
                flaws.append(f"{row['name']} is {size} bytes, the table says {row['bytes']}")
                continue
            said = row["checksum"]
            if said["algorithm"] != "crc32c":
                flaws.append(f"{row['name']}: the table holds it to {said['algorithm']}, and a recognizer is checked by CRC32C")
                continue
            crc = self.crc.of(path)
            if crc is not None and crc != said["value"]:
                flaws.append(f"{row['name']}: CRC32C {crc}, the table says {said['value']}")
        return flaws

    def resolve(self, lang):
        """(folder, arch value, where) of `lang`'s recognizer: the library's folder when it is there, else the cache of before;
        refused in words when the one there is not whole, or neither is."""
        entry = self.entry(lang)
        arch = self.table["archs"][entry["arch"]]
        for place, where in self.places(entry):
            if not place.is_dir():
                continue
            flaws = self.flaws(place, entry)
            if flaws:
                raise ValueError(f"moonshine {lang}: the {where} folder {place} is not the model whole: {'; '.join(flaws)}"
                                 f" — put the files again (the cell fetches nothing); library folder: {self.folder(entry)}")
            return place, arch, where
        raise ValueError(self.missing(lang, entry))

    def missing(self, lang, entry):
        files = ", ".join(self.url(entry, row["name"]) for row in entry["files"])
        return (f"moonshine {lang}: its recognizer is not in the library or the cache of before "
                f"{self.before(entry)}: put its {len(entry['files'])} files into {self.folder(entry)} "
                f"(an agent with models.download: engine_weights_download, engine moonshine, language {lang}; or /models, Import, by link): {files}"
                f" — the cell fetches nothing")

    def checked(self):
        """How the files were held: to their CRC32C too, or to their size alone."""
        return "size and CRC32C" if self.crc.module is not None else "size alone (google_crc32c is not in the engine's venv)"


class MoonshineVoices:
    """Where moonshine's voices are read from, without the network (#310): the library's folder of them, else the tts folder
    of the cache an install of before filled. A voice that is not there is refused with the voices that are; nothing is
    fetched. The engine's own words (moonshine-voice 0.1.6: TextToSpeech is configured by its setters, models_from(root)
    reads a root without downloading) are its API's."""

    def __init__(self, models):
        self.models = models
        self.library = models.root / models.table["voices"]
        self.cache = models.cache() / "download.moonshine.ai" / "tts"

    def root(self):
        """(root, where): the library's folder when it is there, else the cache of before; refused in words when neither is."""
        for root, where in self.places():
            if root.is_dir():
                return root, where
        raise ValueError(self.missing())

    def places(self):
        return ((self.library, "library"), (self.cache, "cache of before"))

    def missing(self):
        return (f"moonshine has no voices here: put them into {self.library} "
                f"(an agent with models.download: engine_weights_download, engine moonshine, locale and voice) — the cell fetches none; "
                f"cache of before: {self.cache}")

    @staticmethod
    def normal(tag):
        return str(tag).replace("_", "-").lower()

    @classmethod
    def locale(cls, code):
        """The requested locale and the cell's default for its language."""
        requested = cls.normal(code or "en")
        wanted = TTS_LOCALE.get(requested.split("-")[0])
        if wanted is None:
            raise ValueError(f"no TTS voice for language '{code}'")
        return requested, wanted

    def tag(self, code, root):
        """The engine's own spelling of the language `code` speaks in, among the languages it reads under `root`."""
        requested, wanted = self.locale(code)
        from moonshine_voice.download import list_tts_languages   # noqa: PLC0415 — the engine's venv
        known = list(list_tts_languages(root_path=str(root)) or [])
        for locale in (requested, wanted):
            for tag in known:
                if self.normal(tag) == locale:
                    return tag
        prefix = wanted.split("-")[0]
        for tag in known:
            if self.normal(tag).split("-")[0] == prefix:
                return tag
        raise ValueError(f"moonshine reads no voice language {wanted!r} under {root}: "
                         f"{', '.join(map(str, known)) or 'none'} — library folder: {self.library}")

    def listing(self, code):
        """{"present", "downloadable", "library"}: the voices of `code` under the root read, and those that are not there —
        «downloadable» in the engine's word, which this cell never downloads."""
        root, _ = self.root()
        from moonshine_voice.download import list_tts_voices   # noqa: PLC0415
        said = list_tts_voices(self.tag(code, root), root_path=str(root)) or {}
        return {"present": list(said.get("present") or []), "downloadable": list(said.get("downloadable") or []),
                "library": str(root), "fetches": False}

    def load(self, code, voice):
        """The engine's voice of `code` (`voice`, or the language's own), loaded from the root without downloading."""
        root, where = self.root()
        tag = self.tag(code, root)
        from moonshine_voice.download import list_tts_voices   # noqa: PLC0415
        present = list((list_tts_voices(tag, root_path=str(root)) or {}).get("present") or [])
        if voice and voice not in present:
            raise ValueError(f"voice {voice!r} of {tag} is not in {root}: {', '.join(present) or 'no voice of it'} — the cell fetches none")
        if not present:
            raise ValueError(f"no voice of {tag} in {root} — put its voices there; the cell fetches none")
        from moonshine_voice.tts import TextToSpeech   # noqa: PLC0415
        tts = TextToSpeech().language(tag)
        if voice:
            tts = tts.voice(voice)
        try:
            tts = tts.models_from(str(root)).load()
        except Exception as exc:  # noqa: BLE001 — the engine's own error, said with what is there
            raise ValueError(f"moonshine tts {tag}{' ' + voice if voice else ''} did not load from {root}: {exc}"
                             f" — voices there: {', '.join(present)}") from exc
        log(f"moonshine tts[{tag}{' ' + voice if voice else ''}] ready from the {where}: {root}")
        return tts


class MoonshineCell(CellServer):
    """Recognition and synthesis in one cell, loaded independently.

    `kinds` is what puts the row in both sections of a LAN client's list; a
    client predating it still reads `model` and treats the cell as a
    recognizer, so shipping this never broke an older one.
    """
    default_port = 8025
    engine = "moonshine"
    kinds = ["asr", "tts"]

    @property
    def language(self):
        return (self.args[0] if self.args else "en").lower()

    @property
    def model_name(self):
        return f"moonshine-{self.language}"

    def extra_health(self):
        return {"langs": [self.language]}

    def load(self):
        global _transcriber
        models = MoonshineModels(os.environ, Path.home())
        folder, arch, where = models.resolve(self.language)
        from moonshine_voice.moonshine_api import ModelArch
        from moonshine_voice.transcriber import Transcriber
        _transcriber = Transcriber(str(folder), ModelArch(arch))
        log(f"moonshine[{self.language}] ready on :{self.port} from the {where}: {folder} (files held to {models.checked()})")

    def ready_required(self, path):
        # Synthesis does not wait for the recognizer: the two load
        # independently, and a voice request answered with "model loading"
        # would make the cell look less capable than it is.
        return not path.endswith("/speech")

    def handle_get(self, path, query):
        if not path.endswith("/voices"):
            return None
        lang = "en"
        for kv in query.split("&"):
            if kv.startswith("language="):
                lang = kv.split("=", 1)[1]
        try:
            return 200, json.dumps(_voices().listing(lang)).encode(), "application/json"
        except ValueError as e:
            return 400, json.dumps({"error": str(e)}).encode(), "application/json"

    def handle(self, body, headers, path):
        if path.endswith("/speech"):                      # ---- TTS ----
            try:
                req = json.loads(body.decode("utf-8") or "{}")
            except Exception:  # noqa: BLE001
                return 400, json.dumps({"error": "need json {text, language}"}).encode(), "application/json"
            text = (req.get("text") or "").strip()
            if not text:
                return 400, json.dumps({"error": "need json {text, language}"}).encode(), "application/json"
            try:
                samples, sr = _synthesize(text, req.get("language") or "en",
                                          req.get("voice"))
            except ValueError as e:
                return 400, json.dumps({"error": str(e)}).encode(), "application/json"
            return 200, _wav_bytes(samples, sr), "audio/wav"

        if _transcriber is None:                          # ---- STT ----
            return 503, json.dumps({"error": "model loading"}).encode(), "application/json"
        raw = Form(body, headers.get("Content-Type", "")).file()
        if not raw:
            return 400, json.dumps({"error": "need multipart file: a recording"}).encode(), "application/json"
        # WAV or anything ffmpeg reads; a recording it cannot read is the reader's refusal, with its status.
        rec = Recording.decode(raw)
        with _lock:                          # one CPU inference at a time
            res = _transcriber.transcribe_without_streaming(list(rec.samples), rec.rate)
        text = " ".join(
            l.text for l in (getattr(res, "lines", None) or [])).strip()
        return 200, json.dumps({"text": text}).encode(), "application/json"


def _voices():
    """The voices as this start's environment places the library: a few paths and the table, made where they are asked."""
    return MoonshineVoices(MoonshineModels(os.environ, Path.home()))


def _synthesize(text: str, lang: str, voice: str | None = None):
    """(samples, sample_rate) with a STOCK voice of `lang`. `voice` picks one of
    the language's voices (60+ for English, 4 for Russian — see
    GET /v1/audio/voices); None = the language default. Each (language, voice)
    is loaded from the library on first use — never downloaded — and then kept."""
    requested, default = MoonshineVoices.locale(lang)
    vid = (voice or "").strip() or None
    key = (requested if "-" in requested else default, vid)
    with _tts_lock:
        tts = _tts.get(key)
        if tts is None:
            tts = _voices().load(lang, vid)
            _tts[key] = tts
            while len(_tts) > max(1, TTS_CACHE_MAX):
                (old_tag, old_vid), dead = _tts.popitem(last=False)
                # close() releases the voice's runtime sessions. Dropping the
                # reference alone does NOT give the memory back — measured:
                # 16 evictions without it still grew the process by ~300 MB.
                try:
                    dead.close()
                except Exception as exc:  # noqa: BLE001
                    log(f"moonshine tts close failed: {exc}")
                del dead
                gc.collect()
                log(f"moonshine tts[{old_tag}{' ' + old_vid if old_vid else ''}]"
                     f" evicted ({len(_tts)}/{TTS_CACHE_MAX} held)")
        else:
            _tts.move_to_end(key)                # keep the freshly used one
        return tts.synthesize(str(text))


def _wav_bytes(samples, sr: int) -> bytes:
    buf = io.BytesIO()
    wf = wave.open(buf, "wb")
    wf.setnchannels(1)
    wf.setsampwidth(2)
    wf.setframerate(int(sr))
    wf.writeframes(b"".join(
        int(max(-1.0, min(1.0, float(s))) * 32767).to_bytes(2, "little",
                                                            signed=True)
        for s in samples))
    wf.close()
    return buf.getvalue()


if __name__ == "__main__":
    MoonshineCell().serve()
