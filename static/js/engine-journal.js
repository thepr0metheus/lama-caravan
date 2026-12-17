// The journal of an agent's installs of the card's engine (issue #330, the controller's #390): `GET /api/auth/agent-audit?engineId=&hostId=`, an
// administrator's reading — the journal of agent accounts is not a viewer's. The controller narrows the events to those that name the engine and
// the machine in their `target`; each event says who (`actor`, `agentId`), when (`at`), what was asked (`action`), the machine, the engine, the
// version and the package's SHA-256 (`target`), and how it ended (`result`, its `code`). The page shows `operation` and `refusal` events of
// `engines.install`. It displays the newest `LIMIT` of those events from the controller's answer of up to 100 events. The page reads the journal
// when the person opens it or chooses a machine.
import { errorWords } from "./i18n.js";

export class EngineJournal {
  /** The action an agent's install is journalled by (docs/agent-access.md «Установка»). */
  static ACTION = "engines.install";
  /** How many of the newest entries stand on the card. */
  static LIMIT = 10;

  /** `get`: the page's api; `paint`: the card drawn anew. */
  constructor({ get, paint = () => {} } = {}) {
    Object.assign(this, { get, paint });
    this.open = false; this.engine = ""; this.host = ""; this.state = "idle"; this.error = ""; this.events = []; this.reading = 0;
  }

  /** The journal opened or shut for engine `engine`: opened, it is read; shut, it is let go. Another engine's card starts it shut. */
  async toggle(engine) {
    if (this.open && this.engine === engine) { this.open = false; this.paint(); return; }
    Object.assign(this, { open: true, engine, host: this.engine === engine ? this.host : "" });
    await this.load();
  }

  /** The machine the entries are narrowed to; "" for every machine. */
  async choose(host) {
    this.host = String(host || "");
    await this.load();
  }

  /** The journal of the engine, newest first, as the controller returns it. A reading overtaken by a newer one is dropped. */
  async load() {
    const reading = ++this.reading;
    const query = new URLSearchParams({ engineId: this.engine });
    if (this.host) query.set("hostId", this.host);
    this.state = "asking"; this.paint();
    try {
      const answer = await this.get(`/api/auth/agent-audit?${query}`);
      if (reading !== this.reading) return;
      if (!Array.isArray(answer?.events)) throw new Error("no events in the answer");
      this.events = answer.events; this.state = "read"; this.error = "";
    } catch (error) {
      if (reading !== this.reading) return;
      this.state = "failed"; this.error = errorWords(error); this.events = [];
    }
    this.paint();
  }

  /** The installs among the events the controller returned, in its order (the newest first). */
  installs() {
    return this.events.filter((event) => event?.action === EngineJournal.ACTION
      && (event.kind === "operation" || event.kind === "refusal"));
  }

  /** The entries drawn: the last `LIMIT` of the installs. */
  shown() {
    return this.installs().slice(0, EngineJournal.LIMIT);
  }

  /** Whether the card's journal is the one for engine `engine`. */
  opened(engine) {
    return this.open && this.engine === engine;
  }
}
