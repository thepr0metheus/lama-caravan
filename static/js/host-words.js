import { CaravanIcon } from "./caravan-icons.js";
import { BOARD_CLOCK } from "./board-clock.js";
import { t } from "./i18n.js";
import { topology } from "./state.js";
import { Units } from "./units.js";
import { escapeHtml } from "./utils.js";

const LOOPBACK = new Set(["127.0.0.1", "localhost", "::1"]);

// The words a reboot, a poweroff or its schedule are confirmed with, as an i18n
// key: the controller's own machine takes the board down with it.
const HOST_POWER_TEXT = {
  reboot: ["hostRebootConfirmController", "hostRebootConfirmClient"],
  poweroff: ["hostPowerOffConfirmController", "hostPowerOffConfirmClient"],
  schedule: ["hostPowerSchedWarnController", "hostPowerSchedWarnClient"],
};

/**
 * The words the board says of a machine and its report: how old the report is, how long the machine has been silent, the scout's old-build mark, the firewall badge,
 * the uptime, where an address points and what power words a machine takes.
 */
export class HostWords {
  // Compact age for status lines: 45s / 12m / 5h / 3d.
  static _ageShort(seconds) {
    const s = Math.max(0, Math.floor(Number(seconds)));
    if (s < 90) return Units.age(s, "second");
    const m = Math.floor(s / 60);
    if (m < 90) return Units.age(m, "minute");
    const h = Math.floor(m / 60);
    if (h < 36) return Units.age(h, "hour");
    return Units.age(Math.floor(h / 24), "day");
  }

  // What a host's banner says about its scout's silence. ONE function for the
  // node builder and the board's live patcher: the same fact spelled in two
  // places drifts apart, and a fix in one of them lasts a single poll tick
  // (check_board_live_patch.py). The age is the controller's — time since the
  // last report it received, counted on the page from the report's `lastSeen`
  // (board-clock.js; issue #85: an age in the answer moved the picture every
  // second) — and a record with no report at all says so rather than "0s ago".
  // A machine read from the controller's file waits for its first report since
  // the start (`waiting`): when it was heard before is no figure the file keeps
  // (issue #105).
  static hostAgeText(node) {
    if (node?.waiting) return t("nodeScoutWaitingAge");
    const age = BOARD_CLOCK.since(node?.lastSeen);
    if (age === null) return t("nodeScoutNeverReported");
    return t("nodeScoutLastReport", { ago: HostWords._ageShort(age) });
  }

  // The banner of a host whose scout stopped answering. It lives on the node —
  // the machine — and not in the clients lane, since the scout reports the
  // machine and nothing about the clients on it (docs/scout-split.md). What the
  // operator can do about it is the machine's one ✕, in the node's header.
  // A 1.x scout names no version. It still reports the agents on its machine,
  // which the controller stopped reading — the chip says the scout is due for an
  // update rather than leaving an old one to look current. The controller and a
  // scout that names its version get nothing.
  static scoutOldChipHtml(node) {
    if (!node || node.role !== "host" || String(node.scoutVersion || "").trim()) return "";
    return `<span class="node-scout-old" data-t="node-scout-old" data-t-id="${escapeHtml(String(node.id || ""))}"
      title="${escapeHtml(t("nodeScoutOldTitle"))}">${CaravanIcon.html("warn")} ${escapeHtml(t("nodeScoutOld"))}</span>`;
  }

  static hostSilenceHtml(node) {
    if (!node || node.role !== "host" || node.online) return "";
    const id = escapeHtml(String(node.id || ""));
    // No report since the controller started: not silence — it has not been seen to keep any — and none of the
    // machine's figures is drawn until the report comes (nodeComputeHtml).
    if (node.waiting) {
      return `
        <div class="node-scout-waiting" data-t="node-scout-waiting" data-t-id="${id}">
          <span>${CaravanIcon.html("queue")} ${escapeHtml(t("nodeScoutWaiting"))}</span>
        </div>`;
    }
    return `
        <div class="node-scout-silent" data-t="node-scout-silent" data-t-id="${id}">
          <span>${CaravanIcon.html("warn")} ${escapeHtml(t("nodeScoutSilent"))} · <span data-live-hostage>${escapeHtml(HostWords.hostAgeText(node))}</span></span>
        </div>`;
  }

  // A machine's one ✕: let go of its scout — it forgets this controller and the
  // machine leaves the board — or, when the scout is silent, forget the machine
  // here. One button for both; its dialog says which of the two will happen.
  // The controller's own node has none: it is not a scout.
  static scoutDisconnectBtnHtml(node) {
    if (!node || node.role !== "host") return "";
    const id = escapeHtml(String(node.id || ""));
    return `<button class="node-disconnect-btn" type="button" data-t="node-disconnect" data-t-id="${id}"
      data-scout-disconnect="${id}" title="${escapeHtml(t("nodeDisconnectScoutTitle"))}"
      aria-label="${escapeHtml(t("nodeDisconnectScoutTitle"))}">${CaravanIcon.html("close")}</button>`;
  }

  // Small firewall-access badge (icon + tooltip) for an engine's port: who reaches it, by its machine's firewall — the scout's word,
  // Machine.ufw_access (1.3.656). Only an engine listens on the network now: Ollama and LM Studio bind their own address. A cell
  // listens on its machine's loopback since step 7 of the owner's plan (2026-11-08), and the controller reaches it through the
  // scout's door: a cell's card says nothing of its port's firewall, links no page of its own, and names no rule to run.
  static firewallBadge(fw) {
    if (!fw || !fw.state || fw.state === "unknown") return "";
    const from = (fw.allowedFrom || []).join(", ");
    const map = {
      all:        [CaravanIcon.html("public"), "Port open to all (Anywhere)"],
      open:       [CaravanIcon.html("unlocked"), "ufw inactive — port open to all"],
      restricted: [CaravanIcon.html("locked"), `Restricted: ${from} + localhost`],
      blocked:    [CaravanIcon.html("blocked"), "Blocked — no firewall rule allows this port"],
    };
    const [icon, tip] = map[fw.state] || ["", ""];
    if (!icon) return "";
    return `<span class="node-fw-badge fw-${escapeHtml(fw.state)}" title="${escapeHtml(tip)}">${icon}</span>`;
  }

  static formatUptime(sec) {
    const s = Math.floor(sec || 0);
    if (s < 60) return Units.age(s, "second");
    if (s < 3600) return Units.age(Math.floor(s / 60), "minute");
    const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
    return m > 0 ? `${Units.age(h, "hour")} ${Units.age(m, "minute")}` : Units.age(h, "hour");
  }

  // Whether this machine is the one the controller runs on (its scout says the
  // hostname): rebooting or powering it off takes the board down with it, so
  // its confirmations say so. The one reading of that fact on the page.
  static isControllerMachine(hostId) {
    return !!(topology?.nodes || []).find((n) => String(n.id) === String(hostId))?.controllerMachine;
  }

  // The machine behind an address its cells answer at: { key, name, address }.
  // The name is its node's — what its scout reports, the computer's hostname — and
  // the address is the node's too (where its cells are reached); the one place
  // the board's node headers, Routing's server groups and the nvidia-smi
  // sources name a machine from. Routing named the controller's machine by the
  // controller's old display name (over its own machine's cells) and every
  // other machine by its bare address. Loopback and the controller's own address
  // are the controller's machine: its node, or the name of the computer the
  // controller runs on when no scout reports from it. An address no node has is
  // said as the address — a name is never guessed.
  static machineAt(address) {
    const addr = String(address || "").trim();
    const nodes = topology?.nodes || [];
    const own = !addr || LOOPBACK.has(addr) || addr === String(topology?.server?.ip || "");
    const node = own ? nodes.find((n) => n.controllerMachine) : nodes.find((n) => String(n.ip || "") === addr);
    if (node) return { key: String(node.id), name: String(node.name || node.id), address: String(node.ip || addr) };
    if (own) {
      const address = String(topology?.server?.ip || addr || "127.0.0.1");
      return { key: "controller", name: String(topology?.server?.hostname || address), address };
    }
    return { key: addr, name: addr, address: addr };
  }

  // The name the board says machine `hostId` by: its node's — the one a person gave it there, else what its scout reports —, or the id
  // itself where the board has no such machine (#736).
  static nameOf(hostId) {
    const node = (topology?.nodes || []).find((n) => String(n.id) === String(hostId));
    return String(node?.name || hostId || "");
  }

  static hostPowerTextKey(hostId, what) {
    const [own, other] = HOST_POWER_TEXT[what];
    return HostWords.isControllerMachine(hostId) ? own : other;
  }

  // What a machine is, in its head and for a screen reader: the role word (translated), its own
  // name, and its address — one reading for the machine's card and its glance.
  static nodeRoleWord(n) {
    return n.role === "host" ? t("nodeRoleHost") : String(n.role || "");
  }

  static nodeGroupName(n) {
    const role = HostWords.nodeRoleWord(n);
    return `${role.charAt(0).toUpperCase()}${role.slice(1)} ${n.name || n.id}` + (n.ip ? ` · ${n.ip}` : "");
  }
}
