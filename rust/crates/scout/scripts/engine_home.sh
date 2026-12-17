#!/bin/bash
# One engines root (issue #7, the owner: "одна главная папка «движки», в ней подпапка с названием движка,
# в ней его файлы"). Every engine of the caravan lives in ~/engines/<name>: its venv, its clone, its build,
# its releases — all under that one folder, so an engine is found and removed by one path.
#
# An engine already installed in its old home KEEPS WORKING THERE — moving it is the owner's separate
# decision; a NEW install goes to the common root. An explicit override always wins.
#
# An engine with a package (issue #229, docs/engine-packages.md) is installed by the scout into a folder of its
# version, ~/engines/<engine>/<version>, marked .caravan-engine.json: its start names that folder
# (CARAVAN_ENGINE_HOME, which the controller exports when the machine says the version is installed), and the
# launcher passes it here as the fourth argument. ~/engines/<engine> holds the versions of a package or one home
# of before, never both: no home of before is made where a package's versions stand, and the scout's installer
# puts no version where a home of before stands.
#
# This file is the one home of the rule in the shell. The launchers source it (beside themselves, or in $HOME as
# the scout places it); the install scripts source it from the checkout or from $HOME. The rule's decision is
# rules::EngineHome, and the scout's readers keep its twin (paths.rs); scripts/check_engine_home.py runs this file
# against the same table of cases, contract/engine_home.json.
#
# engine_home NAME LEGACY [OVERRIDE] [PACKAGE] prints the home to use:
#   OVERRIDE non-empty     -> OVERRIDE            (the owner points where he wants)
#   PACKAGE non-empty      -> PACKAGE             (the version folder of the package the start runs on)
#   LEGACY is a directory  -> LEGACY              (an engine already installed stays)
#   ~/engines/<engine> holds a version (a folder with .caravan-engine.json) -> nothing, and it fails, saying why
#   else                   -> $HOME/engines/NAME  (a new install joins the common root)
# NAME may carry subfolders of the engine (personaplex/venv): one engine, several folders, one rule each; its
# engine is the first of them.
engine_home() {
  if [ -n "${3:-}" ]; then printf '%s\n' "$3"; return 0; fi
  if [ -n "${4:-}" ]; then printf '%s\n' "$4"; return 0; fi
  if [ -d "$2" ]; then printf '%s\n' "$2"; return 0; fi
  local __eh_mark
  for __eh_mark in "$HOME/engines/${1%%/*}"/*/.caravan-engine.json; do
    if [ -e "$__eh_mark" ]; then
      echo "engine_home: $HOME/engines/${1%%/*} holds the versions of a package (${__eh_mark%/.caravan-engine.json}): a start runs on the version it names (CARAVAN_ENGINE_HOME), and no home of before is made there" >&2
      return 1
    fi
  done
  printf '%s\n' "$HOME/engines/$1"
}
