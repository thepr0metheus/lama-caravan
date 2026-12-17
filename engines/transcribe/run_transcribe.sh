#!/bin/bash
# transcribe.cpp cell launcher (CARAVAN command-cell ready).
# Usage: run_transcribe.sh [port] [model.gguf]
#
# One engine, many model families — GigaAM, Parakeet, Canary, Whisper, Qwen3-ASR
# and more, picked by which .gguf you pass. That is why the caravan drives this
# runner with its ordinary MODEL_FILE picker: an ASR GGUF downloads through the
# same HF browser as a llama one.
#
# The heavy part — building libtranscribe with CUDA and installing the Python binding — is the package's
# (engines/transcribe/engine.toml): the scout installs it into the folder of its version, ~/engines/transcribe/<version>,
# the source unpacked there, libtranscribe built in build/ beside it and the binding in .venv/, and a start names that
# folder (CARAVAN_ENGINE_HOME) when the machine has it installed. A machine where transcribe was built before the package
# (~/transcribe.cpp and ~/transcribe-venv) runs that build until it is removed. This script only runs.
set -e
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (issue #229: its build/ and its .venv/ are the package's), then the old home if it is still there, else
# ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "transcribe: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
PORT="${1:-8030}"
MODEL="${2:-}"
VENV="$(engine_home transcribe/venv "$HOME/transcribe-venv" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/.venv}")"
CLONE="$(engine_home transcribe/clone "$HOME/transcribe.cpp" "${TRANSCRIBE_DIR:-}" "${CARAVAN_ENGINE_HOME:-}")"
LIB="${TRANSCRIBE_LIBRARY:-$CLONE/build/src/libtranscribe.so}"

if [ -z "$MODEL" ]; then
  echo "transcribe: no model given — usage: run_transcribe.sh <port> <model.gguf>" >&2
  exit 2
fi
if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/.venv" ]; then
    echo "transcribe: the package's version at $CARAVAN_ENGINE_HOME has no .venv/bin/python — install it again" >&2
  else
    echo "transcribe: no binding at $VENV — install the package transcribe on this machine (/engines)" >&2
  fi
  exit 3
fi
# macOS builds a .dylib; fall back before failing so the Mac client works too.
if [ ! -f "$LIB" ] && [ -f "${LIB%.so}.dylib" ]; then
  LIB="${LIB%.so}.dylib"
fi
if [ ! -f "$LIB" ]; then
  echo "transcribe: libtranscribe not found at $LIB — install the package transcribe on this machine (/engines)" >&2
  exit 4
fi

HERE="$(cd "$(dirname "$0")" && pwd)"
SERVER="$HERE/transcribe_server.py"
[ -f "$SERVER" ] || SERVER="$HOME/transcribe_server.py"

export TRANSCRIBE_LIBRARY="$LIB"
exec "$VENV/bin/python" "$SERVER" "$PORT" "$MODEL"
