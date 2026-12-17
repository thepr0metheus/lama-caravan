// The packages agents asked to install that the caravan did not trust yet (issue #330, the controller's #296): `GET /api/engines/trust-requests`,
// the newest first, and an administrator's word on each, `POST /api/engines/trust-requests/decide` `{id, decision, license, why}`. The controller
// decides everything and keeps the facts — the exact package, its link and commit, the lines its install runs, who asked and for which
// machine, how it was decided: the page shows them as they came and counts nothing. What the page owns is what the controller does not
// say: the words the administrator is typing, the licence ticked as read, the request a write is on its way for, and the words a request was
// last refused in (an approval of a package that changed since, a licence other than the package's, a request decided already).
//
// An approval is the wizard's add (the package added, its licence agreed to as it was SHOWN): the body carries `{spdx, version}` of the
// licence the request names, ticked by the person, `null` where the package names none. A refusal carries the reason the agent will read.
// A write is an administrator's; a viewer reads the requests and has no button.
import { errorWords } from "./i18n.js";

export class EngineTrust {
  static DECISIONS = ["approve", "refuse"];

  /** `get`: the page's api (called with a path, and with a path and `{method, body}`); `admin`: whether the account may decide; `changed`: the page's
   *  reading of the catalog and the machines once a decision was written (an approval adds an engine); `paint`: the block drawn anew. */
  constructor({ get, admin = () => false, changed = async () => {}, paint = () => {} } = {}) {
    Object.assign(this, { get, admin, changed, paint });
    this.state = "asking"; this.error = ""; this.requests = [];
    /** What the person did and the controller does not keep: the requests whose licence is ticked, the request being refused and its words,
     *  the request a write is on the way for, and the words each was last refused in. */
    this.agreed = new Set(); this.refusing = ""; this.why = ""; this.busy = ""; this.refusals = new Map();
  }

  async load() {
    try {
      const answer = await this.get("/api/engines/trust-requests");
      if (!Array.isArray(answer?.requests)) throw new Error("no requests in the answer");
      this.requests = answer.requests.filter((row) => row && typeof row === "object" && row.id);
      this.state = "read"; this.error = "";
    } catch (error) {
      this.state = "failed"; this.error = errorWords(error); this.requests = [];
    }
    this.paint();
  }

  /** The requests that wait for an administrator, as the controller orders them (the newest first). */
  pending() { return this.requests.filter((row) => row.state === "pending"); }

  /** The requests decided — approved or refused; a state the page has no name for is neither waiting nor decided, and is listed there too. */
  decided() { return this.requests.filter((row) => row.state !== "pending"); }

  request(id) { return this.requests.find((row) => row.id === id) || null; }

  /** The licence a request asks to be agreed to, as the wizard sends it: `{spdx, version}`; null where the package names none. */
  static licence(row) {
    const spdx = typeof row?.license === "string" ? row.license.trim() : "";
    return spdx ? { spdx, version: row.version ?? null } : null;
  }

  /** Whether `decision` can be sent for request `id` now: an administrator's; none on the wire; a pending request. An approval of a package with a
   *  licence waits for the box ticked; a refusal for words the agent will read. */
  can(id, decision) {
    const row = this.request(id);
    if (!this.admin() || this.busy || !row || row.state !== "pending") return false;
    if (decision === "approve") return !EngineTrust.licence(row) || this.agreed.has(id);
    return decision === "refuse" && this.refusing === id && this.why.trim() !== "";
  }

  agree(id, on) {
    if (on) this.agreed.add(id); else this.agreed.delete(id);
  }

  /** «Refuse…» pressed: the field for the reason opens under the request (a second press on another request moves it). */
  startRefusing(id) {
    if (!this.admin() || this.busy) return;
    this.refusing = id; this.why = ""; this.paint();
  }

  stopRefusing() {
    this.refusing = ""; this.why = ""; this.paint();
  }

  /** The words the last decision on request `id` was refused in, "" for none. */
  refusal(id) { return this.refusals.get(id) || ""; }

  /** Send the word on request `id`. A refusal of the controller (the package changed since, a licence other than the package's, decided already)
   *  stays under the request in its words, and nothing is drawn as decided; the requests are read again either way. */
  async decide(id, decision) {
    if (!EngineTrust.DECISIONS.includes(decision) || !this.can(id, decision)) return false;
    const row = this.request(id);
    const body = decision === "approve" ? { id, decision, license: EngineTrust.licence(row) } : { id, decision, why: this.why.trim() };
    this.busy = id; this.refusals.delete(id); this.paint();
    let done = false;
    try {
      await this.get("/api/engines/trust-requests/decide", { method: "POST", body });
      done = true;
      this.agreed.delete(id);
      if (this.refusing === id) { this.refusing = ""; this.why = ""; }
    } catch (error) {
      this.refusals.set(id, errorWords(error));
    }
    this.busy = "";
    await this.load();
    if (done) await this.changed();
    return done;
  }
}
