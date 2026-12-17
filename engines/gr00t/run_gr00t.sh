#!/bin/bash
# GR00T cell launcher (CARAVAN command cell): NVIDIA's GR00T N1.7 robot policy behind HTTP.
#
# Usage: run_gr00t.sh <port> <checkpoint folder> --backbone <folder>
#                     [--embodiment TAG] [--denoising-steps N] [--name NAME]
#
#     bash run_gr00t.sh 22011 ~/models/GR00T-N1.7-3B/nvidia/BF16 \
#         --backbone ~/models/Cosmos-Reason2-2B/nvidia/BF16
#
# The runtime is its package's (engines/gr00t/engine.toml, issue #229): the scout unpacks NVIDIA's Isaac-GR00T at its
# pinned commit into the folder of the package's version, ~/engines/gr00t/<version>, and installs its own locked
# environment there (.venv in the archive's one top folder); a start names that folder (CARAVAN_ENGINE_HOME) when the
# machine says it holds the version whole. $GR00T_HOME, the owner's word, overrules. A machine where the runtime was
# installed before the package — ~/Isaac-GR00T or ~/engines/gr00t, by the caravan's installer of before — runs it there
# until that install is removed. Nothing is installed here. gr00t_server.py runs with that environment's Python, offline:
# both folders come from the caravan's library, brought by the scout, and the hub is never asked.
set -euo pipefail
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "gr00t: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
ENGINE="$(engine_home gr00t "$HOME/Isaac-GR00T" "${GR00T_HOME:-}" "${CARAVAN_ENGINE_HOME:-}")"

die() { echo "gr00t: $*" >&2; exit 1; }

# The package's version holds the archive's one top folder, which names the commit; a home of before is the checkout itself.
if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ -z "${GR00T_HOME:-}" ]; then
  TOPS=("$ENGINE"/Isaac-GR00T-*/)
  [ "${#TOPS[@]}" -eq 1 ] && [ -d "${TOPS[0]}" ] \
    || die "no Isaac-GR00T in the package's version at $ENGINE: install the package gr00t on this machine again (the /engines page)"
  GR00T_HOME="${TOPS[0]%/}"
else
  GR00T_HOME="$ENGINE"
fi
PY="$GR00T_HOME/.venv/bin/python"

SERVER=""
for cand in "$(dirname "$0")/gr00t_server.py" "$HOME/gr00t_server.py"; do
  [ -f "$cand" ] && SERVER="$cand" && break
done
[ -n "$SERVER" ] || die "gr00t_server.py not found beside the launcher or in \$HOME"
[ -x "$PY" ] || die "no Isaac-GR00T at $GR00T_HOME — its .venv/bin/python is missing: install the package gr00t on this machine (the /engines page)"

export GR00T_HOME HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
exec "$PY" "$SERVER" "$@"
