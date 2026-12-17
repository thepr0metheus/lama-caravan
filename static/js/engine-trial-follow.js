// The trial of a version an install just put on a machine (issue #223), as the two windows that install follow it — «＋ Add by link»
// (engine-add.js) and «Update…» (engine-update.js): the machine's scout starts the trial by itself as soon as the version stands whole,
// and the window follows its job by the trial's status (InstallJob, GET /api/engines/trial-status) to say how it ended. One class for
// both, so the two windows cannot tell one trial two ways. What the install answered of the trial decides what there is to follow:
// `planned` — the scout runs it; a record — the trial was refused before any machine was asked, and that record is its end; null — the
// machine's scout runs no trial, and the window says which scout it needs. A job of another version is not this trial, and is said so.
import { InstallJob } from "./engine-install-job.js";
import { errorWords } from "./i18n.js";

export class TrialFollow {
  /** `call`: the page's api; `changed`: told once the trial ended (the machines read again); `paint`: told at every beat; `clock`: what
   *  sets the beat (a test's own). */
  constructor({ call, changed = () => {}, paint = () => {}, clock = globalThis } = {}) {
    this.job = new InstallJob({ call, clock, words: errorWords, path: InstallJob.TRIAL, changed, paint });
    this.said = null;
  }

  reset() {
    this.job.reset();
    this.said = null;
  }

  /** What the install answered of the trial (`trial` of POST /api/engines/install): `planned`, a refused record, or null. */
  installed(said) {
    this.said = said ?? null;
  }

  /** The install ended whole on machine `hostId`: a planned trial is followed from there. */
  begin(hostId) {
    if (this.said === "planned") this.job.start(hostId, null);
  }

  /** Where the trial of `tag` (`engine@version`) stands, the install having ended as `ended` (InstallJob.ended): `ahead` before the
   *  install ended whole; `waiting` before the trial's first beat; `running`, `passed`, `failed`, `refused`, `unanswered` as its job says
   *  (`InstallJob.tried`); `lost` for a job of another version, or one that ended with no verdict; `refused` for a trial refused before any
   *  machine was asked; `none` for a scout that runs no trial. */
  state(tag, ended) {
    if (this.said && typeof this.said === "object") return "refused";
    if (ended !== "installed") return "ahead";
    if (this.said !== "planned") return "none";
    const job = this.job.job;
    if (!job) return "waiting";
    if (job.ok !== false && String(job.tag || "") !== tag) return "lost";
    return InstallJob.tried(job) || "waiting";
  }

  /** Whether the trial still goes: what a window holds «Use» back by. */
  going(tag, ended) {
    return ["waiting", "running"].includes(this.state(tag, ended));
  }

  /** The trial's verdict, as its job or the install's answer says it; null while there is none. */
  verdict(tag, ended) {
    if (this.said && typeof this.said === "object") return this.said.verdict || null;
    return ["passed", "failed", "refused"].includes(this.state(tag, ended)) ? this.job.job?.verdict || null : null;
  }

  /** The trial's last line, while it runs. */
  line() {
    return this.job.job?.lastLine || this.job.lines[this.job.lines.length - 1] || "";
  }
}
