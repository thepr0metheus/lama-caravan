#!/bin/bash
# MiniCPM-o 4.5 voice cell launcher (CARAVAN command cell): OpenBMB's omni model behind llama.cpp-omni's
# `llama-omni-server`. A spoken question in, a spoken answer out, English and Chinese; it sees images too. The server
# speaks a WebSocket protocol, ws://<host>:<port>/backend (turn-based, or full duplex), and not the OpenAI API; it has no
# page of its own. GET /health answers {"status":"ok","engine":"comni"}.
#
# Usage: run_minicpm_omni.sh <port> <model-dir> [--install-only]
#   model-dir  the library's folder of openbmb/MiniCPM-o-4_5-gguf, as the /hf page lays it out: <dir>/default,
#              <dir>/F16 and <dir>/Q4_K_M, each with its .gguf files (ten files, 8 GB)
#   --install-only  checks the server and lays out the model folder, then exits; nothing is built
#
# The engine is its package's (engines/minicpm-omni/engine.toml, issue #229): the scout checks out tc-mb/llama.cpp-omni
# at its pinned tag into the folder of the package's version, ~/engines/minicpm-omni/<version>, patches it and builds
# llama-omni-server there for the architecture of every card of the machine (build/.arch); a start names that folder
# (CARAVAN_ENGINE_HOME) when the machine says it holds the version whole. $OMNI_SRC, the owner's word, overrules. A machine
# where this launcher built the server before the package — ~/llama.cpp-omni or ~/engines/minicpm-omni/src, its build
# marked done for the pin and the patch — runs it there until that build is removed. Nothing is built here.
#
# Why the odd bits, each a defect that was paid for (2026-10-15):
#  * The server finds every part of the model by the folder of the main GGUF (-m) and has no flag for them: the ten
#    files of the library are linked into one folder of the layout it expects, in the cell's scratch folder
#    (CARAVAN_CELL_SCRATCH, the cell's own: one layout a machine let a second cell relink the first's model).
#    $OMNI_LAYOUT overrules, and a start without a scratch folder (by hand) links into ~/omni-gguf while it is there,
#    else ~/engines/minicpm-omni/layout.
#  * prompt_cache.gguf must be 211613152 bytes: copies of the older repository are 67 MB, load without a word and
#    speak with another voice. The launcher refuses such a copy and says so.
#  * A server built for some cards dies with "no kernel image" on another (2026-10-17: an RTX 3090, sm_86, came to stand
#    beside the RTX 5090, sm_120): a start on a machine with a card the build was not made for is refused, and says which.
#  * The server must run in its source folder: the default reference voice is loaded relative to the working directory.
#  * The models load at the FIRST session, not at start (30-90 s from a NAS); every later session finds them loaded.
#    One session at a time. The server has no password: it listens on the machine's loopback, as every cell does, and the
#    controller reaches it through the scout (rules::CellDoor::LISTEN).
#  * Each session leaves its audio chunks in $TMPDIR/omni_ws/<session>/ and never removes them: the launcher removes the
#    sessions older than a day at every start.
set -euo pipefail

# The flag may stand anywhere: it is taken out first, and what is left is <port> <model-dir>.
INSTALL_ONLY=""
ARGS=()
for arg in "$@"; do
  if [ "$arg" = "--install-only" ]; then INSTALL_ONLY=1; else ARGS+=("$arg"); fi
done
PORT="${ARGS[0]:-}"
MODEL_DIR="${ARGS[1]:-}"

say() { echo "minicpm-omni: $*"; }
die() { echo "minicpm-omni: $1" >&2; exit "${2:-1}"; }

[ -n "$PORT" ] && [ -n "$MODEL_DIR" ] || die "usage: run_minicpm_omni.sh <port> <model-dir> [--install-only]" 2

# The build a launcher of before marked done: the pin and the patch it was made with (the package's own install patches the same).
PIN="88bd37eb671f67cf8d747140ed100231756e0bc3"
PATCH="duplex-last-step-1"
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "minicpm-omni: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
SRC="$(engine_home minicpm-omni/src "$HOME/llama.cpp-omni" "${OMNI_SRC:-}" "${CARAVAN_ENGINE_HOME:-}")"
if [ -n "${CARAVAN_CELL_SCRATCH:-}" ] && [ -z "${OMNI_LAYOUT:-}" ]; then LAYOUT="$CARAVAN_CELL_SCRATCH/layout"
else LAYOUT="$(engine_home minicpm-omni/layout "$HOME/omni-gguf" "${OMNI_LAYOUT:-}")"; fi
MAIN="MiniCPM-o-4_5-Q4_K_M.gguf"
PROMPT_CACHE_BYTES=211613152
SERVER="$SRC/build/bin/llama-omni-server"

# The file name in the library, and the folder of the layout it goes to.
PARTS=(
  "$MAIN:."
  "MiniCPM-o-4_5-audio-F16.gguf:audio"
  "MiniCPM-o-4_5-vision-F16.gguf:vision"
  "MiniCPM-o-4_5-tts-F16.gguf:tts"
  "MiniCPM-o-4_5-projector-F16.gguf:tts"
  "encoder.gguf:token2wav-gguf"
  "flow_matching.gguf:token2wav-gguf"
  "flow_extra.gguf:token2wav-gguf"
  "hifigan2.gguf:token2wav-gguf"
  "prompt_cache.gguf:token2wav-gguf"
)

# 1. The model folder, before the server is looked at: the ten files, and the right prompt cache.
FOUND=()
for entry in "${PARTS[@]}"; do
  name="${entry%%:*}"
  path=""
  IFS= read -r path < <(find -L "$MODEL_DIR" -type f -name "$name" 2>/dev/null) || true
  [ -n "$path" ] || die "$name is not under $MODEL_DIR: download openbmb/MiniCPM-o-4_5-gguf (all of it) on the /hf page first"
  FOUND+=("$path")
  if [ "$name" = "prompt_cache.gguf" ]; then
    size="$(wc -c < "$path")"
    [ "${size// /}" = "$PROMPT_CACHE_BYTES" ] || die "$path is ${size// /} bytes, not $PROMPT_CACHE_BYTES: it is a copy of the older repository (another voice): download it again"
  fi
done

# 2. The server. The package's build is whole when the start names it: the controller names only a version the machine says
# it holds whole; the owner's $OMNI_SRC is taken at his word. A build of before is whole when this launcher marked it done for
# the pin and the patch (the marker was written when the build ended).
if [ -z "${OMNI_SRC:-}" ] && [ -z "${CARAVAN_ENGINE_HOME:-}" ] && [ ! -f "$SRC/build/.built-$PIN-$PATCH" ]; then
  die "no llama-omni-server at $SRC: install the package minicpm-omni on this machine (the /engines page)"
fi
[ -x "$SERVER" ] || die "no llama-omni-server at $SRC — $SERVER is missing: install the package minicpm-omni on this machine (the /engines page)"
# The cards it was built for (build/.arch), against the cards of this machine. Where either is not known — an owner's build
# without the list, no answer from nvidia-smi — nothing holds the build to the cards, and a mismatch shows as the server's own
# "no kernel image" at the first session.
BUILT="$(cat "$SRC/build/.arch" 2>/dev/null || true)"
CARDS="$({ nvidia-smi --query-gpu=compute_cap --format=csv,noheader 2>/dev/null | tr -d '. \r' | sort -un | paste -sd';' -; } || true)"
if [ -n "$BUILT" ] && [ -n "$CARDS" ]; then
  for arch in ${CARDS//;/ }; do
    case ";$BUILT;" in
      *";$arch;"*) ;;
      *) die "$SERVER was built for sm_${BUILT//;/, sm_}, and this machine has a card of sm_$arch: remove the version on /engines and install it again" ;;
    esac
  done
fi

# 3. The layout the server expects, out of links to the library's files.
i=0
for entry in "${PARTS[@]}"; do
  dest="${entry#*:}"
  mkdir -p "$LAYOUT/$dest"
  ln -sfn "${FOUND[$i]}" "$LAYOUT/$dest/${entry%%:*}"
  i=$((i + 1))
done

if [ -n "$INSTALL_ONLY" ]; then
  say "ready (install-only): server $SERVER, model folder $LAYOUT"
  exit 0
fi

# 4. Yesterday's sessions leave the disk; today's stay.
SESSIONS="${TMPDIR:-/tmp}/omni_ws"
if [ -d "$SESSIONS" ]; then
  find "$SESSIONS" -mindepth 1 -maxdepth 1 -mtime +0 -exec rm -rf {} +
fi

say "serving on port $PORT: $LAYOUT/$MAIN, engine $SERVER"
cd "$SRC"
exec build/bin/llama-omni-server -m "$LAYOUT/$MAIN" --host 127.0.0.1 --port "$PORT" -ngl 99 -c 8192 --temp 0.7 --repeat-penalty 1.05
