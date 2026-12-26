// The pace of one poll of the controller (issue #735).
//
// On 2026-12-21 the controller on the NAS hung under the pages' polls: the board gave a reading up after 4 s and asked again a second
// later, and the readings it gave up piled up in the controller faster than the controller did them — 1939 threads, then the NAS's memory
// and all its cores. The controller now works on 8 requests at once and tells the rest it is busy (rust/crates/admin/src/web/admission.rs);
// a page that hears that, or gives a reading up, asks less often.
//
// A pace holds one reading at a time. After a reading that failed — given up, told busy (503), cut — the next one waits twice as long as
// the wait before, up to MOST_MS: 1 → 2 → 4 → 8 → 16 → 30 s for a beat of a second. An answer brings the beat back. Every poll of the
// controller that can give a reading up, or that ticks with no guard of its own, goes through a pace (polling.js names them); a poll that
// asks only after its last answer came, at its own beat, keeps one request on its way and needs none.
export class PollPace {
  // The longest wait between two readings, whatever failed: a page left open on a busy controller still says what it sees twice a minute.
  static MOST_MS = 30_000;

  // What `poll` answers when no reading was due: one on its way, or the wait after a failure not over.
  static SKIPPED = Symbol("PollPace.SKIPPED");

  constructor(beatMs, { now = () => Date.now() } = {}) {
    this.beatMs = beatMs;  // the poll's own beat, after an answer
    this.now = now;        // the page's clock; a test drives its own
    this.misses = 0;       // readings that failed in a row
    this.inflight = false; // a reading on its way
    this.resumeAt = 0;     // no reading before this moment: the wait after a failure
    this.askedAt = null;   // when the last reading set out; null — none has
    this.missedAt = null;  // when the last failure came; null — none has since the last answer
    this.unheardSince = null; // since when it has no answer: the first question none came to, or a later answer to another one (`recount`); null — it has
    this.heard = () => {};    // told that an answer came (ControllerSilence)
  }

  // The last moment it is known to have had no answer at: its last failure, or now, for a reading that is a whole beat on its way; null — neither.
  get unheardUntil() {
    return this.inflight && this.now() - this.askedAt >= this.beatMs ? this.now() : this.missedAt;
  }

  // The wait before the next reading: the beat after an answer, twice the wait before after each failure in a row, MOST_MS at the most
  // (or the beat, where a beat is longer).
  delay() {
    return Math.min(this.beatMs * 2 ** this.misses, Math.max(PollPace.MOST_MS, this.beatMs));
  }

  // Whether a reading may start now: none on its way, and the wait after a failure over.
  due() {
    return !this.inflight && this.now() >= this.resumeAt;
  }

  // One reading by `read`, an async function, when one is due: its answer, or SKIPPED. A failure is counted and thrown on: what the page
  // says of it stays the caller's.
  async poll(read) {
    if (!this.due()) return PollPace.SKIPPED;
    this.inflight = true;
    this.askedAt = this.now();
    this.unheardSince ??= this.askedAt;
    try {
      const answer = await read();
      this.answered();
      return answer;
    } catch (err) {
      this.misses += 1;
      this.missedAt = this.now();
      this.resumeAt = this.missedAt + this.delay();
      throw err;
    } finally {
      this.inflight = false;
    }
  }

  // An answer came, to a reading of the pace or to the same one that a press asked for past it.
  answered() {
    this.heard();
    this.reset();
  }

  // Another question was answered at `now`: how long this one has gone without its answer counts anew from then.
  recount(now) { if (this.unheardSince !== null) this.unheardSince = now; }

  // The wait after a failure is over: the next beat asks. Refused again, it waits the longer all the same, for its failures are counted on.
  wake() { this.resumeAt = 0; }

  // The pace as a page starts with it: the beat, and no wait after failures. A reading on its way stays on it — its end alone frees the pace, or the
  // next one would go beside it (issue #772).
  reset() {
    this.misses = 0;
    this.resumeAt = 0;
    this.missedAt = null;
    this.unheardSince = null;
  }
}

// Whether the controller answers a page that asks it several things, each at its own pace (issue #772).
//
// An answer to one question is the controller's: how long the others go without theirs counts anew from it, and a silence is of all of them, SILENT_MS in a
// row. The first answer after AWAY_MS says that the controller is back: the other questions are asked at once, whatever wait their failures brought them to,
// or what stands beside it on the page would be old for up to half a minute more. While something is answered all along, what is not keeps its wait (issue
// #735).
export class ControllerSilence {
  // How long nobody answers before the page says so: a restart of the controller is over sooner, and no page says a word of it.
  static SILENT_MS = 20_000;

  // A silence so long that its end wakes every question. One of them answered all along is answered oftener: the slowest is asked every 5 s, given up after 4.
  static AWAY_MS = 10_000;

  // `paces` — of the page's questions; `ask` — sets those going that wait for a timer of their own.
  constructor(paces, { ask = () => {} } = {}) {
    this.paces = paces;
    this.ask = ask;
    for (const pace of paces) pace.heard = () => this.heard(pace.now());
  }

  // Since when nobody answers, by the page's clock: a question SILENT_MS after the first one left had no answer either. null — the controller answers, or may
  // be back by now: nothing was asked of it since.
  get since() {
    const since = Math.min(...this.paces.map((pace) => pace.unheardSince ?? Infinity));
    const until = Math.max(...this.paces.map((pace) => pace.unheardUntil ?? 0));
    return until - since >= ControllerSilence.SILENT_MS ? since : null;
  }

  // An answer came at `now`: nobody was heard since the earliest of the counts, and all of them begin anew.
  heard(now) {
    const silent = now - Math.min(...this.paces.map((pace) => pace.unheardSince ?? now));
    for (const pace of this.paces) pace.recount(now);
    if (silent < ControllerSilence.AWAY_MS) return;
    for (const pace of this.paces) pace.wake();
    this.ask();
  }
}
