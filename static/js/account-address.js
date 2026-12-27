// The address of a cloud account in the account's window (issue #794): the window shows the address the caravan tells now, and saves only what was typed over that one.
import { t } from "./i18n.js";
import { setTopology, topology } from "./state.js";
import { api, toast } from "./utils.js";

export class AccountAddress {
  /** The address in the window's form `form`: `baseUrl` is what the field holds, `openedUrl` what the caravan told of it. They differ where the person typed there. */
  constructor(form) { this.form = form; }

  get told() { return (topology?.cloudAccounts || []).find((a) => a.id === this.form.accountId)?.baseUrl || ""; }

  get typed() { return this.form.baseUrl !== this.form.openedUrl; }

  /** The field says what the caravan tells now, and what the person typed stays. */
  follow() {
    if (!this.form.isNew && !this.typed) this.take();
  }

  take() { this.form.baseUrl = this.form.openedUrl = this.told; }

  /** Whether what was typed may be saved: it stands over the address the account has. That is asked for anew, and where it is another one the window shows it and says so. */
  async stands() {
    setTopology(await api("/api/topology"));
    if (this.told === this.form.openedUrl) return true;
    this.take();
    toast(t("staleCopyNotSaved"));
    return false;
  }
}
