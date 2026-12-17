// The board's read of its picture, asking with the version it holds (issue #85, stage 3). The live board read 68 KB zipped every
// 1.9 s, though a scout's report changed the picture once in two or three reads: the controller answers 304 with no body while the
// version the page names (`stateVersion`, as `If-None-Match`) is the current one, and the page keeps its copy. Its clocks keep
// running (board-clock.js): the picture says times, not ages. A read that fails says so as it always did — a copy is only
// confirmed by an answer.
import { BOARD_CLOCK } from "./board-clock.js";
import { TopologyMerge } from "./topology-merge.js";

export class TopologyAsk {
  /** The options of the read: the held picture's version as `If-None-Match`, and nothing kept by the browser — the page keeps it. */
  static options(held) {
    const version = held?.stateVersion;
    return version ? { headers: { "If-None-Match": `W/"${version}"` }, cache: "no-store" } : { cache: "no-store" };
  }

  /** Where the read goes: what changed since the version the page holds (`?since=`, stage 4), or the whole picture for a page that
   *  holds none. */
  static path(held) {
    const version = held?.stateVersion;
    return version ? `/api/topology?since=${encodeURIComponent(version)}` : "/api/topology";
  }

  /** What the page holds after the answer: on 304 (`null`), the held picture confirmed now — its moment moves to the controller's now,
   *  so "updated" says when it was last confirmed; changes since the held version, put together with it (`TopologyMerge`); or a new
   *  picture. A new picture or changes have their moment heard by the clock. Changes that do not fit the copy leave it unconfirmed and
   *  without its version, so the next read is a whole one. */
  static landed(held, reading, clock = BOARD_CLOCK) {
    if (reading === null) {
      if (held) held.time = Math.round(clock.now());
      return held;
    }
    if (reading && "changesSince" in reading) {
      const merged = TopologyMerge.apply(held, reading);
      if (!merged) {
        if (held) delete held.stateVersion;
        return held;
      }
      clock.hear(reading.time);
      return merged;
    }
    clock.hear(reading?.time);
    return reading;
  }
}
