#!/usr/bin/env python3
"""OpenAI-compatible faster-whisper server for a voice app's --asr-endpoint.

Serves POST /v1/audio/transcriptions (multipart wav -> {"text": ...}) on your GPU.

The skeleton — argv, the port, the loading thread, /health with its required
fields, and the rule that a failure never answers success — lives in
cell_base.CellServer, and so does the reading of a multipart form (cell_base.Form).
This cell opens a complete local CTranslate2 folder and handles transcription.

Setup: the package whisper (engine.toml beside this file), which the machine's
scout installs into ~/engines/whisper/<version>; stage the model with the
caravan's /hf, then
    bash run_whisper.sh 8000 large-v3     # puts cuDNN and cuBLAS on the library path
"""
import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cell_base import CellServer, Form   # noqa: E402


class WhisperFiles:
    """Resolve a saved size or an explicit directory without consulting the Hub: a size is its CTranslate2 folder of the library,
    <name>/<author>/default, which /hf downloads. No Hub cache stands in for a folder that is not there (#436): neither the library's
    whisper/ of before #228 nor the Hub's own under ~/.cache."""

    def __init__(self, environ, home):
        self.root = Path(environ.get("LLAMA_MODELS_DIR") or home / "llama-model-cache").expanduser()
        self.catalog = json.loads(Path(__file__).with_name("whisper_models.json").read_text())

    @staticmethod
    def exists(path):
        return path.exists() or path.is_symlink()

    def check(self, folder):
        if not folder.is_dir():
            raise ValueError(f"Whisper model folder is missing or invalid: {folder}")
        vocabulary = [name for name in self.catalog["vocabulary"] if self.exists(folder / name)]
        if len(vocabulary) != 1:
            raise ValueError(f"Whisper model {folder}: expected exactly one of {', '.join(self.catalog['vocabulary'])}")
        optional = [name for name in self.catalog["optional"] if self.exists(folder / name)]
        for name in self.catalog["required"] + vocabulary + optional:
            path = folder / name
            if not path.is_file() or not path.stat().st_size:
                raise ValueError(f"Whisper model {folder}: missing or empty {name}")
            # A folder of the library holds its files itself: a link is none of
            # them. Hard links still belong to the folder.
            if path.is_symlink():
                raise ValueError(f"Whisper model {folder}: {name} links outside its allowed files")
        return folder

    def resolve(self, selection, preferred=""):
        if "/" in selection:
            return self.check(Path(selection).resolve())
        size = selection or self.catalog["default"]
        row = next((row for row in self.catalog["rows"] if row["word"] == size), None)
        if row is None:
            raise ValueError(f"Unsupported Whisper size: {size}")
        repo = row["repo"]
        author, name = repo.split("/")
        relative = Path(name, author, row["variant"])
        folder = Path(preferred) if preferred else self.root / relative
        if folder.absolute() != (self.root / relative).absolute():
            raise ValueError(f"Whisper model {repo} conflicts with folder {folder}")
        if not self.exists(folder):
            raise ValueError(f"Whisper model {repo} is missing: {folder}. Download the CTranslate2 model in /hf.")
        if folder.resolve() != self.root.resolve() / relative:
            raise ValueError(f"Whisper model folder points outside its location: {folder}")
        return self.check(folder.resolve())


class WhisperCell(CellServer):
    default_port = 8000
    engine = "faster-whisper"
    # "asr" is the job, "stt.whisper" the engine behind it. Both, because a
    # consumer choosing by job must not have to know engines, and one that
    # already matches on "stt.whisper" keeps working.
    kinds = ["asr", "stt.whisper"]

    @property
    def model_name(self):
        return self.args[0] if self.args else ""

    def load(self):
        os.environ["HF_HUB_OFFLINE"] = "1"
        preferred = self.args[1] if len(self.args) > 1 else ""
        folder = WhisperFiles(os.environ, Path.home()).resolve(self.model_name, preferred)
        from faster_whisper import WhisperModel
        self.state["phase"] = "loading"
        self.log(f"whisper: loading {folder} on CUDA …")
        self.model = WhisperModel(str(folder), device="cuda", compute_type="float16", local_files_only=True)

    def handle(self, body, headers, path):
        form = Form(body, headers.get("Content-Type", ""))
        wav = form.file()
        lang = form.field("language")
        task = form.field("task")             # "translate" -> whisper any->en
        # WHEN each word was said. A live transcriber re-runs this on a growing
        # buffer and, once a sentence has settled, wants to drop the audio it
        # already covered — which it can only do if it knows where that sentence
        # ended in TIME. Without it the buffer keeps growing and every request
        # re-transcribes the whole thing from the top: a 30 s phrase costs
        # thirty ever-longer passes instead of thirty short ones.
        #
        # Off unless asked. Word timestamps cost an extra alignment pass, and
        # the answer for everyone who does not ask stays byte-for-byte what it
        # was — this endpoint has LAN clients that predate the field.
        fmt = (form.field("response_format") or "json").strip().lower()
        grans = [g.strip().lower() for g in form.fields("timestamp_granularities")]
        want_words = "word" in grans
        # Segments are needed by every format that carries timing, not just the
        # verbose one — srt and vtt ARE segment lists, just written differently.
        want_segs = fmt in ("verbose_json", "srt", "vtt") or want_words
        translating = task == "translate"
        text = ""
        failure = ""                          # set when transcription raised
        detected = ""                         # what whisper decided it heard
        out_segs, out_words, duration = [], [], 0.0
        if wav:
            path = tempfile.mktemp(suffix=".wav")
            try:
                with open(path, "wb") as f:
                    f.write(wav)
                segs, info = self.model.transcribe(
                    path, language=(lang or None), beam_size=1, vad_filter=False,
                    word_timestamps=want_words,
                    task=("translate" if translating else "transcribe"))
                # `segs` is a GENERATOR — whisper does the work as it is walked,
                # so everything must be collected in this single pass.
                parts = []
                for s in segs:
                    parts.append(s.text.strip())
                    if want_segs:
                        out_segs.append({"id": len(out_segs),
                                         "start": round(float(s.start), 3),
                                         "end": round(float(s.end), 3),
                                         "text": s.text})
                    for w in (getattr(s, "words", None) or []):
                        out_words.append({"word": w.word,
                                          "start": round(float(w.start), 3),
                                          "end": round(float(w.end), 3)})
                text = " ".join(parts).strip()
                # report the auto-detected language: on a short clip whisper's
                # guess is often wrong, and a client that knows which languages
                # are actually in play can only correct it if it's told
                detected = str(getattr(info, "language", "") or "")
                duration = float(getattr(info, "duration", 0.0) or 0.0)
            except Exception as e:  # noqa: BLE001
                sys.stderr.write(f"transcribe error: {e}\n")
                failure = f"{type(e).__name__}: {e}"
            finally:
                try:
                    os.remove(path)
                except OSError:
                    pass
        # A transcription that FAILED is not a transcription of silence. The
        # error was logged and then execution fell through to the normal
        # response, so a caller got 200 with {"text": ""} — indistinguishable
        # from a clip with nothing in it, and the reason (here: the GPU was
        # full) reached nobody. Observed live 2026-08-18: whisper answered
        # empty for twenty minutes while the log filled with CUDA OOM.
        if failure:
            return 500, json.dumps({"error": failure}).encode(), "application/json; charset=utf-8"
        # Answer in the shape that was ASKED for. Returning JSON to a client that
        # requested srt is the same class of wrong as returning nothing: it looks
        # like an answer and is not the one requested.
        if fmt == "text":
            return 200, (text + "\n").encode(), "text/plain; charset=utf-8"
        if fmt in ("srt", "vtt"):
            lines = ["WEBVTT", ""] if fmt == "vtt" else []
            for i, s in enumerate(out_segs, 1):
                if fmt == "srt":
                    lines.append(str(i))
                lines.append(f"{_ts(s['start'], fmt == 'srt')} --> {_ts(s['end'], fmt == 'srt')}")
                lines.append(s["text"].strip())
                lines.append("")
            ctype = "text/vtt; charset=utf-8" if fmt == "vtt" else "application/x-subrip; charset=utf-8"
            return 200, "\n".join(lines).encode(), ctype
        payload = {"text": text, "language": detected}
        if fmt == "verbose_json":
            payload.update({"task": "translate" if translating else "transcribe",
                            "duration": round(duration, 3),
                            "segments": out_segs})
            # Top level, where the OpenAI schema puts it, and only when asked —
            # an empty list would read as "no words found" rather than "not
            # requested", and a caller cannot tell those apart.
            if want_words:
                payload["words"] = out_words
        return 200, json.dumps(payload).encode(), "application/json"


def _ts(seconds, comma=False):
    """HH:MM:SS,mmm — the timestamp shape SRT and WebVTT want."""
    ms = int(round(float(seconds) * 1000))
    h, ms = divmod(ms, 3600000)
    m, ms = divmod(ms, 60000)
    s, ms = divmod(ms, 1000)
    return "%02d:%02d:%02d%s%03d" % (h, m, s, "," if comma else ".", ms)


if __name__ == "__main__":
    WhisperCell().serve()
