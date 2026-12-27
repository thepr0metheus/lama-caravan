// «Saved, and the process still runs on what it was started with» (issues #704, #652): one memory of it for the whole page. The places that save
// an assembly — the train under the map, the assembly's settings — forget everything with the board's next record, and the line has to outlive
// that. The controller compares a known start with the saved assembly. Older records rely on the observations of this page.
import { CellMemory } from "./cell-memory.js";
import { TOPOLOGY_READINGS } from "./state.js";

// A start reads its settings before the first report reaches the page. Share a live binding with the busy button,
// so either module can load first without reading the other one during initialization.
/** What was asked of an assembly and is under way: its id → "start", "stop", "restart". Every asking has its number, so a second one is told from the first. */
class PendingActions extends Map {
  asked = new Map();

  set(cell, action) {
    this.asked.set(cell, this.number(cell) + 1);
    return super.set(cell, action);
  }

  number(cell) {
    return this.asked.get(cell) ?? 0;
  }
}

export const pendingCellActions = new PendingActions();

/** One saved assembly and the launch it was last seen in: what that launch runs, what is saved now, and where «Apply» was pressed. */
export class SavedRun {
  static seen = new Map();
  /** Seconds between the starts two records say of one process. The controller counts a start from the moment a report came in, and a late
   *  report moves it; a pid comes back to another process only with the machine's restart, which takes longer. */
  static LATE = 60;

  /** The memory of assembly `cell` on machine `host`: the same one for every place that asks. */
  static of(host, cell) {
    const key = JSON.stringify([host, cell]);
    if (!SavedRun.seen.has(key)) SavedRun.seen.set(key, new SavedRun(cell));
    return SavedRun.seen.get(key);
  }

  /** Whether the board's record names a launch: its start is under way, or its process is there. The controller reads the saved settings before
   *  the scout says the first phase of a start (fleet/cell_ops.rs `action`), so what is saved from that phase on waits for the next start. */
  static launched({ phase, pid }) {
    return pid != null || CellMemory.onItsWay(phase);
  }

  constructor(cell) {
    this.cell = cell;
    this.heard = 0;        // the number of the last start or restart the page knows of here
    this.under = false;    // whether one was under way at the last record of the board, or was asked for since
    this.begin(null);
  }

  get starting() {
    return ["start", "restart"].includes(pendingCellActions.get(this.cell));
  }

  /** A launch nothing was saved over yet. Null: there is none. */
  begin(process) {
    this.process = process;
    this.pending = null;
    this.savedAt = null;
    this.here = true;
    this.dismiss = null;
    this.place = "";
    this.said = new Map();
    this.next = null;
  }

  /** A restart reads the saved settings when it is asked for, and the process it ends runs on for a while (issue #787). `next` is what the launch after
   *  that process runs, by the places that word it, and whether something was saved over it already. Null: no such launch is known of. */
  heed() {
    const number = pendingCellActions.number(this.cell);
    if (!this.starting || number === this.heard) return;
    this.heard = number;
    this.under = true;
    this.next = { runs: new Map([...this.said].map(([place, { saved }]) => [place, saved])), over: false };
  }

  /** The launch of `next` is the one seen from now on: what was saved over it waits for the launch after, where it was saved. */
  follow(process) {
    this.said = new Map([...this.said].map(([place, { saved }]) => [place, { runs: this.next.runs.get(place) ?? null, saved }]));
    this.process = process;
    this.pending = null;
    this.next = null;
  }

  /** What a save made now is weighed against, in the words of `place`. */
  runs(place) {
    return this.next ? this.next.runs.get(place) : this.said.get(place)?.runs;
  }

  /** The board's record of the assembly. With another launch the line is over: it runs what was saved. With none the line only hides: the
   *  machine may be silent. A start has no process at first, and one that did not come to a process is over once a record shows neither.
   *  The process a restart was to end may be named by one report more after the answer; named again, it was not ended, and there is no launch after it. */
  see(server) {
    this.heed();
    const { pid, startedAt } = server, old = this.process, on = this.starting || SavedRun.launched(server);
    const over = !this.under && !this.starting;
    this.under = this.starting;
    const apart = (was, is, by) => was != null && is != null && Math.abs(was - is) > by;
    const other = old && (old.pid == null ? !this.here : pid == null || apart(old.pid, pid, 0) || apart(old.startedAt, startedAt, SavedRun.LATE));
    if (on && other && this.next?.over) this.follow({ pid, startedAt });
    else if (on && (!old || other)) this.begin({ pid, startedAt });
    else if (over) this.next = null;
    this.here = on === !!this.process;
    if (on) {
      this.process = { pid, startedAt };
      if (this.savedAt === null || TOPOLOGY_READINGS.held > this.savedAt) this.compare(server.restartPending);
    }
  }

  /** Only the controller knows what ran before a reload, and which settings leave the line of a start as it was (#787): its word, where it says one. */
  compare(pending) {
    this.pending = typeof pending === "boolean" ? pending : null;
    if (this.pending && !this.place) this.place = "settings";
  }

  /** What a start of the saved settings runs, in the words of `place`: only `place` compares them. Said on every record of the board: the first
   *  said of a launch is what it runs, unless something was saved over it before — then nobody here knows what it runs. */
  note(place, launch) {
    if (!this.here) return;
    const runs = this.pending === false ? launch : this.said.has(place) ? this.said.get(place).runs : this.place ? null : launch;
    this.said.set(place, { runs, saved: launch });
  }

  /** The controller took «Apply» of `place`. The line is said there from now on, and nowhere else. `pending`: what its answer says of a restart. An answer
   *  without that word waits for a newer board, and the page goes by its own comparison till then. */
  save(place, pending = null) {
    this.heed();
    if (this.starting && (!this.here || !this.process)) this.begin({ pid: null });
    if (!this.here) this.begin(null);
    if (this.next) this.next.over = true;
    const dismiss = this.place !== place && this.dismiss;
    this.place = place;
    this.savedAt = TOPOLOGY_READINGS.asked;
    this.compare(pending);
    if (dismiss) {
      this.dismiss = null;
      dismiss();
    }
  }

  /** The dictionary's key of the line at `place`, "" — none. */
  line(place, dismiss) {
    if (!this.here || this.place !== place) return "";
    if (dismiss) this.dismiss = dismiss;
    const said = this.said.get(place), over = this.next?.over;   // the controller's word is of the process it sees, not of the one after it
    return this.process && ((over ? null : this.pending) ?? (!said || (over ? this.runs(place) : said.runs) !== said.saved)) ? "savedAfterRestart" : "saved";
  }

  /** The key of the line over a change at `place` before «Apply», "" — none: it would run as `launch`, null while nobody has weighed it. */
  ahead(place, launch = null) {
    return this.here && this.process && (launch === null || launch !== this.runs(place)) ? "changeAfterRestart" : "";
  }
}
