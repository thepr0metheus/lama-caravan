// What the cards of a machine did for the last day, as the page holds it (issue #737): the runs and the silences the controller answered
// (GET /api/machine-runs, docs/http-api.md) and what the board has heard of the machine since. The strip of one group is run-strip.js.
//
// What nobody knows is a time of its own, never an empty one. The record begins some day, its older lines may not read, the machine or the Caravan may have
// been silent, or is silent now: `gaps` names each with its reason, and only what lies between them is a time when nobody ran.
import { RunTime } from "./run-time.js";

export class RunDay {
  /** `said` — `{answer, at, error}` as the page holds them (run-strips.js): the last answer and when it came, none while the first is on its way, and why
   *  none came after it; `node` — the machine as the board has it; `now` — the controller's clock, seconds. */
  constructor({ answer = null, at = 0, error = "" } = {}, node = null, now = 0) {
    // The day moves by whole minutes: within one the strip stands as it is drawn, and nothing of it is written anew.
    Object.assign(this, { answer, now, from: Math.floor(now / 60) * 60 - RunTime.DAY });
    this.state = answer ? (answer.failed ? "failed" : "read") : error ? "failed" : "reading";
    // A machine not heard since the controller started again has no `lastSeen`: the answer says when the controller before heard it.
    this.heard = Number(node?.lastSeen) || answer?.heard || null;
    // Its last report speaks for some minutes, as everywhere on the board; after them it is silent, and nobody knows what goes on there.
    const silent = answer && this.heard && now - this.heard > answer.speaks ? this.heard : null;
    // Something changed since the answer came, and what it was did not come: the answer speaks up to its own moment. One with the journal unread speaks of
    // nothing but the runs it names: the whole day is hatched beside them.
    const unread = answer && error && !answer.failed ? at : null;
    this.mute = silent === null || unread === null ? silent ?? unread : Math.min(silent, unread);
    // Who is silent: the board's last word on a machine that is silent is that it is not on line. Where it still says so, it is the board nobody hears.
    this.muteWho = silent === null ? "unread" : node?.online ? "caravan" : "machine";
  }

  /** The runs that reach into the day, each with where it is drawn (`start`, `end`). Of one whose beginning nobody heard the end is known, and of one that
   *  goes on neither: both are drawn as a point. While the machine is silent a run that went on is known up to its last report. */
  get runs() {
    const runs = (this.answer?.runs || []).map((run) => {
      const end = run.to ?? this.mute ?? this.now;
      return { ...run, start: Math.min(run.from ?? end, end), end };
    });
    return runs.filter((run) => run.end > this.from).sort((a, b) => a.start - b.start || a.end - b.end);
  }

  /** The times nobody can speak of, `{from, to, why, start, end}`: `from` and `to` are whole, `start` and `end` lie in the day. `why`: "before" — nothing is
   *  recorded; "unread" — nor could it be read; "machine", "caravan" — it was silent; "mute" — somebody is silent now. Before the first answer there is none,
   *  and the strip says it is being read; where the journal cannot be read, the whole day is one. */
  get gaps() {
    const { answer, now, mute, state } = this;
    if (state === "reading") return [];
    if (state === "failed") return [this.gap(null, now, "unread")];
    const since = Math.min(answer.since ?? now, now);
    const silences = (answer?.gaps || []).map((gap) => this.gap(gap.from, gap.to, gap.silent));
    // A silence before the record began is a time before the record began: it is said once.
    return [this.gap(null, since, "before"), ...[...silences, ...(mute ? [this.gap(mute, now, "mute")] : [])]
      .map((gap) => ({ ...gap, start: Math.max(gap.start, since) }))].filter((gap) => gap.end > gap.start);
  }

  gap(from, to, why) { return { from, to, why, start: Math.max(from ?? this.from, this.from), end: to }; }
}
