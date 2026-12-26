// What every machine says it has installed from the engines' packages (issue #222, GET /api/engines/installed), as /engines reads it: the versions a new engine ID
// can stand on, why a folder is not whole, where a version came from, the machines an agent can install on. The page installs no version since #715: an agent does, by
// the words of the window «Install an engine» (#714). A machine whose scout says nothing of its installs (`installed: null`) is not known, which is not «nothing
// installed». A reading that failed is said so and asked again by itself; what was read before it stays (#772).
import { errorWords, lang, t } from "./i18n.js";
import { hasKey } from "./i18n-data.js";
import { escapeHtml } from "./utils.js";

export class EngineInstalled {
  static PATH = "/api/engines/installed";
  /** How soon it is asked again after it was not read, in ms. */
  static AGAIN = 15000;

  /** `paint`: the page drawn anew; `away`: whether nobody looks at the page; `clock`: whose timers. */
  constructor({ get, paint = () => {}, away = () => false, clock = globalThis }) {
    Object.assign(this, { get, paint, away, clock });
    // Every machine as the controller said it last: none before its first answer.
    this.machines = [];
    // What became of the last reading (`asking`, `read`, `failed`), and why it failed.
    this.state = "asking"; this.error = null;
    this.reads = 0; this.timer = 0;
  }

  /** The machines read; never thrown. Of two readings on their way only the last one asked is kept. */
  async load() {
    const mine = ++this.reads;
    this.clock.clearTimeout(this.timer);
    try {
      const machines = (await this.get(EngineInstalled.PATH))?.machines;
      if (!Array.isArray(machines)) throw new Error("installed engines: the answer names no machines");
      if (mine === this.reads) Object.assign(this, { machines, state: "read", error: null });
    } catch (error) {
      if (mine !== this.reads) return;
      Object.assign(this, { state: "failed", error });
      this.wait();
    }
  }

  wait() { this.timer = this.clock.setTimeout(() => (this.away() ? this.wait() : this.renew()), EngineInstalled.AGAIN); }

  async renew() { await this.load(); this.paint(); }

  /** That the machines were not read, as a line of the page. The reason stands in it where the page has words for it; a sentence in English is for the hover. */
  unreadHtml() {
    const why = hasKey(lang, this.error.data?.key) ? errorWords(this.error) : "";
    return `<span title="${escapeHtml(this.error.message)}">${escapeHtml(`${t("enginesMachinesUnread")} ${why}`.trim())}</span>`;
  }

  /** The versions of engine `id` the machines report, each with its machine: `[{hostId, machine, version, state, error, source}]`, `machine` — its name. */
  folders(id) {
    return this.machines.flatMap(({ hostId, name, installed }) => (installed || []).filter((row) => row.engine === id).map((row) => ({ ...row, hostId, machine: name || hostId })));
  }
}
