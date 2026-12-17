#!/bin/bash
# Strata cell launcher (CARAVAN command cell): Qwen3.8-Flash-Next on one card.
#
# Usage: run_strata.sh <port> <model's first GGUF part> [--mtp <mtp-q2_0.gguf>]
#                      [--context N] [--kv int8|q4_0|k8v4] [--draft-vocab cyrillic|cjk|en|fr]
#                      [--vram-reserve-mib N] [--name NAME]
#
#     bash run_strata.sh 22009 ~/models/Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf \
#         --mtp ~/models/mtp-q2_0.gguf --context 131072
#
# The scout installs Strata from its package into the folder of its version, ~/engines/<id>/<version> (engines/strata: Qwen's
# engine compiled there; engines/strata-ds: DeepSeek's engine package there), and a start names that folder (CARAVAN_ENGINE_HOME)
# when the machine has it installed. STRATA_HOME overrules; a machine where Strata was installed before the packages, ~/Strata,
# runs it there until that install is removed, else ~/engines/strata. Nothing is installed here. What Strata makes from the model at
# every start — its pack, the draft layer's runtime, its config — goes to CARAVAN_CELL_SCRATCH, the folder the scout empties at the
# cell's start and removes at its stop. strata_launch.py does that work with Strata's own Python.
set -euo pipefail
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "strata: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
STRATA_HOME="$(engine_home strata "$HOME/Strata" "${STRATA_HOME:-}" "${CARAVAN_ENGINE_HOME:-}")"
# Strata's Terminal — its setup.py, tools, data, server and the .venv its install makes — is terminal/ of a checkout since 0.2.16
# (the engine's source took the top folder's engine/), the checkout itself before: the folder Strata's own setup.sh works in.
TERMINAL="$STRATA_HOME"
if [ -f "$STRATA_HOME/terminal/setup.py" ]; then TERMINAL="$STRATA_HOME/terminal"; fi
PY="$TERMINAL/.venv/bin/python"

LAUNCH=""
for cand in "$(dirname "$0")/strata_launch.py" "$HOME/strata_launch.py"; do
  [ -f "$cand" ] && LAUNCH="$cand" && break
done
if [ -z "$LAUNCH" ]; then
  echo "strata: strata_launch.py not found beside the launcher or in \$HOME" >&2
  exit 1
fi
if [ ! -x "$PY" ]; then
  echo "strata: no Strata at $STRATA_HOME — $PY is missing; install its package on this machine (strata, or strata-ds for DeepSeek)" >&2
  exit 1
fi

exec "$PY" "$LAUNCH" --strata-home "$TERMINAL" "$@"
