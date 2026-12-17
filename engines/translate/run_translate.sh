#!/bin/bash
# NLLB text-translation cell launcher (CARAVAN command-cell ready).
# Text in one language -> text in another. The half of the cascade that the
# speech cell deliberately does not do: whisper gives you the source words,
# this gives you the translation, and you can look at both.
#
# Usage: run_translate.sh <port> <model-folder> [src_lang] [tgt_lang]
#        model-folder: the checkpoint directory on this machine
#        languages: FLORES-200 (eng_Latn, rus_Cyrl); short codes work too
#
# An older saved start may still pass a repository and a separate folder. Pass both to the server so it can check they agree.
#
# The model is read OFFLINE, always (issue #228): the library's folder, which the
# caravan's /hf downloads the checkpoint into (<name>/<author>/default). Nothing
# is downloaded here: a model that is not there is a cell that says so. The HF
# cache the cell downloaded into by itself before #228 is read by nothing since
# #436, though a line of before still names it (HUGGINGFACE_HUB_CACHE).
#
# The engine — torch and Hugging Face's transformers — is the package's (engines/translate/engine.toml): the scout installs it
# into the folder of its version, ~/engines/translate/<version>, its venv in venv/ there, and a start names that folder
# (CARAVAN_ENGINE_HOME) when the machine has it installed. Before the package this cell ran on the venv of the seamless cell
# (~/seamless-venv), and a machine that still has it runs there until it is removed. Nothing is installed here.
#
# LICENCE: NLLB-200 weights are CC-BY-NC-4.0 — non-commercial, like SeamlessM4T
# and unlike whisper.
set -e
PORT="${1:-22040}"
MODEL="${2:-}"
SRC="${3:-eng_Latn}"
TGT="${4:-rus_Cyrl}"

# One engines root (issue #7): the rule lives in engine_home.sh — override, then the version folder of the package the start
# names (issue #229: its venv is the package's), then the old home if it is still there (the seamless venv this cell shared),
# else ~/engines/<name>.
# The [ -f ] guards are for bash 3.2 (macOS): a failed "." exits the shell there even inside ||.
if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"
elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"
else echo "translate: engine_home.sh not found beside the launcher or in \$HOME" >&2; exit 1; fi
VENV="$(engine_home translate "$HOME/seamless-venv" "${VENV:-}" "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")"

if [ ! -x "$VENV/bin/python" ]; then
  if [ -n "${CARAVAN_ENGINE_HOME:-}" ] && [ "$VENV" = "$CARAVAN_ENGINE_HOME/venv" ]; then
    echo "translate: the package's version at $CARAVAN_ENGINE_HOME has no venv/bin/python — install it again" >&2
  else
    echo "translate: no engine at $VENV — install the package translate on this machine (/engines)" >&2
  fi
  exit 1
fi

SERVER=""
for cand in "$(dirname "$0")/translate_server.py" "$HOME/translate_server.py"; do
  [ -f "$cand" ] && SERVER="$cand" && break
done
if [ -z "$SERVER" ]; then
  echo "translate: translate_server.py not found beside the launcher or in \$HOME" >&2
  exit 1
fi

exec "$VENV/bin/python" "$SERVER" "$PORT" "$MODEL" "$SRC" "$TGT" ${5:+"$5"}
