// The machines' token in Security of /system: a press shows it, or makes a new one after a question. One the controller did not give is said, and the line of the
// token stays as it was.
import { appConfirm } from "./dialogs.js";
import { t } from "./i18n.js";
import { $, api, escapeHtml, toast } from "./utils.js";

export class FleetToken {
  show() { return this.ask({}); }

  async renew() {
    if (await appConfirm(t("authRegenConfirm"), { confirmLabel: t("authRegenToken") })) await this.ask({ regenerate: true }, ` · ${escapeHtml(t("authRegenDone"))}`);
  }

  async ask(body, after = "") {
    try {
      const { fleetToken } = await api("/api/auth/fleet-token", { method: "POST", body: JSON.stringify(body) });
      $("authTokenOut").innerHTML = `<code class="auth-token">${escapeHtml(fleetToken)}</code>${after}`;
    } catch (err) { toast(err.message); }
  }
}
