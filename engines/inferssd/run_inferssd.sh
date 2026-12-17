#!/bin/bash
# InferSSD cell launcher: wici-ai's fork of llama.cpp's server, which reads a MoE model's experts from an SSD
# (io_uring) and keeps the most used ones in RAM and on the card (Apache-2.0), on the build of its package
# (engines/inferssd/engine.toml).
#
# Usage: run_inferssd.sh [port] [--context N] [--batch N] [--ubatch N] <model-file>
#   model-file  the first GGUF part of the model, on the machine's fast disk: the runner keeps its models in the
#               SSD cache, and the scout copies every part of the library's model there first.
#   --context   the context window in tokens (default 32768).
#   --batch / --ubatch  logical and physical prompt batch sizes (default 1024).
#
# The scout installs InferSSD into the folder of its version, ~/engines/inferssd/<version>: the checkout of its tag
# at the pinned commit, its .venv with the framework, and the CUDA build of its server and probes beside the
# engine's descriptor, engine-resources.json (docs/engine-packages.md). A start names that folder
# (CARAVAN_ENGINE_HOME) when the machine has it installed. A machine where this launcher built the engine before the
# package — under releases/ of ~/inferssd or ~/engines/inferssd — runs that build until it is removed. Nothing is
# installed here.
#
# Runtime settings use v0.1.1's typed launch, not its retired environment aliases.
# inferssd_launch.py owns each cell's RAM policy, lease, prompt cache and receipts.
# InferSSD itself enforces loopback, CUDA_VISIBLE_DEVICES and its owned systemd scope.
set -euo pipefail

CONTEXT=32768
BATCH=1024
UBATCH=1024
ARGS=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --context)
      [ "$#" -ge 2 ] || { echo "inferssd: --context needs a number of tokens" >&2; exit 2; }
      CONTEXT="$2"
      shift
      ;;
    --batch|--ubatch)
      [ "$#" -ge 2 ] || { echo "inferssd: $1 needs a number of tokens" >&2; exit 2; }
      if [ "$1" = --batch ]; then BATCH="$2"; else UBATCH="$2"; fi
      shift
      ;;
    *) ARGS+=("$1") ;;
  esac
  shift
done
PORT="${ARGS[0]:-8080}"
MODEL="${ARGS[1]:-}"

say() { echo "inferssd: $*"; }
refuse() { echo "inferssd: $*" >&2; exit 1; }

[[ "$PORT" =~ ^[0-9]+$ ]] && ((10#$PORT >= 1 && 10#$PORT <= 65535)) || refuse "the port must be a number from 1 to 65535, not '$PORT'"
[[ "$CONTEXT" =~ ^[1-9][0-9]*$ ]] || refuse "--context must be a positive number of tokens, not '$CONTEXT'"
[[ "$BATCH" =~ ^[1-9][0-9]*$ && "$UBATCH" =~ ^[1-9][0-9]*$ ]] || refuse "--batch and --ubatch must be positive token counts"
((UBATCH <= BATCH)) || refuse "--ubatch must not exceed --batch"

# The model first: a start that cannot serve says so before it looks for the engine.
[ -n "$MODEL" ] || refuse "no model given: the first GGUF part of the model is the last argument"
case "$MODEL" in *.gguf) ;; *) refuse "$MODEL is no GGUF file" ;; esac
[ -f "$MODEL" ] || refuse "$MODEL is missing: download the model on the /hf page first"
name="$(basename "$MODEL")"
if [[ "$name" =~ ^(.*)-([0-9]{5})-of-([0-9]{5})\.gguf$ ]]; then
  stem="${BASH_REMATCH[1]}"
  count="${BASH_REMATCH[3]}"
  [ "${BASH_REMATCH[2]}" = "00001" ] || refuse "$name is not the first part of its model: pick the part ${stem}-00001-of-${count}.gguf"
  for ((part = 2; part <= 10#$count; part++)); do
    piece="$(dirname "$MODEL")/$(printf '%s-%05d-of-%s.gguf' "$stem" "$part" "$count")"
    [ -f "$piece" ] || refuse "$piece is missing: the model is $((10#$count)) files, and the server reads them all"
  done
fi

# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "inferssd: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
ENGINE_HOME="$(engine_home inferssd "$HOME/inferssd" "${INFERSSD_HOME:-}" "${CARAVAN_ENGINE_HOME:-}")"
if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$ENGINE_HOME" = "$CARAVAN_ENGINE_HOME" ]; then
  # The package's version: the checkout itself, its .venv and the descriptor its install wrote last.
  VENV="$ENGINE_HOME/.venv"
  RESOURCES="$ENGINE_HOME/engine-resources.json"
  [ -f "$RESOURCES" ] || refuse "no InferSSD build in the package's version at $ENGINE_HOME — install it again"
else
  # A home of before: the one build this launcher made there, under the commit of tag v0.1.1, marked done last.
  RELEASE="$ENGINE_HOME/releases/d326616c257585fd8e9176de1fc36fcd823c09f7"
  [ -f "$RELEASE/.caravan-installed" ] || refuse "no InferSSD at $ENGINE_HOME — install the package inferssd on this machine"
  VENV="$RELEASE/venv"
  RESOURCES="$RELEASE/engine-resources.json"
fi
[ -x "$VENV/bin/python" ] && [ -x "$VENV/bin/inferssd" ] || refuse "the InferSSD build at $ENGINE_HOME has no $VENV/bin/inferssd — install it again"

# The scout's scratch folder is kept with this cell's staged model. A manual
# installed launcher also gets an explicit folder beside the model, never ~/.cache.
WORK="${CARAVAN_CELL_SCRATCH:-$(dirname "$MODEL")/.cells/$PORT}/inferssd"
say "serving $MODEL on port $PORT, context $CONTEXT, card ${CUDA_VISIBLE_DEVICES:-as the engine picks}"
exec "$VENV/bin/python" "$(dirname "$0")/inferssd_launch.py" \
  --resources "$RESOURCES" --executable "$VENV/bin/inferssd" \
  --work "$WORK" --port "$PORT" --context "$CONTEXT" --batch "$BATCH" --ubatch "$UBATCH" "$MODEL"
