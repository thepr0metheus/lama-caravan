#!/bin/bash
# Moonshine cell launcher (CARAVAN command-cell ready).
# One cell, two roles: speech recognition AND synthesis.
# Usage: run_moonshine.sh [port] [language] [--install-only]
#        language: the RECOGNIZER's language — en es zh ja ko vi uk ar
#                  (no Russian; whisper stays the RU recognizer)
#        --install-only: checks that the engine loads in its venv, then exits
# Synthesis is separate: /v1/audio/speech serves 20 locales, Russian included,
# each as its voices are in the caravan's library.
# The scout installs moonshine-voice from its package (engines/moonshine/engine.toml) into the folder of its version,
# ~/engines/moonshine/<version>, its venv in venv/ there, and a start names that folder (CARAVAN_ENGINE_HOME) when the machine has it
# installed. A machine where moonshine was installed before the package (~/moonshine-venv, or the venv this launcher made in
# ~/engines/moonshine before #420) runs that venv until it is removed. Nothing is installed here.
# Nothing is downloaded here or by the server (#310): the recognizer of the language and the voices are read from the
# library (LLAMA_MODELS_DIR, moonshine_models.json beside the server), else from the cache an install of before filled;
# a model in neither is refused in words that name where to put it.
# CPU-only — safe to run on a box whose GPUs are busy with LLMs.
#     bash run_moonshine.sh 8025 en
set -e
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (CARAVAN_ENGINE_HOME, issue #229: its venv is the package's), then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "moonshine: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
PORT="${1:-8025}"
LANG_="${2:-en}"
VENV="$(engine_home moonshine "$HOME/moonshine-venv" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")" || exit 1

if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/venv" ]; then
    echo "moonshine: the package's version at $CARAVAN_ENGINE_HOME has no venv/bin/python — install it again" >&2
  else
    echo "moonshine: no moonshine-voice at $VENV — install the package moonshine on this machine (/engines)" >&2
  fi
  exit 1
fi

if [ "${3:-}" = "--install-only" ]; then
  # The engine loads in its venv; its models are the library's (#310), and none is fetched here.
  "$VENV/bin/python" -c 'from moonshine_voice.transcriber import Transcriber'
  echo "moonshine: venv ready at $VENV (install-only); the models come from the library"
  exit 0
fi

HERE="$(cd "$(dirname "$0")" && pwd)"
SERVER="$HERE/moonshine_server.py"
[ -f "$SERVER" ] || SERVER="$HOME/moonshine_server.py"
exec "$VENV/bin/python" "$SERVER" "$PORT" "$LANG_"
