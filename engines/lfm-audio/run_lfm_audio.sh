#!/bin/bash
# LFM2.5-Audio cell launcher (CARAVAN command-cell ready): Liquid AI's 1.5B audio model, and it SPEAKS — text to speech,
# a spoken answer to a spoken question, speech to text. English only.
# Usage: run_lfm_audio.sh [port] [model-dir] [--install-only]
#   model-dir  the checkpoint folder of the models library, as the /hf page lays it out
#              (model.safetensors and audio_detokenizer/): LiquidAI/LFM2.5-Audio-1.5B.
#              Default: $LFM_MODEL_DIR, else $LLAMA_MODELS_DIR/LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS
#   --install-only  checks the engine, then exits.
#
# The engine is its package's (engines/lfm-audio/engine.toml, issue #229): the scout checks out Liquid4All/liquid-audio at
# its pinned tag into the folder of the package's version, ~/engines/lfm-audio/<version>, and installs the package's own
# lock there (uv sync --frozen: torch and torchaudio 2.8.0, CUDA 12.8 wheels, which carry the kernels of an RTX 5090, and
# transformers 4.56.1) into its .venv; a start names that folder (CARAVAN_ENGINE_HOME) when the machine says it holds the
# version whole. $LFM_HOME, the owner's word, overrules, laid out as before. A machine where this launcher installed it
# before the package — in ~/lfm25 or ~/engines/lfm-audio, its venv marked done — runs it there until that install is
# removed. Nothing is installed here. torchaudio ends at 2.11, is imported by the package and pins no torch: the venv is
# the package's own, never one with another torch (vLLM's 2.13). The cell server needs only the standard library besides
# the package (lfm_audio_server.py, beside this launcher).
set -euo pipefail

# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "lfm-audio: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi

# The flag may stand anywhere: it is taken out first, and what is left is [port] [model-dir].
INSTALL_ONLY=""
ARGS=()
for arg in "$@"; do
  if [ "$arg" = "--install-only" ]; then INSTALL_ONLY=1; else ARGS+=("$arg"); fi
done
PORT="${ARGS[0]:-8031}"
MODEL_DIR="${ARGS[1]:-${LFM_MODEL_DIR:-${LLAMA_MODELS_DIR:-/mnt/lama-caravan/models}/LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS}}"

# The checkout: the version's folder itself; a home of before held it in liquid-audio/.
SRC="$(engine_home lfm-audio/liquid-audio "$HOME/lfm25/liquid-audio" "${LFM_HOME:+$LFM_HOME/liquid-audio}" "${CARAVAN_ENGINE_HOME:-}")"
VENV="$SRC/.venv"

say() { echo "lfm-audio: $*"; }
die() { echo "lfm-audio: $*" >&2; exit 1; }

# The engine. The package's venv is whole when the start names it: the controller names only a version the machine says
# it holds whole; the owner's $LFM_HOME is taken at his word. A venv of before is whole when this launcher marked it done (the marker was written when the sync
# ended, never when the venv was made: a first start that stopped halfway left a venv with a python and half the packages).
if [ -z "${LFM_HOME:-}" ] && [ -z "${CARAVAN_ENGINE_HOME:-}" ] && [ ! -f "$VENV/.synced" ]; then
  die "no LFM2.5-Audio at $VENV: install the package lfm-audio on this machine (the /engines page)"
fi
[ -x "$VENV/bin/python" ] || die "no LFM2.5-Audio at $VENV — $VENV/bin/python is missing: install the package lfm-audio on this machine (the /engines page)"

if [ -n "$INSTALL_ONLY" ]; then
  say "ready (install-only): venv $VENV"
  exit 0
fi

HERE="$(cd "$(dirname "$0")" && pwd)"
SERVER="$HERE/lfm_audio_server.py"
[ -f "$SERVER" ] || SERVER="$HOME/lfm_audio_server.py"
[ -f "$SERVER" ] || die "lfm_audio_server.py is not next to this launcher"
say "serving on port $PORT: weights from $MODEL_DIR, engine $VENV"
exec "$VENV/bin/python" "$SERVER" "$PORT" "$MODEL_DIR"
