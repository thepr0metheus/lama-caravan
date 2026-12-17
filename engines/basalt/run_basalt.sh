#!/bin/bash
# Basalt cell launcher: one .basalt pack on a Blackwell primary, on the release of its package (engines/basalt/engine.toml).
# Usage: run_basalt.sh PORT [--context N] [--parallel N] [--kv TYPE] [--vision MODE] [--resident-budget-gib N|auto]
#                       [--conversation-cache-mib N] [--gpu 0,1 [--gpu-mode peer|split] [--gpu-share A,B]] MODEL.basalt
# Options stand anywhere around PORT and MODEL: the line of a build on values puts them between the two, as the commands of its aliases
# (#651), and the line of a build still on its fields puts its cache after the pack (#618). A flag the launcher does not know, or a word
# beyond PORT and MODEL, is refused in words before anything runs: it would be taken for the port or the pack, or lost without a word.
#
# The scout installs the release into the folder of its version, ~/engines/basalt/<version>: the archive unpacked there, its .venv
# made beside bin/basalt (docs/engine-packages.md). A start names that folder (CARAVAN_ENGINE_HOME) when the machine has it installed.
# A machine where the release was installed before the package — by this launcher, under releases/ of ~/basalt or ~/engines/basalt —
# runs it there until that install is removed. Nothing is installed here.
set -euo pipefail
CONTEXT=32768
PARALLEL=1
KV=auto
VISION=off
BUDGET=auto
CACHE=0
ARGS=()
CARDS=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --gpu|--gpu-mode|--gpu-share)
      [ "$#" -ge 2 ] || { echo "basalt: $1 needs a value" >&2; exit 2; }
      CARDS+=("$1" "$2")
      shift ;;
    --context|--parallel|--kv|--vision|--resident-budget-gib|--conversation-cache-mib)
      [ "$#" -ge 2 ] || { echo "basalt: $1 needs a value" >&2; exit 2; }
      case "$1" in --context) CONTEXT="$2" ;; --parallel) PARALLEL="$2" ;; --kv) KV="$2" ;; --vision) VISION="$2" ;; --resident-budget-gib) BUDGET="$2" ;; --conversation-cache-mib) CACHE="$2" ;; esac
      shift ;;
    -*) echo "basalt: unknown flag $1: the launcher takes --context, --parallel, --kv, --vision, --resident-budget-gib and --conversation-cache-mib" >&2; exit 2 ;;
    *) ARGS+=("$1") ;;
  esac
  shift
done
[ "${#ARGS[@]}" -le 2 ] || { echo "basalt: one port and one pack, and ${ARGS[2]} is a third word" >&2; exit 2; }
PORT="${ARGS[0]:-8080}"
MODEL="${ARGS[1]:-}"
refuse() { echo "basalt: $*" >&2; exit 1; }
[[ "$PORT" =~ ^[0-9]+$ ]] && ((10#$PORT >= 1 && 10#$PORT <= 65535)) || refuse "port must be 1..65535"
[[ "$CONTEXT" =~ ^[0-9]+$ ]] && ((10#$CONTEXT == 0 || (10#$CONTEXT >= 256 && 10#$CONTEXT <= 1048576))) || refuse "context must be 256..1048576, or 0 for the trained window"
[[ "$PARALLEL" =~ ^[1-8]$ ]] || refuse "parallel must be 1..8"
case "$KV" in auto|fp16|int8|q4_0|k8v4|fp8) ;; *) refuse "unknown KV cache type: $KV" ;; esac
# The operator's budget of experts in RAM, whole GiB (#328); auto leaves it to the start's weighing (#327) or the engine.
[[ "$BUDGET" == auto || ( "$BUDGET" =~ ^[0-9]+$ && 10#$BUDGET -ge 1 && 10#$BUDGET -le 4096 ) ]] || refuse "resident budget must be 1..4096 GiB, or auto"
# The conversation cache, MiB of RAM for parked conversations (#618); 0 is none, the engine's own default. -1, llama.cpp's no limit, is no budget.
[[ "$CACHE" =~ ^[0-9]{1,7}$ ]] && ((10#$CACHE <= 1048576)) || refuse "conversation cache must be 0..1048576 MiB, 0 for none"
[[ "$(uname -s)" == Linux && "$(uname -m)" == x86_64 ]] || refuse "this release needs Linux x86-64 and a Blackwell GPU"
[[ "$MODEL" == *.basalt && -f "$MODEL" ]] || refuse "choose a complete .basalt pack from the model library"
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder the start names (issue #229),
# then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "basalt: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
ENGINE_HOME="$(engine_home basalt "$HOME/basalt" "${BASALT_HOME:-}" "${CARAVAN_ENGINE_HOME:-}")"
if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$ENGINE_HOME" = "$CARAVAN_ENGINE_HOME" ]; then
  # The package's version: the archive's one top folder, basalt-v<version>-linux-x64.
  RELEASES=("$ENGINE_HOME"/basalt-*-linux-x64)
  [ "${#RELEASES[@]}" -eq 1 ] && [ -d "${RELEASES[0]}" ] || refuse "no Basalt release in the package's version at $ENGINE_HOME — install it again"
  RELEASE="${RELEASES[0]}"
else
  # A home of before: the one release this launcher installed there, with the mark it wrote last.
  RELEASE="$ENGINE_HOME/releases/basalt-v0.3.2-linux-x64"
  [ -f "$RELEASE/.caravan-installed" ] || refuse "no Basalt at $ENGINE_HOME — install the package basalt on this machine"
fi
VENV="$RELEASE/.venv"
[ -x "$VENV/bin/python" ] && [ -x "$RELEASE/bin/basalt" ] || refuse "the Basalt release at $RELEASE has no .venv/bin/python or bin/basalt — install it again"
HELPER="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/basalt_launch.py"
"$VENV/bin/python" "$HELPER" --release "$RELEASE" --model "$MODEL" ${CARDS[@]+"${CARDS[@]}"} --check-gpu
exec "$VENV/bin/python" "$HELPER" --release "$RELEASE" --port "$PORT" --model "$MODEL" --context "$CONTEXT" --parallel "$PARALLEL" --kv "$KV" --vision "$VISION" --resident-budget-gib "$BUDGET" --conversation-cache-mib "$CACHE" --work "$PWD/.basalt" ${CARDS[@]+"${CARDS[@]}"}
