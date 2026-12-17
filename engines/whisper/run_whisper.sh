#!/bin/bash
# Launch the whisper server with faster-whisper's bundled cuDNN/cuBLAS
# on the library path. Usage: run_whisper.sh [port] [size or local folder] [the size's folder]
#
# The scout installs faster-whisper from its package (engines/whisper/engine.toml) into the folder of its version,
# ~/engines/whisper/<version>, its venv in venv/ there, and a start names that folder (CARAVAN_ENGINE_HOME) when the
# machine has it installed. A machine where whisper was installed before the package (~/wsr) runs that venv until it is
# removed. Nothing is installed here.
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (issue #229: its venv is the package's), then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "whisper: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
VENV="$(engine_home whisper "$HOME/wsr" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")" || exit 1
if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/venv" ]; then
    echo "whisper: the package's version at $CARAVAN_ENGINE_HOME has no venv/bin/python — install it again" >&2
  else
    echo "whisper: no faster-whisper at $VENV — install the package whisper on this machine (/engines)" >&2
  fi
  exit 1
fi
SITE=$("$VENV/bin/python" -c "import site;print(site.getsitepackages()[0])")
export LD_LIBRARY_PATH="$SITE/nvidia/cudnn/lib:$SITE/nvidia/cublas/lib:$LD_LIBRARY_PATH"
export HF_HUB_OFFLINE=1
SERVER="$(dirname "$0")/whisper_server.py"
[ -f "$SERVER" ] || SERVER="$HOME/whisper_server.py"
exec "$VENV/bin/python" "$SERVER" "${1:-8000}" "${2:-}" "${3:-}"
