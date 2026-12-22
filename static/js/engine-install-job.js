// A version's trial on a machine (#223), followed as its scout tells it (GET /api/engines/trial-status): the job's record a beat at a time
// until the job ends, and the one reading of where it stands (`InstallJob.ended`, and by its verdict `InstallJob.tried`). A machine that
// does not answer is said as that, a job its scout no longer says is said as gone, neither is drawn as a job that runs. The lines of the
// job are asked from the last one the scout gave (`since`) and not kept: the card says the record — its state, its verdict, its last
// line —, and a failed trial's box the lines its verdict keeps. The class kept its name from the installs it followed too (#222), whose
// windows drew the log: the page installs no version since #715 — an agent does, by the words of the window «Install an engine» (#714).

export class InstallJob {
  /** How often the log is asked while the job runs. */
  static FOLLOW_MS = 1500;
  /** The status a trial's job is followed by. */
  static TRIAL = "/api/engines/trial-status";

  /** Where a job stands by its record: running, installed (ended well), failed; `unanswered` while its machine does not answer (its words
   *  in `job.error`; the log is asked again); `lost` when the scout says no job runs nor ended — it started again, and the job went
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
   *  beat; `words`: what a beat that failed says (the page's own reading of a refusal); `clock`: what sets the beat (a test's own). */
  constructor({ call, changed = () => {}, paint = () => {}, words = (error) => error?.message || String(error), clock = globalThis } = {}) {
    Object.assign(this, { call, changed, paint, words, clock });
    this.timer = null;
    this.reset();
  }

  /** Nothing followed: no job, no machine. The beat stops first. `since` is the scout's cursor of the job's lines. */
  reset() {
    this.stop();
    Object.assign(this, { hostId: "", job: null, since: 0, error: "" });
  }

  /** The job `job` the scout answered a trial with, on machine `hostId`, followed from its first line. */
  start(hostId, job) {
    this.reset();
    Object.assign(this, { hostId, job: job || null });
    this.follow();
  }

  /** The record, a beat at a time, until the job ends; a beat that fails says its words and asks again. */
  follow() {
    this.stop();
    const beat = async () => {
      try {
        const status = await this.call(`${InstallJob.TRIAL}?hostId=${encodeURIComponent(this.hostId)}&since=${this.since}`);
        const record = { ...(status ?? {}) };
        delete record.lines;
        if (Number.isInteger(status?.next)) this.since = status.next;
        this.job = status ? record : null;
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

  /** Where this job stands (`InstallJob.ended`). */
  ended() {
    return InstallJob.ended(this.job);
  }
}
