#!/usr/bin/env bash
# Puts caravan-scout on this machine: the sidecar that lends the machine's GPU or CPU to a LAMA CARAVAN controller, or, on a Mac, reports
# the machine to it. The controller named below wrote this text and hands out the programs it names, so the two cannot differ.
#
#   curl -fsSL @@CONTROLLER@@/scout/install.sh | bash
#
# On Linux it installs python3 where the machine has none and starts the scout as a systemd user service. It installs no engine: llama.cpp
# and whisper, which it installed before, are packages now, installed on the machine from the controller's /engines (#229, #420), and their
# options of before (--skip-llama, --llama-tag <tag>, --skip-whisper) do nothing and say so. On a Mac with Apple Silicon the scout reports
# the machine and runs no cells: it starts as a launchd agent of this user, and nothing else is installed.
# Either way it waits until the scout answers and prints the address to enter on the controller: ＋ Add scout. The controller pairs the
# scout itself and hands it its fleet token: there is nothing to edit here. Safe to run again. ~/caravan-scout/current/scripts/uninstall.sh
# takes the scout off.

set -euo pipefail

# All of it in one function: bash reads the whole of it before it runs a line. A download cut short then runs nothing, and a command that reads its
# input does not eat the rest of the script, which comes through that same input.
main() {
CONTROLLER="@@CONTROLLER@@"
# The scouts this controller hands out, a line each: the machine as `uname -s`-`uname -m` names it, the scout's platform, the commit it was
# built from and the sum of its bundle.
BUNDLES="@@BUNDLES@@"
SCOUT_HOME="${CARAVAN_SCOUT_HOME:-${HOME}/caravan-scout}"
# The launchd agent of a Mac: the name the scripts of the scout know it by (scripts/uninstall.sh).
AGENT_LABEL="com.caravan-scout"

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; BOLD='\033[1m'; NC='\033[0m'
info()  { echo -e "${GREEN}[install]${NC} $*"; }
warn()  { echo -e "${YELLOW}[warn]${NC}   $*"; }
err()   { echo -e "${RED}[error]${NC}  $*" >&2; }
have()  { command -v "$1" &>/dev/null; }
# A Linux machine has sha256sum, a Mac has shasum (and a newer one sha256sum too).
sum_of() { if have sha256sum; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
# The word for an option of before ($1) of an engine ($2) this script installed then.
does_nothing() { warn "$1 does nothing now: $2 is installed from the controller's /engines, not here"; }

# llama.cpp (#420) and whisper (#229) are packages now, installed from /engines: their options of before do nothing, and say so, so that a
# command saved with them still runs. --llama-tag takes its tag along.
while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-llama)   does_nothing "$1" llama.cpp ;;
    --llama-tag)    does_nothing "$1" llama.cpp
                    if [[ $# -gt 1 ]]; then shift; fi ;;
    --skip-whisper) does_nothing "$1" whisper ;;
    *) err "unknown arg: $1"; exit 1 ;;
  esac
  shift
done

# ── 1. a machine this controller has a scout for ──────────────────────────────────
SYSTEM="$(uname -s)-$(uname -m)"
PLATFORM=""; COMMIT=""; BUNDLE_SHA256=""; KINDS=""
while read -r system platform commit sum; do
  KINDS="${KINDS:+${KINDS}, }${system}"
  if [[ "$system" == "$SYSTEM" ]]; then
    PLATFORM="$platform"; COMMIT="$commit"; BUNDLE_SHA256="$sum"
  fi
done <<< "$BUNDLES"
if [[ -z "$PLATFORM" ]]; then
  err "this controller hands out a scout for ${KINDS}, and this machine is ${SYSTEM}"
  exit 1
fi
ON_MAC=0
if [[ "$(uname -s)" == "Darwin" ]]; then
  ON_MAC=1
fi
SERVICE_TOOL="systemctl"
if [[ $ON_MAC -eq 1 ]]; then
  SERVICE_TOOL="launchctl"
fi
for tool in curl tar "$SERVICE_TOOL"; do
  have "$tool" || { err "${tool} is required here"; exit 1; }
done
have sha256sum || have shasum || { err "sha256sum or shasum is required here"; exit 1; }

# ── 2. the program, checked against the sum its controller named ──────────────────
RELEASE="${SCOUT_HOME}/releases/${COMMIT}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
info "Fetching the scout ${COMMIT} for ${PLATFORM} from ${CONTROLLER}..."
curl -fsSL "${CONTROLLER}/scout/bundle.tar.gz?platform=${PLATFORM}" -o "${WORK}/bundle.tar.gz"
if [[ "$(sum_of "${WORK}/bundle.tar.gz")" != "${BUNDLE_SHA256}" ]]; then
  err "what arrived is not what the controller named: nothing was changed"
  exit 1
fi
mkdir -p "${WORK}/release"
tar -xzf "${WORK}/bundle.tar.gz" -C "${WORK}/release"
"${WORK}/release/caravan-scout" --version >/dev/null || { err "the program does not run on this machine: nothing was changed"; exit 1; }
mkdir -p "${SCOUT_HOME}/releases"
rm -rf "$RELEASE"
mv "${WORK}/release" "$RELEASE"
ln -sfn "releases/${COMMIT}" "${SCOUT_HOME}/current"

# A machine that ran the scout before keeps its pairing, its cells' records and its cache's settings.
OLD_HOME="${HOME}/projects/caravan-scout"
for name in config.json state.json; do
  if [[ -f "${OLD_HOME}/${name}" && ! -f "${SCOUT_HOME}/${name}" ]]; then
    cp -p "${OLD_HOME}/${name}" "${SCOUT_HOME}/${name}"
    info "Kept ${name} of the scout that ran here before"
  fi
done

# A new machine has no config yet: the scout makes one when it is paired, and until then it listens on its default.
PORT=""
if [[ -f "${SCOUT_HOME}/config.json" ]]; then
  PORT="$(sed -n 's/.*"listenPort": *\([0-9][0-9]*\).*/\1/p' "${SCOUT_HOME}/config.json" | head -1)"
fi
PORT="${PORT:-8092}"

# ── 3. what the cells need: python3, and no engine ────────────────────────────────
# An engine is a package, which the controller installs on this machine from its /engines into the folder of its version (#229). llama.cpp
# is one too: this step built it into ~/llama.cpp before #420, and a machine that has that build keeps running it until it is removed.
if [[ $ON_MAC -eq 1 ]]; then
  info "macOS: the scout reports this machine and runs no cells here, so nothing is installed for them"
else
  # The cells' servers run on python3.
  if ! have python3; then
    info "Installing Python 3..."
    sudo apt-get update -qq && sudo apt-get install -y python3
  fi
  info "No engine is installed here: llama.cpp and the others are installed on this machine from the controller's /engines"
fi

# ── 4. the service: installed, started, and kept after logout ─────────────────────
if [[ $ON_MAC -eq 1 ]]; then
  info "Installing the launchd agent..."
  AGENT="${HOME}/Library/LaunchAgents/${AGENT_LABEL}.plist"
  DOMAIN="gui/$(id -u)"
  mkdir -p "$(dirname "$AGENT")"
  # KeepAlive starts the scout again whenever it ends, as Restart=always does on Linux: a scout that took a new release ends for this. Cells
  # must survive the scout's restart, so launchd leaves the rest of its process group alone (AbandonProcessGroup, KillMode=process on Linux).
  # launchd never cuts the log it writes: the scout keeps it under 16 MiB itself (plumbing log_cap.rs).
  cat > "$AGENT" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>${AGENT_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>${SCOUT_HOME}/current/caravan-scout</string>
    <string>--config</string>
    <string>${SCOUT_HOME}/config.json</string>
    <string>--state</string>
    <string>${SCOUT_HOME}/state.json</string>
  </array>
  <key>WorkingDirectory</key>
  <string>${SCOUT_HOME}</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>CARAVAN_SCOUT_ROOT</key>
    <string>${SCOUT_HOME}/current</string>
    <key>LAMA_CARAVAN_SERVER_CELLS_DIR</key>
    <string>${SCOUT_HOME}/var/server-cells</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>ThrottleInterval</key>
  <integer>3</integer>
  <key>AbandonProcessGroup</key>
  <true/>
  <key>ExitTimeOut</key>
  <integer>15</integer>
  <key>StandardOutPath</key>
  <string>${SCOUT_HOME}/caravan-scout.log</string>
  <key>StandardErrorPath</key>
  <string>${SCOUT_HOME}/caravan-scout.log</string>
</dict>
</plist>
PLIST
  # launchd reads the file only when it loads it: a scout that runs is taken down first, and its agent loaded anew.
  if launchctl print "${DOMAIN}/${AGENT_LABEL}" >/dev/null 2>&1; then
    launchctl bootout "${DOMAIN}/${AGENT_LABEL}" 2>/dev/null || true
    for _ in $(seq 1 20); do
      launchctl print "${DOMAIN}/${AGENT_LABEL}" >/dev/null 2>&1 || break
      sleep 0.5
    done
  fi
  launchctl enable "${DOMAIN}/${AGENT_LABEL}" 2>/dev/null || true
  # An agent runs in the session of a user logged in at the screen: without one, nothing starts it, now or at boot.
  if ! launchctl bootstrap "$DOMAIN" "$AGENT"; then
    err "launchd did not start the scout: ${DOMAIN} is the session of ${USER} logged in at the screen"
    err "turn on automatic login for ${USER} (System Settings → Users & Groups), log in once, and run this again"
    exit 1
  fi
else
  info "Installing the systemd user service..."
  UNIT_DIR="${HOME}/.config/systemd/user"
  mkdir -p "$UNIT_DIR"
  rm -f "${UNIT_DIR}/caravan-scout.service.d/rust.conf"
  cat > "${UNIT_DIR}/caravan-scout.service" <<UNIT
[Unit]
Description=Caravan Scout (lama-caravan client agent)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=${SCOUT_HOME}
Environment=CARAVAN_SCOUT_ROOT=${SCOUT_HOME}/current
Environment=LAMA_CARAVAN_SERVER_CELLS_DIR=${SCOUT_HOME}/var/server-cells
ExecStart=${SCOUT_HOME}/current/caravan-scout --config ${SCOUT_HOME}/config.json --state ${SCOUT_HOME}/state.json
Restart=always
RestartSec=3
# Cells must survive the scout's restart: the next one holds them again.
KillMode=process
TimeoutStopSec=15

[Install]
WantedBy=default.target
UNIT
  systemctl --user daemon-reload
  systemctl --user enable caravan-scout.service >/dev/null
  systemctl --user restart caravan-scout.service
  # Without lingering, a user service stops at logout and does not start at boot.
  if [[ "$(loginctl show-user "$USER" -p Linger --value 2>/dev/null)" != "yes" ]]; then
    loginctl enable-linger "$USER" 2>/dev/null \
      || sudo loginctl enable-linger "$USER" \
      || warn "could not keep the scout running after logout — run: sudo loginctl enable-linger $USER"
  fi
fi

# ── 5. the firewall lets the controller in ────────────────────────────────────────
# The controller reaches this machine on the scout's port alone: the cells listen on 127.0.0.1, and it reaches them through the scout.
if [[ $ON_MAC -eq 1 ]]; then
  FIREWALL="/usr/libexec/ApplicationFirewall/socketfilterfw"
  if [[ -x "$FIREWALL" ]] && "$FIREWALL" --getglobalstate 2>/dev/null | grep "enabled" >/dev/null; then
    warn "the macOS firewall is on: the controller needs port ${PORT}. Allow incoming connections for caravan-scout"
    warn "when this Mac asks on its screen, or in System Settings → Network → Firewall → Options (again after the scout updates itself)"
  fi
elif have ufw && sudo -n true 2>/dev/null && sudo ufw status 2>/dev/null | grep "Status: active" >/dev/null; then
  if ! sudo ufw status 2>/dev/null | grep -E "^${PORT}(/tcp)?\b" >/dev/null; then
    info "Opening port ${PORT}/tcp in ufw for the controller..."
    sudo ufw allow "${PORT}/tcp" comment 'caravan-scout' >/dev/null || warn "could not open ${PORT}/tcp — run: sudo ufw allow ${PORT}/tcp"
  fi
elif have ufw; then
  warn "If ufw is active here, the controller needs port ${PORT}: sudo ufw allow ${PORT}/tcp"
fi

# ── 6. wait until the scout answers, then say where it is ─────────────────────────
info "Waiting for the scout to answer on :${PORT}..."
ANSWER=""
for _ in $(seq 1 30); do
  ANSWER="$(curl -fsS "http://127.0.0.1:${PORT}/api/pairing" 2>/dev/null || true)"
  [[ -n "$ANSWER" ]] && break
  sleep 1
done
if [[ -z "$ANSWER" ]]; then
  err "the scout did not answer on :${PORT} within 30 s"
  if [[ $ON_MAC -eq 1 ]]; then
    err "see: tail -n 50 ${SCOUT_HOME}/caravan-scout.log"
  else
    err "see: journalctl --user -u caravan-scout.service -n 50"
  fi
  exit 1
fi
ADDRESS="$(echo "$ANSWER" | sed -n 's/.*"ip": *"\([^"]*\)".*/\1/p' | head -1)"

echo ""
info "━━━ caravan-scout is running ━━━"
echo -e "  Address : ${BOLD}${ADDRESS:-?}${NC}"
echo -e "  Port    : ${BOLD}${PORT}${NC}"
echo ""
if echo "$ANSWER" | grep -q '"controllerUrl": *"[^"]'; then
  echo "  Already paired with a controller — it keeps reporting there."
else
  echo "  Now on the board: ＋ Add scout,"
  echo -e "  and enter ${BOLD}${ADDRESS:-?}${NC} with port ${BOLD}${PORT}${NC}. That is all."
fi
echo ""
}

main "$@"
