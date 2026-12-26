// An install of a driver on a machine, followed until it ends (#768). The machine's scout runs it and tells how it goes; the page asks every two seconds. A question that was
// not answered does not end the following, as it did before: the install goes on without the page, so the page keeps what it heard last, says that it hears nothing now, and
// asks again, each time a little later. Only another machine at that address is an end: it knows nothing of the install, and nobody is left to ask. No screen here: the row
// «Card driver» draws what this holds.

export class DriverProgress {
  /** How long to wait before the next question, ms: while the machine answers, and after each question in a row it did not. */
  static BEAT = 2_000;
  static LATER = [2_000, 5_000, 10_000, 20_000];

  /** The controller's word that the answer came from another machine (`ScoutCall`, rust/crates/admin/src/fleet/scout.rs). */
  static OTHER = "driverOtherMachine";

  /** `ask(host)`: the job as the machine's scout tells it; `later(fn, ms)`: once, after a while; `changed()`: there is something new to draw; `ended(host, job)`: it is over, `job`
   *  null where nobody can say how. */
  constructor({ ask, later, changed, ended }) {
    Object.assign(this, { ask, later, changed, ended });
    this.jobs = new Map();
  }

  /** The install the page follows on `host`: `{job, missed}`, `missed` — how many questions in a row were not answered; null where it follows none. */
  of(host) { return this.jobs.get(host) || null; }

  /** Follows the install on `host`, `job` being what is known of it. One that is followed already goes on as it was. */
  follow(host, job) {
    if (this.jobs.has(host)) return;
    this.jobs.set(host, { job, missed: 0 });
    this.wait(host);
  }

  wait(host) {
    const { missed } = this.jobs.get(host);
    this.later(() => this.step(host), missed ? DriverProgress.LATER[Math.min(missed, DriverProgress.LATER.length) - 1] : DriverProgress.BEAT);
  }

  async step(host) {
    const one = this.jobs.get(host);
    let job = null, lost = false;
    try { job = await this.ask(host); } catch (error) { lost = error.data?.key === DriverProgress.OTHER; /* any other: the machine did not answer this time, it is asked again */ }
    // The controller's own words for a machine that did not answer come as an answer too.
    if (!job || job.ok === false) one.missed += 1; else Object.assign(one, { job, missed: 0 });
    if (!lost && (one.missed || job.running)) { this.changed(); this.wait(host); return; }
    this.jobs.delete(host);
    this.ended(host, job);
  }
}
