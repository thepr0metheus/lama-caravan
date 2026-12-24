// What every machine says it has installed from the engines' packages (issue #222, GET /api/engines/installed), as /engines reads it: the versions a new engine ID
// can stand on, why a folder is not whole, where a version came from. The page installs no version since #715: an agent does, by the words of the window «Install an
// engine» (#714). A machine whose scout says nothing of its installs (`installed: null`) is not known, which is not «nothing installed»; a reading that failed is
// said so.

export class EngineInstalled {
  /** `machines`: every machine as the controller says it; none while they are not read. */
  constructor({ get }) { Object.assign(this, { get, state: "asking", error: "", machines: [] }); }

  async load() {
    try {
      const answer = await this.get("/api/engines/installed");
      if (!Array.isArray(answer?.machines)) throw new Error("no machines in the answer");
      Object.assign(this, { machines: answer.machines, state: "read", error: "" });
    } catch (error) {
      Object.assign(this, { machines: [], state: "failed", error: error.message });
    }
  }

  /** The versions of engine `id` the machines report, each with its machine: `[{hostId, version, state, error, source}]`. */
  folders(id) {
    return this.machines.flatMap(({ hostId, installed }) => (installed || []).filter((row) => row.engine === id).map((row) => ({ ...row, hostId })));
  }
}
