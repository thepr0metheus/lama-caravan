#!/bin/bash
# PersonaPlex-7B-v1 cell launcher: NVIDIA's speech-to-speech model (Moshi-based, full duplex).
# It listens and answers in SPEECH, in a browser page it serves itself: the microphone goes in,
# the voice comes out. For a CARAVAN command cell.
#
# Usage: run_personaplex.sh [port] [model-dir] [--install-only]
#   model-dir  the checkpoint folder of the models library, as the /hf page lays it out:
#              model.safetensors, tokenizer-*.safetensors, tokenizer_spm_32k_3.model, voices.tgz, dist.tgz.
#              Default: $LLAMA_MODELS_DIR/personaplex-7b-v1/nvidia/SAFETENSORS
#   --install-only  checks the engine and unpacks the voices and the page, then exits.
#
# The engine is its package's (engines/personaplex/engine.toml, issue #229): the scout installs NVIDIA/personaplex at ONE
# pinned commit, patched, with torch for Blackwell and the repository's dependencies at the versions that were proven, into
# the venv of the package's version, ~/engines/personaplex/<version>/venv, and a start names that folder
# (CARAVAN_ENGINE_HOME) when the machine says it holds the version whole. $PPLEX_VENV, the owner's word, overrules. A
# machine where this launcher installed the engine before the package — in ~/personaplex-venv or
# ~/engines/personaplex/venv, marked done — runs it there until that install is removed. Nothing is installed here.
# Nothing is fetched at start from the hub — the weights, the voices and the page are the library's files
# (the model is gated: its terms are accepted once, on its page, by the owner of the token that downloaded it).
#
# Why the odd bits, each a defect that was paid for (2026-10-15):
#  * `import moshi.server` runs the server's main(): the engine is found without importing it.
#  * server.py and offline.py ask the hub for config.json at start, without a condition: that call fails
#    with HF_HUB_OFFLINE=1. The package's install turns the one line into `pass`.
#  * server.py starts its server with no host (`web.run_app(app, port=...)`), so it listened on every address,
#    given --host 127.0.0.1 or not (found 2026-11-08, after the cells went to the loopback alone): the package's
#    install gives the line the host, and a server whose line has none is refused here rather than started on
#    every address.
#  * The voices and the page are the model's own archives (voices.tgz, dist.tgz). They are unpacked into the cell's
#    scratch folder (CARAVAN_CELL_SCRATCH), which the scout empties at the cell's start and removes at its stop, and
#    the server runs there; $PPLEX_ASSETS overrules, and a start without a scratch folder (by hand) unpacks them into
#    ~/pplex-assets while it is there, else ~/engines/personaplex/assets.
#  * One session at a time (the model is one stream). No TLS: a microphone needs a secure page, so the
#    page is opened at the https name in the cell's PAGE_URL, which the controller passes on to it through
#    the scout; or at http://localhost:<port> through an ssh tunnel (ssh -N -L <port>:localhost:<port> <machine>).
set -euo pipefail

# The flag may stand anywhere: it is taken out first, and what is left is [port] [model-dir].
INSTALL_ONLY=""
ARGS=()
for arg in "$@"; do
  if [ "$arg" = "--install-only" ]; then INSTALL_ONLY=1; else ARGS+=("$arg"); fi
done
PORT="${ARGS[0]:-8030}"
MODEL_DIR="${ARGS[1]:-${LLAMA_MODELS_DIR:-/mnt/lama-caravan/models}/personaplex-7b-v1/nvidia/SAFETENSORS}"

say() { echo "personaplex: $*"; }
die() { echo "personaplex: $*" >&2; exit 1; }

# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "personaplex: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
VENV="$(engine_home personaplex/venv "$HOME/personaplex-venv" "${PPLEX_VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"
if [ -n "${CARAVAN_CELL_SCRATCH:-}" ] && [ -z "${PPLEX_ASSETS:-}" ]; then ASSETS="$CARAVAN_CELL_SCRATCH/assets"
else ASSETS="$(engine_home personaplex/assets "$HOME/pplex-assets" "${PPLEX_ASSETS:-}")"; fi

for f in model.safetensors tokenizer-e351c8d8-checkpoint125.safetensors tokenizer_spm_32k_3.model voices.tgz dist.tgz; do
  [ -f "$MODEL_DIR/$f" ] || die "$MODEL_DIR/$f is missing: download nvidia/personaplex-7b-v1 on the /hf page first"
done

# The engine. The package's venv is whole when the start names it: the controller names only a version the machine says
# it holds whole. A venv of before is whole when this launcher marked it done (the marker was written when its installs
# ended, never when the venv was made).
if [ -z "${PPLEX_VENV:-}" ] && [ -z "${CARAVAN_ENGINE_HOME:-}" ] && [ ! -f "$VENV/.deps-installed" ]; then
  die "no PersonaPlex at $VENV: install the package personaplex on this machine (the /engines page)"
fi
[ -x "$VENV/bin/python" ] || die "no PersonaPlex at $VENV — $VENV/bin/python is missing: install the package personaplex on this machine (the /engines page)"
# The server's file, where the venv imports it from — found, not imported; -I: from the venv alone, not from the folder the
# launcher stands in (a folder named moshi there would be taken for the package).
SERVER_PY="$("$VENV/bin/python" -I -c 'import importlib.util, os, sys
spec = importlib.util.find_spec("moshi")
places = list(spec.submodule_search_locations or []) if spec else []
print(os.path.join(places[0], "server.py")) if places else sys.exit(1)' 2>/dev/null)" \
  || die "no PersonaPlex in $VENV — its Python finds no moshi: install the package personaplex on this machine (the /engines page)"
grep -q 'web\.run_app(app, host=args\.host, port=args\.port, ' "$SERVER_PY" \
  || die "$SERVER_PY starts its server with no host: it would listen on every address, not on the loopback alone"

if [ ! -f "$ASSETS/dist/index.html" ] || [ ! -f "$ASSETS/voices/NATF0.pt" ]; then
  say "unpacking the voices and the page from $MODEL_DIR into $ASSETS"
  mkdir -p "$ASSETS"
  tar -xzf "$MODEL_DIR/voices.tgz" -C "$ASSETS"
  tar -xzf "$MODEL_DIR/dist.tgz" -C "$ASSETS"
fi

if [ -n "$INSTALL_ONLY" ]; then
  say "ready (install-only): venv $VENV, server $SERVER_PY, assets $ASSETS"
  exit 0
fi

say "serving on port $PORT: weights from $MODEL_DIR, engine $VENV"
# Its own folder, which holds no module of a name Python would take for the engine's (`-m` puts the folder first).
cd "$ASSETS"
# NO_TORCH_COMPILE: any value turns the compile off, which needs no Python headers and no ptxas.
# LD_LIBRARY_PATH out: the machine's older CUDA libraries must not shadow the ones torch carries.
# On the machine's loopback, as every cell listens: the scout reaches it there (rules::CellDoor::LISTEN).
exec env -u LD_LIBRARY_PATH PYTHONUNBUFFERED=1 HF_HUB_OFFLINE=1 NO_TORCH_COMPILE=1 \
    "$VENV/bin/python" -m moshi.server --host 127.0.0.1 --port "$PORT" \
    --static "$ASSETS/dist" --voice-prompt-dir "$ASSETS/voices" \
    --moshi-weight "$MODEL_DIR/model.safetensors" \
    --mimi-weight "$MODEL_DIR/tokenizer-e351c8d8-checkpoint125.safetensors" \
    --tokenizer "$MODEL_DIR/tokenizer_spm_32k_3.model"
