// What every machine says it has installed from the engines' packages (issue #222, GET /api/engines/installed), as /engines reads it
// (issue #224): the versions of an engine's package on the machines (its card), on how many machines one stands (the list's groups, the
// card's band), what each machine's assemblies of an engine start on (`uses`, issue #306: the version chosen for the machine, else the
// one its package pins), and which machines a scout can look at a repository on and install on (the dialog «＋ Add by link», the
// update window), with the version of the scout each of the two takes (`needs`: the controller's, the page keeps no copy of it). A
// machine whose scout says nothing of its installs (`installed: null`) is not known, which is not «nothing installed»; a reading that
// failed is said so, and nothing of it is drawn as a figure.

export class EngineInstalled {
  constructor({ get } = {}) {
    this.get = get; this.state = "asking"; this.error = ""; this.list = []; this.needs = {};
  }

  async load() {
    try {
      const answer = await this.get("/api/engines/installed");
      if (!Array.isArray(answer?.machines)) throw new Error("no machines in the answer");
      this.list = answer.machines; this.needs = answer.needs && typeof answer.needs === "object" ? answer.needs : {};
      this.state = "read"; this.error = "";
    } catch (error) {
      this.state = "failed"; this.error = error.message; this.list = []; this.needs = {};
    }
  }

  /** The machines, as the controller says them; none while they are not read. */
  machines() { return this.state === "read" ? this.list : []; }

  /** The version of the scout `what` takes (`looks` | `installs`), as the controller says it; null when it is not read or not said. */
  need(what) {
    const said = this.state === "read" ? this.needs[what] : null;
    return typeof said === "string" && said ? said : null;
  }

  /** The versions of engine `id`'s package the machines report: `[{machine, hostId, version, state}]`. */
  versions(id) {
    return this.machines().flatMap((machine) => (Array.isArray(machine.installed) ? machine.installed : [])
      .filter((row) => row?.engine === id)
      .map((row) => ({ machine: machine.name || machine.hostId, hostId: machine.hostId, version: String(row.version || ""), state: String(row.state || "") })));
  }

  /** Every machine the controller asked, each with what it says of engine `id`'s package (issues #298, #306, #223): `[{machine, hostId,
   *  said, versions: [{version, state, error}], use, online, installs, looks, scoutVersion, tries, trials, trial, job}]` — `tries` whether its
   *  scout runs a version's trial, `trials` the trials the controller keeps of the engine there, version → `{verdict, memory, caravan,
   *  keptAt}` or `{unreadable}`, none kept an empty table; `trial` the trial job its scout runs or ran last, null where it says none; `job`
   *  the install job its scout runs or ran last (`{running, done, rc, startedAt, tag, lastLine}`, #227), null where it says none; `installers`
   *  who installed each version through the controller (#330, EngineInstaller), `engine@version` → the record, none an empty table. A machine
   *  that was asked and reports nothing of this engine is in the list with `said` true and no version — that is a said «no package», and the card draws it, rather than the
   *  machine going silent, which is how a reader told «not installed» from «not looked at» before. A machine whose scout does not speak
   *  of its installs at all (`installed: null`) is `said` false: the page does not know, which is not «nothing installed». `use` is what
   *  the machine's assemblies of the engine start on, as the controller says it (`{state, version, chosen}`, EngineUse), null where it
   *  says nothing of the engine there. */
  fleet(id) {
    return this.machines().map((machine) => {
      const said = Array.isArray(machine.installed);
      const versions = (said ? machine.installed : []).filter((row) => row?.engine === id)
        .map((row) => ({ version: String(row.version || ""), state: String(row.state || ""), error: String(row.error || "") }));
      const uses = machine.uses && typeof machine.uses === "object" ? machine.uses[id] : null;
      const trials = machine.trials && typeof machine.trials === "object" ? machine.trials[id] : null;
      return { machine: machine.name || machine.hostId, hostId: machine.hostId, said, versions,
               use: uses && typeof uses === "object" && typeof uses.state === "string" ? uses : null,
               online: machine.online === true, installs: machine.installs === true, looks: machine.looks === true,
               scoutVersion: String(machine.scoutVersion || ""),
               tries: machine.tries === true, trials: trials && typeof trials === "object" ? trials : {},
               installers: machine.installers && typeof machine.installers === "object" ? machine.installers : {},
               trial: machine.trial && typeof machine.trial === "object" ? machine.trial : null,
               job: machine.job && typeof machine.job === "object" ? machine.job : null };
    });
  }

  /** Machine `hostId` as `fleet(id)` says it, for engine `id`; null for a machine the controller did not name. */
  machine(id, hostId) {
    return this.fleet(id).find((one) => one.hostId === hostId) || null;
  }

  /** On how many machines a version of engine `id` stands installed, of the machines asked: `{n, m}`; null while they are not read. */
  installs(id) {
    if (this.state !== "read") return null;
    const on = new Set(this.versions(id).filter((row) => row.state === "installed").map((row) => row.hostId));
    return { n: on.size, m: this.list.length };
  }
}
