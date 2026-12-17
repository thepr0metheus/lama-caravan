// The install of an engine's version on a machine, followed as its scout tells it (GET /api/engines/install-status, issue #222): the
// job's record and its log a beat at a time, from the line the reader has (`since`), until the install ends; and the one reading of
// where it stands (`InstallJob.ended`). «＋ Add by link» (engine-add.js, its last step) and the update window (engine-update.js, #306)
// follow their installs by this one class, so the two cannot tell one job two ways — a machine that does not answer is said as that, a
// job its scout no longer says is said as gone, neither is drawn as an install that runs. A version's trial (#223) is a job of the same
// shape (GET /api/engines/trial-status, `path`), followed by the same class; where it stands is its verdict's (`InstallJob.tried`).
import { InstallLogWindow } from "./engine-install-log-window.js";

export class InstallJob {
  /** How often the log is asked while the install runs. */
  static FOLLOW_MS = 1500;
  /** Three tail windows cover a scout's full job reply (BackgroundJob::KEEP_LINES), including any new step markers. */
  static RETAINED_LINES = 3 * InstallLogWindow.SHOWN;
  /** The statuses a job is followed by: an install's, a trial's. */
  static INSTALL = "/api/engines/install-status";
  static TRIAL = "/api/engines/trial-status";

  /** Where an install stands by its job's record: running, installed, failed; `unanswered` while its machine does not answer (its words
   *  in `job.error`; the log is asked again); `lost` when the scout says no install runs nor ended — it started again, and the job went
   *  with it; "" before one is started. */
  static ended(job) {
    if (!job) return "";
    if (job.ok === false) return "unanswered";
    if (job.running === true) return "running";
    if (job.done !== true) return "lost";
    return job.rc === 0 ? "installed" : "failed";
  }

  /** Where a trial stands by its job's record (#223): `running`; `passed`, `failed`, `refused` by its verdict; `unanswered` while its
   *  machine does not answer; `lost` when the scout says no trial runs and none ended — it started again, and the job went with it —, or
   *  when the job ended with no verdict; "" before one is followed. */
  static tried(job) {
    const ended = InstallJob.ended(job);
    if (["", "unanswered", "running", "lost"].includes(ended)) return ended;
    const state = job?.verdict?.state;
    return ["passed", "failed", "refused"].includes(state) ? state : "lost";
  }

  /** `call`: the page's api; `changed`: told once the job ended (the page reads the machines' installs again); `paint`: told at every
   *  beat; `words`: what a beat that failed says (the page's own reading of a refusal); `clock`: what sets the beat (a test's own); `path`:
   *  the job's status, an install's by default, a trial's for one (`InstallJob.TRIAL`). */
  constructor({ call, changed = () => {}, paint = () => {}, words = (error) => error?.message || String(error), clock = globalThis,
                path = InstallJob.INSTALL } = {}) {
    Object.assign(this, { call, changed, paint, words, clock, path });
    this.timer = null;
    this.logWindow = new InstallLogWindow();
    this.reset();
  }

  /** Nothing followed: no job, no line, no machine. The beat stops first. */
  reset() {
    this.stop();
    this.logWindow.reset();
    // firstLine counts lines trimmed in the browser. since is the scout's cursor and can jump when the scout drops output.
    Object.assign(this, { hostId: "", job: null, lines: [], firstLine: 0, since: 0, error: "" });
  }

  /** The job `job` the scout answered an install with, on machine `hostId`, followed from its first line. */
  start(hostId, job) {
    this.reset();
    Object.assign(this, { hostId, job: job || null });
    this.follow();
  }

  /** Keep the tail. The window can save the part being read before the oldest lines go. */
  appendLines(incoming) {
    const lines = this.lines.concat(incoming);
    const dropped = Math.max(0, lines.length - InstallJob.RETAINED_LINES);
    this.logWindow.keepReading(lines, this.firstLine, dropped);
    this.lines = dropped ? lines.slice(dropped) : lines;
    this.firstLine += dropped;
  }

  /** The log, a beat at a time, until the install ends; a beat that fails says its words and asks again. */
  follow() {
    this.stop();
    const beat = async () => {
      try {
        const status = await this.call(`${this.path}?hostId=${encodeURIComponent(this.hostId)}&since=${this.since}`);
        const { lines, ...record } = status ?? {};
        if (Array.isArray(lines) && lines.length) this.appendLines(lines);
        if (Number.isInteger(status?.next)) this.since = status.next;
        this.job = status && record;
        this.error = "";
        if (status?.done === true || status?.running === false) { this.stop(); this.changed(); }
      } catch (error) { this.error = this.words(error); }
      this.paint();
    };
    this.timer = this.clock.setInterval(beat, InstallJob.FOLLOW_MS);
    beat();
  }

  stop() {
    if (this.timer) this.clock.clearInterval(this.timer);
    this.timer = null;
  }

  /** Where this install stands (`InstallJob.ended`). */
  ended() {
    return InstallJob.ended(this.job);
  }
}
