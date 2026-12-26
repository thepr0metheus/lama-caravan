// The question of the board's crash banner (suspect-banner.js) before a machine goes back to an earlier build of llama.cpp: what will happen (from → to, the cells keep
// running) and what is left if the restored build misbehaves too. A restore names its machine always — the controller keeps no llama.cpp of its own since #428 — and that
// machine's scout does it. The window goes with the banner (#431).
import { settleAppConfirm } from "./dialogs.js";
import { t } from "./i18n.js";
import { ui } from "./state.js";
import { $, api, escapeHtml, toast } from "./utils.js";

export class RestoreBuildWindow {
  /** `build`: { id, version, commit }, the archived build; `host`: { hostId, name, version }, the machine and the build it runs. */
  constructor(build, host) { Object.assign(this, { build, host }); }

  static version(word) { return String(word || "").replace("version: ", "b").split("\n")[0]; }

  get rows() {
    const { build, host } = this;
    return [[t("restoreFrom"), `${RestoreBuildWindow.version(host.version) || "?"} · ${host.name || host.hostId}`], [t("restoreTo"), RestoreBuildWindow.version(build.version || build.commit || build.id)]];
  }

  open() {
    $("confirmTitle").textContent = t("restoreBuildTitle");
    $("confirmText").textContent = `${t("restoreBuildText")} ${t("restoreBuildRecoveryHost")}`;
    $("confirmMeta").hidden = false;
    $("confirmMeta").innerHTML = this.rows.map(([label, value]) => `<div><span>${escapeHtml(label)}</span><strong>${escapeHtml(value)}</strong></div>`).join("");
    $("confirmPath").textContent = this.build.id;
    $("confirmDelete").textContent = t("restoreBuild");
    $("confirmDelete").classList.add("danger");
    ui.pendingConfirm = () => this.restore();
    $("confirmOverlay").hidden = false;
  }

  /** The machine's scout runs it as its update job: the card's «building…» chip follows it, and the next report says which build runs. */
  async restore() {
    settleAppConfirm(false);   // the shared window is shut before the machine is asked
    try {
      await api("/api/fleet/llama-restore", { method: "POST", body: JSON.stringify({ hostId: this.host.hostId, id: this.build.id }) });
      toast(t("llamaSuspectRestoring"));
    } catch (error) { toast(error.message); }
  }
}
