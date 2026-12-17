#!/bin/bash
# Voice-clone TTS cell launcher (CARAVAN command-cell ready).
# Usage: run_tts.sh [port] [engine]
#        engine: xtts | cosyvoice | f5 | mock
# Run several engines on different ports to A/B them from the client app:
#     bash run_tts.sh 8021 xtts
#     bash run_tts.sh 8022 cosyvoice
#     bash run_tts.sh 8023 f5
#
# The engines are the package's (engines/voice-clone/engine.toml): the scout installs it into the folder of its version,
# ~/engines/voice-clone/<version> — CosyVoice's source in CosyVoice/ there with Matcha-TTS in place, and a venv an engine,
# venv-<engine> — and a start names that folder (CARAVAN_ENGINE_HOME) when the machine has it installed. A machine where the
# engines were installed before the package (~/tts-<engine>, ~/CosyVoice) runs those until they are removed. No engine is
# installed here, and no weights are fetched (#310): each engine reads its own from the caravan's library, by the package's table
# tts_weights.json beside the server (#518), and a cell whose weights are not there says what to put where.
set -e
# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (issue #229: its venv of the engine, its CosyVoice source), then the old home if it is still there, else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "tts: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
PORT="${1:-8021}"
ENGINE="${2:-xtts}"
case "$ENGINE" in
  xtts|cosyvoice|f5|mock) ;;
  *) echo "tts: unknown engine '$ENGINE' (xtts|cosyvoice|f5|mock)" >&2; exit 1 ;;
esac
VENV="$(engine_home "tts-$ENGINE" "$HOME/tts-$ENGINE" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv-$ENGINE}")"
# CosyVoice's source in the version's folder: CosyVoice/, where the install laid the archive's top folder.
COSY="$(engine_home cosyvoice "$HOME/CosyVoice" "" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/CosyVoice}")"

if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/venv-$ENGINE" ]; then
    echo "tts[$ENGINE]: the package's version at $CARAVAN_ENGINE_HOME has no venv-$ENGINE/bin/python — install it again" >&2
  else
    echo "tts[$ENGINE]: no engine at $VENV — install the package voice-clone on this machine (/engines)" >&2
  fi
  exit 1
fi

export COQUI_TOS_AGREED=1
# The weights are the library's (#310): Hugging Face stays offline, and nothing fetches a model here — CosyVoice2's from
# ModelScope included, which this launcher fetched at a first start until #310. Its folder of before is the server's to read
# (tts_server.py, CosyVoiceEngine.BEFORE; COSYVOICE_MODEL, when it is set, names another).
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
if [ "$ENGINE" = "cosyvoice" ]; then
  export PYTHONPATH="$COSY:$COSY/third_party/Matcha-TTS:$PYTHONPATH"
fi
HERE="$(cd "$(dirname "$0")" && pwd)"
SERVER="$HERE/tts_server.py"
[ -f "$SERVER" ] || SERVER="$HOME/tts_server.py"
exec "$VENV/bin/python" "$SERVER" "$PORT" "$ENGINE"
