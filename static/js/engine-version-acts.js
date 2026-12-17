// The acts on an engine's versions in the card's «Machines and versions» (issue #306), an admin's: a version deleted from a machine — its
// folder and nothing else, refused by the scout while an assembly runs on it (POST /api/engines/uninstall) —, and a version tried on its
// machine (#223, POST /api/engines/trial): the trial's job then followed on that machine as an install's is (InstallJob, its trial's
// status), the machines read again once it ended. A machine no longer chooses the version its assemblies start on (#649): the engine ID
// does, so «Use» and «Roll back to the package's version» are gone from here — the block «Engine IDs» holds that choice. Each asks first
// in the confirm window, in words that say what it does; a refusal is said in its own words above the table and never drawn as done.
// While a write is on its way the acts are held (`busy`), and the hold is let go on every way out, the refusal's too.
import { appConfirm } from "./dialogs.js";
import { InstallJob } from "./engine-install-job.js";
import { errorWords, t } from "./i18n.js";

export class EngineVersionActs {
  /** The acts a press names (`data-engines-version-act`); «update» is the window's (engine-update.js), not this class's. */
  static ACTS = ["delete", "trial"];

  /** `call`: the page's api; `changed`: the machines' installs read again after a write (awaited); `paint`: the card drawn anew;
   *  `name`: an engine's id → its name as the page says it; `machine`: (engine, hostId) → the machine as EngineInstalled.fleet says it, or
   *  null; `clock`: the beat a trial's job is followed by (a test's own). */
  constructor({ call, changed = async () => {}, paint = () => {}, name = (id) => id, machine = () => null, clock = globalThis } = {}) {
    Object.assign(this, { call, changed, paint, name, machine, clock });
    this.writing = ""; this.words = ""; this.about = "";
    /** The trials followed on this page, by machine: one job a machine runs at a time. */
    this.trials = new Map();
  }

  /** The trial followed on machine `hostId` — its job as the scout says it, `{running, tag, lastLine, lines, verdict, …}` —; null where
   *  this page started none. */
  trialOn(hostId) {
    const job = this.trials.get(hostId);
    return job?.job ? job : null;
  }

  /** Whether a write is on its way: the acts are held. */
  busy() { return this.writing !== ""; }

  /** The words the last act on engine `id`'s versions was refused in; "" when it was not, or when the last act was another engine's. */
  refusal(id) { return this.about === id ? this.words : ""; }

  /** A press on an act of the table (its button's `dataset`): asked, then done; false for a press that names no act of this class. */
  async press({ enginesVersionAct: act, enginesVersionEngine: engine, enginesVersionHost: hostId, enginesVersionId: version } = {}) {
    if (!EngineVersionActs.ACTS.includes(act) || !engine || !hostId || this.busy()) return false;
    if (act === "trial") await this.trial(engine, hostId, version);
    else await this.remove(engine, hostId, version);
    return true;
  }

  /** `version` tried on its machine, once the person says so: a trial refused before the machine was asked is kept as it is, and the
   *  machines are read again; one that started is followed until it ends (`trialOn`). */
  async trial(engine, hostId, version) {
    const words = { engine: this.name(engine), version, machine: this.machineName(engine, hostId) };
    if (!(await appConfirm(t("enginesTrialConfirm", words), { danger: false, confirmLabel: t("enginesTrialRun") }))) return;
    this.writing = "/api/engines/trial"; this.words = ""; this.about = engine; this.paint();
    try {
      const answer = await this.call("/api/engines/trial", { method: "POST", body: { hostId, engine, version } });
      if (answer?.job) {
        this.trials.get(hostId)?.stop();
        const job = new InstallJob({ call: this.call, path: InstallJob.TRIAL, words: errorWords, clock: this.clock,
                                     changed: () => this.changed(), paint: () => this.paint() });
        this.trials.set(hostId, job);
        job.start(hostId, answer.job);
      } else {
        await this.changed();
      }
    } catch (error) {
      this.words = errorWords(error);
    } finally {
      this.writing = "";
      this.paint();
    }
  }

  /** Words of machine `hostId` for engine `engine`: its name, as the page says it. */
  machineName(engine, hostId) {
    return this.machine(engine, hostId)?.machine || hostId;
  }

  /** `version` deleted from the machine — its folder and nothing else —, once the person says so in the danger window. */
  async remove(engine, hostId, version) {
    const words = { engine: this.name(engine), version, machine: this.machineName(engine, hostId) };
    if (!(await appConfirm(t("enginesVerDeleteConfirm", words), { danger: true, confirmLabel: t("enginesVerDelete") }))) return;
    await this.write("/api/engines/uninstall", { hostId, engine, version });
  }

  /** One write, the acts held while it goes, the machines read again after it; a refusal kept in its words. */
  async write(path, body) {
    this.writing = path; this.words = ""; this.about = body.engine; this.paint();
    try {
      await this.call(path, { method: "POST", body });
      await this.changed();
    } catch (error) {
      this.words = errorWords(error);
    } finally {
      this.writing = "";
      this.paint();
    }
  }
}
