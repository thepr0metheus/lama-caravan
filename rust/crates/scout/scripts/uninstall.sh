#!/usr/bin/env bash
# uninstall.sh — take caravan-scout off this machine.
#
#   ~/caravan-scout/current/scripts/uninstall.sh
#
# Stops every cell the scout runs (so no llama-server is left holding a GPU
# with nobody to stop it), then the service (systemd on Linux, the launchd
# agent on a Mac), and removes it together with the scout's own files here:
# the program, config.json, state.json, the service and cell logs, var/.
#
# What stays, because it is expensive to make and the scout did not own it
# alone: the llama.cpp build (~/llama.cpp), the model cache
# (~/llama-model-cache), the engines installed from the controller's /engines
# (~/engines: each in the folder of its version). And state.json, when a cell
# may still run: it is the one record of such a cell.
# The end of the output names each, with the command that removes it.
#
# On the controller the machine's node says its scout went silent; remove it
# there with its ✕ (or remove it there FIRST: the controller then lets go of
# the scout itself).

set -euo pipefail

INSTALL_DIR="${CARAVAN_SCOUT_HOME:-${HOME}/caravan-scout}"
GREEN='\033[0;32m'; YELLOW='\033[1;33m'; NC='\033[0m'
info() { echo -e "${GREEN}[uninstall]${NC} $*"; }
warn() { echo -e "${YELLOW}[warn]${NC}   $*"; }
have() { command -v "$1" &>/dev/null; }
on_linux() { [[ "$(uname -s)" == "Linux" ]]; }
on_macos() { [[ "$(uname -s)" == "Darwin" ]]; }

# Read as install.sh reads it, with no python3: a Mac may have none.
PORT=""
if [[ -f "$INSTALL_DIR/config.json" ]]; then
  PORT="$(sed -n 's/.*"listenPort": *\([0-9][0-9]*\).*/\1/p' "$INSTALL_DIR/config.json" | head -1)"
fi
PORT="${PORT:-8092}"

# ── 1. stop the cells, through the scout itself ──────────────────────────────
# With a fleet token configured the scout asks for it; it is read from the
# config file here and sent as a header, never printed.
ALL_STOPPED=""
if ! curl -fsS -o /dev/null "http://127.0.0.1:${PORT}/api/health" 2>/dev/null; then
  warn "the scout does not answer on :${PORT} — its cells, if any, are left as they are"
elif ! have python3; then
  warn "no python3 here to ask the scout to stop its cells — its cells, if any, are left as they are"
else
  info "Stopping the scout's cells..."
  if python3 - "$INSTALL_DIR/config.json" "$PORT" <<'PYEOF'
import json, sys, urllib.request
path, port = sys.argv[1], sys.argv[2]
try:
    token = str(json.load(open(path)).get("controllerToken") or "")
except Exception:
    token = ""
headers = {"Content-Type": "application/json"}
if token:
    headers["X-Caravan-Token"] = token
req = urllib.request.Request(f"http://127.0.0.1:{port}/api/llama-node/stop", data=b"{}",
                             headers=headers, method="POST")
with urllib.request.urlopen(req, timeout=60) as resp:
    body = json.loads(resp.read().decode("utf-8") or "{}")
results = body.get("results", [body])
stopped = sum(1 for r in results if r.get("ok"))
print(f"  stopped: {stopped} of {len(results)}")
sys.exit(stopped != len(results))
PYEOF
  then
    ALL_STOPPED=yes
  else
    warn "not every cell was stopped — see above"
  fi
fi

# ── 2. the service ────────────────────────────────────────────────────────────
if on_linux; then
  UNIT="${HOME}/.config/systemd/user/caravan-scout.service"
  systemctl --user disable --now caravan-scout.service 2>/dev/null || true
  rm -f "$UNIT"
  systemctl --user daemon-reload 2>/dev/null || true
  info "systemd user service removed"
elif on_macos; then
  # The agent install.sh loads into the session of this user (gui/<uid>); `unload` is the older word for the same.
  PLIST="${HOME}/Library/LaunchAgents/com.caravan-scout.plist"
  launchctl bootout "gui/$(id -u)/com.caravan-scout" 2>/dev/null || launchctl unload "$PLIST" 2>/dev/null || true
  rm -f "$PLIST"
  info "launchd agent removed"
fi

# What the scout showed of the library goes with it: a little shell does this when the scout ends, and if that was killed too, it goes here.
if on_linux; then
  fusermount3 -u -z "$INSTALL_DIR/library-view" 2>/dev/null || true
fi

# ── 3. the scout's own files ─────────────────────────────────────────────────
rm -rf "$INSTALL_DIR/config.json" "$INSTALL_DIR/config.tmp" \
       "$INSTALL_DIR/state.tmp" "$INSTALL_DIR/var" "$INSTALL_DIR/llama-node-configs" \
       "$INSTALL_DIR/caravan-scout.log" "$INSTALL_DIR/caravan-scout.err.log" "$INSTALL_DIR/engine-logs" \
       "$INSTALL_DIR/library-view" "$INSTALL_DIR/cell-logs"
info "config, cell artifacts and logs removed"
if [[ -n "$ALL_STOPPED" ]]; then
  # With the copies of it that did not read once (state.json.unread).
  rm -f "$INSTALL_DIR/state.json" "$INSTALL_DIR/state.json.unread"*
  info "state removed"
elif [[ -f "$INSTALL_DIR/state.json" ]]; then
  warn "state.json stays: it names the cells that may still run here, and a scout installed here again takes them up by it"
fi

echo ""
info "━━━ caravan-scout is off this machine ━━━"
echo "  Left in place — remove what you no longer need:"
[[ -d "${HOME}/llama.cpp" ]] && echo "    llama.cpp build : rm -rf ~/llama.cpp"
[[ -d "${HOME}/llama-model-cache" ]] && echo "    model cache     : rm -rf ~/llama-model-cache"
[[ -d "${HOME}/engines" ]] && echo "    engines         : rm -rf ~/engines"
[[ -f "$INSTALL_DIR/state.json" ]] && echo "    record of cells : rm $INSTALL_DIR/state.json"
echo ""
# Last, for this script stands inside it.
rm -rf "$INSTALL_DIR/releases" "$INSTALL_DIR/current"
rmdir "$INSTALL_DIR" 2>/dev/null || true
