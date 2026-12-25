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
    try {
      const answer = await read();
      this.misses = 0;
      this.resumeAt = 0;
      return answer;
    } catch (err) {
      this.misses += 1;
      this.resumeAt = this.now() + this.delay();
      throw err;
    } finally {
      this.inflight = false;
    }
  }

  // The pace as a page starts with it: the beat, and no wait after failures. A reading on its way stays on it — its end alone frees the pace, or the
  // next one would go beside it (issue #772).
  reset() {
    this.misses = 0;
    this.resumeAt = 0;
  }
}
