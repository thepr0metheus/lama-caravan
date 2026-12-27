// Signing out, the same on every page (issue #794).
import { t } from "./i18n.js";
import { api, toast } from "./utils.js";

export class SignOut {
  /** `view`: the window of the page. `stays` says why the person is still signed in: a page with a table of words of its own says it itself. */
  constructor(view = globalThis, stays = (why) => toast(t("authStaysIn", { why }))) {
    this.view = view;
    this.stays = stays;
  }

  /** Ends the session, and brings the sign-in page once the caravan has heard it. A page it did not hear stays and says why. */
  async ask() {
    try {
      await api("/api/auth/logout", { method: "POST", body: {} });
    } catch (error) {
      // A session that has ended by itself is the same way out.
      if (error.status !== 401) return this.stays(error.message);
    }
    this.view.location.href = "/login";
  }
}
