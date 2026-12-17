// The controller's clock as the page counts it (issue #85, stage 3). The board's picture says no ages any more — a scout's report
// age, a cell's uptime, the schedules' moment ran with the clock and made a new picture every second, which no page could be told
// "nothing changed" about — it says times (`lastSeen`, `startedAt`), and the page counts the ages from this clock. The clock is the
// controller's, heard with each picture (its `time`), and runs on the page's own clock between them: a page whose clock is off by
// minutes still says what the controller would.
export class BoardClock {
  constructor(local = () => Date.now() / 1000) {
    this.local = local;   // the page's own clock, seconds
    this.offset = 0;      // the controller's clock less the page's, as last heard
  }

  /** The controller's moment `serverSeconds`, heard now. A moment that is no number is not heard. */
  hear(serverSeconds) {
    const at = Number(serverSeconds);
    if (serverSeconds !== null && serverSeconds !== undefined && serverSeconds !== "" && Number.isFinite(at)) this.offset = at - this.local();
  }

  /** The controller's moment now, seconds. */
  now() {
    return this.local() + this.offset;
  }

  /** Whole seconds since `at` (a moment of the controller's), or null for no moment: none is "never", not "now". */
  since(at) {
    const then = Number(at);
    if (at === null || at === undefined || at === "" || !Number.isFinite(then) || then <= 0) return null;
    return Math.max(0, Math.round(this.now() - then));
  }
}

export const BOARD_CLOCK = new BoardClock();
