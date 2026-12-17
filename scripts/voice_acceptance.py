#!/usr/bin/env python3
"""Prepare the five voice acceptance scenarios (#353) using local metadata only."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import sys

from _cell_files import CellFiles

sys.path.insert(0, str(CellFiles.CELLS))
CellFiles.importable()
from moonshine_server import Crc32c, MoonshineModels, MoonshineVoices, TTS_LOCALE  # noqa: E402
from tts_server import ENGINES, F5Engine, VoiceWeights  # noqa: E402


class VoiceAcceptance:
    """The runner settings, local file checks and HTTP probes an operator needs for #353."""

    def __init__(self, models, weights, manifests):
        self.models = models
        self.voices = MoonshineVoices(models)
        self.weights = weights
        self.manifests = manifests

    def show(self, second):
        print(f"Library (LLAMA_MODELS_DIR): {self.models.root}")
        print("File preflight only: sizes of recognizers and of voice-clone weights in the library, other files present and non-empty. "
              "No checksum or model load.")
        print('Run the probes later with CELL_URL set to the selected cell URL.')
        for language in ("en", second):
            self.moonshine(language)
        for row in self.weights.table["rows"]:
            self.voice_clone(row["word"])

    @staticmethod
    def lacks(folder, names):
        """The files of `names` `folder` does not hold with something in them: a voice's files, whose sizes no table gives."""
        return [name for name in names if not ((folder / name).is_file() and (folder / name).stat().st_size > 0)]

    @staticmethod
    def health(name):
        print(f'curl -sS -D "{name}-health.headers" -o "{name}-health.json" "$CELL_URL/health"')

    def moonshine(self, language):
        name = f"moonshine-{language}"
        entry = self.models.entry(language)
        print(f"\n## {name} | Runner: moonshine | MOONSHINE_MODEL={language}")
        print(f"Recognizer architecture: {entry['arch']}")
        for place, source in self.models.places(entry):
            print(f"  {source}: {place}")
        for row in entry["files"]:
            said = row["checksum"]
            print(f"  {row['name']} ({row['bytes']} bytes, {said['algorithm'].upper()} {said['value']})")
        try:
            folder, _, source = self.models.resolve(language)
            print(f"Recognizer file preflight: {source}: {folder}")
        except ValueError as reason:
            print(f"Recognizer file preflight refused: {reason}")
        else:
            print(f"If the recognizer is absent: {self.models.missing(language, entry)}")
        self.moonshine_voice(language)
        self.health(name)
        print(f'curl -sS -D "{name}-stt.headers" -o "{name}-stt.json" -F "file=@{language}.wav" '
              '"$CELL_URL/v1/audio/transcriptions"')
        print(f'curl -sS -o "{name}-voices.json" "$CELL_URL/v1/audio/voices?language={language}"')
        print(f'jq -n --rawfile text "{language}-text.txt" --arg voice "$VOICE" '
              f'\'{{text:$text,language:"{language}",voice:$voice}}\' | '
              f'curl -sS -D "{name}-tts.headers" -o "{name}.wav" '
              '-H "Content-Type: application/json" --data-binary @- "$CELL_URL/v1/audio/speech"')

    def moonshine_voice(self, language):
        print(f"Synthesis locale: {TTS_LOCALE[language]}")
        for place, source in self.voices.places():
            print(f"  {source}: {place}")
        manifest = self.manifests / f"{language}.json" if self.manifests is not None else None
        names = []
        if manifest is not None and manifest.is_file():
            groups = json.loads(manifest.read_text())["groups"]
            names = list(dict.fromkeys(row["name"] for group in groups for row in group["files"]))
            if any(not name or Path(name).is_absolute() or ".." in Path(name).parts for name in names):
                raise ValueError(f"{manifest}: expected file names relative to the voice root")
        print("Synthesis files:")
        if names:
            for name in names:
                print(f"  {name}")
        else:
            print("  Unknown until a voice is selected and its Moonshine 0.1.6 dependency manifest is supplied.")
        try:
            folder, source = self.voices.root()
            print(f"Synthesis directory available: {source}: {folder}")
            if names:
                lacks = self.lacks(folder, names)
                print("Synthesis files missing or empty: " + ", ".join(lacks) if lacks else "Manifest files present.")
            print(f"If the synthesis directories are absent: {self.voices.missing()}")
        except ValueError as reason:
            print(f"Synthesis file preflight refused: {reason}")

    def voice_clone(self, engine):
        name = f"voice-clone-{engine}"
        print(f"\n## {name} | Runner: voice-clone | TTS_ENGINE={engine}")
        for at in range(len(self.weights.places(engine))):
            self.voice_part(engine, at)
        self.health(name)
        self.clone_request(name, with_words=True)
        if engine == F5Engine.name:
            f5 = F5Engine()
            f5.weights = self.weights
            reason = f5.missing_ref_text()
            print(f"Without ref_text, expected HTTP {reason.status}: {reason}")
            self.clone_request(name, with_words=False)

    def voice_part(self, engine, at=0):
        """The place `at` of the engine's set (0 its own, 1 F5's vocoder): its folders, its files with the table's numbers, the check."""
        place = self.weights.places(engine)[at]
        before = ENGINES[engine]().before(self.weights) if at == 0 else None
        print(f"Weights: {place['repo']} at {place['revision']}")
        print(f"  library: {self.weights.folder(place)}")
        if before is not None:
            print(f"  folder of before: {before}")
        for row in place["files"]:
            said = row["checksum"]
            print(f"  {row['name']} ({row['bytes']} bytes, {said['algorithm'].upper()} {said['value']})")
        try:
            self.weights.of(engine, at, before)
        except ValueError as reason:
            print(f"File preflight refused: {reason}")
        else:
            print(f"If the weights are absent: {self.weights.missing(engine, at, before)}")

    @staticmethod
    def clone_request(name, *, with_words):
        fields = '{input:$text, language:"en", ref_audio:("data:audio/wav;base64," + $audio)}'
        words = ' --rawfile words "ref-text.txt"' if with_words else ""
        if with_words:
            fields += ' + {ref_text:$words}'
        output = f'{name}.wav' if with_words else f'{name}-no-ref-text.json'
        print('base64 < ref.wav | tr -d \'\\n\' | '
              'jq -n --rawfile text "clone-text.txt" --rawfile audio /dev/stdin'
              f"{words} '{fields}' | "
              f'curl -sS -D "{output}.headers" -o "{output}" '
              '-H "Content-Type: application/json" --data-binary @- "$CELL_URL/v1/audio/speech"')

    @classmethod
    def cli(cls):
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--library", required=True, type=Path, help="the cell's LLAMA_MODELS_DIR")
        parser.add_argument("--second-language", default="es", help="second Moonshine language (default: es)")
        parser.add_argument("--moonshine-cache", type=Path, help="override MOONSHINE_VOICE_CACHE for the check")
        parser.add_argument("--voice-manifests", type=Path, help="directory of native manifests, one <language>.json per voice")
        args = parser.parse_args()
        environ = {**os.environ, "LLAMA_MODELS_DIR": str(args.library.expanduser().absolute())}
        if args.moonshine_cache is not None:
            environ["MOONSHINE_VOICE_CACHE"] = str(args.moonshine_cache.expanduser().absolute())
        home = Path.home()
        models = MoonshineModels(environ, home, crc=Crc32c(None))
        if args.second_language == "en":
            parser.error("--second-language must differ from en")
        try:
            models.entry(args.second_language)
            cls(models, VoiceWeights(environ, home), args.voice_manifests).show(args.second_language)
        except (ValueError, OSError, KeyError, TypeError) as reason:
            parser.error(str(reason))


if __name__ == "__main__":
    VoiceAcceptance.cli()
