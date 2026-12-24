// What every machine says it has installed from the engines' packages (issue #222, GET /api/engines/installed), as /engines reads it: the versions a new engine ID
// can stand on, why a folder is not whole, where a version came from. The page installs no version since #715: an agent does, by the words of the window «Install an
// engine» (#714). A machine whose scout says nothing of its installs (`installed: null`) is not known, which is not «nothing installed»; a reading that failed is
// said so.
import { errorWords } from "./i18n.js";

export class EngineInstalled {
  /** `machines`: every machine as the controller says it; none while they are not read. `error`: why they are not, "" where the answer names none. */
  constructor({ get }) { Object.assign(this, { get, state: "asking", error: "", machines: [] }); }

  async load() {
    try {
      const machines = (await this.get("/api/engines/installed"))?.machines, read = Array.isArray(machines);
      Object.assign(this, { machines: read ? machines : [], state: read ? "read" : "failed", error: "" });
    } catch (error) {
      Object.assign(this, { machines: [], state: "failed", error: errorWords(error) });
    }
  }

  /** The versions of engine `id` the machines report, each with its machine: `[{hostId, machine, version, state, error, source}]`, `machine` — its name. */
  folders(id) {
    return this.machines.flatMap(({ hostId, name, installed }) => (installed || []).filter((row) => row.engine === id).map((row) => ({ ...row, hostId, machine: name || hostId })));
  }
}
