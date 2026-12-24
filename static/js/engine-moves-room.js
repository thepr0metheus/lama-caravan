// The room the strip over the engine IDs of /engines took when this browser drew it last (issue #760). The table does not wait long for the strip's answer: where the
// answer is later, the strip's place is kept by this, so the answer comes into it and the table under it stands where it stood. The button that shows what was put
// away comes with the same answer into the head of the block, and may take a line of it: its place is kept too. A browser that remembers nothing — the first visit, a
// private window — keeps the room of one line (engines.css), and the page works the same.
export class EngineMovesRoom {
  static KEY = "engineMovesRoom";
  static UNKNOWN = { height: null, hidden: 0 };

  /** `height` — of the lines, in pixels, 0 where there were none; `hidden` — how many were put away. UNKNOWN where this browser remembers nothing. */
  get last() {
    try { return { ...EngineMovesRoom.UNKNOWN, ...JSON.parse(globalThis.localStorage.getItem(EngineMovesRoom.KEY)) }; } catch { return EngineMovesRoom.UNKNOWN; }
  }

  /** What `strip` takes now is remembered. */
  take(strip, hidden) {
    const height = Math.ceil(strip.getBoundingClientRect().height);
    try { globalThis.localStorage.setItem(EngineMovesRoom.KEY, JSON.stringify({ height, hidden })); } catch { /* a private window: see above */ }
  }
}
