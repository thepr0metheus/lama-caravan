#!/bin/bash
# SeamlessM4T v2 cell launcher (CARAVAN command-cell ready).
# Speech in one language -> TEXT in another, in one model: EN audio in, RU text
# out, with no English transcript in between.
#
# Usage: run_seamless.sh <port> <model_dir> [target_lang]
#        model_dir:   the downloaded HF folder (config.json + safetensors)
#        target_lang: ISO 639-3, e.g. rus eng deu fra spa — default rus
#
#     bash run_seamless.sh 22030 ~/llama.cpp/models/seamless-m4t-v2-large/facebook/FP32 rus
#
# The engine — torch and Hugging Face's transformers — is the package's (engines/seamless/engine.toml): the scout installs it
# into the folder of its version, ~/engines/seamless/<version>, its venv in venv/ there, and a start names that folder
# (CARAVAN_ENGINE_HOME) when the machine has it installed. A machine where seamless was installed before the package
# (~/seamless-venv) runs that venv until it is removed. Nothing is installed here.
#
# LICENCE: the weights are CC-BY-NC-4.0 — non-commercial use only. That is
# unlike whisper (MIT) and GigaAM, and it is a property of the model, not of
# this script.
set -e
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (issue #229: its venv is the package's), then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "seamless: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
PORT="${1:-22030}"
MODEL_DIR="${2:-}"
TGT="${3:-rus}"
VENV="$(engine_home seamless "$HOME/seamless-venv" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"

if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/venv" ]; then
    echo "seamless: the package's version at $CARAVAN_ENGINE_HOME has no venv/bin/python — install it again" >&2
  else
    echo "seamless: no engine at $VENV — install the package seamless on this machine (/engines)" >&2
  fi
  exit 1
fi

SERVER=""
for cand in "$(dirname "$0")/seamless_server.py" "$HOME/seamless_server.py"; do
  [ -f "$cand" ] && SERVER="$cand" && break
done
if [ -z "$SERVER" ]; then
  echo "seamless: seamless_server.py not found beside the launcher or in \$HOME" >&2
  exit 1
fi

if [ -z "$MODEL_DIR" ]; then
  echo "seamless: a model directory is required (download it from the HF browser)" >&2
  exit 1
fi

exec "$VENV/bin/python" "$SERVER" "$PORT" "$MODEL_DIR" "$TGT"
