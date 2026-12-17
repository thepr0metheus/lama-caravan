// The drops along the blocks of a cell that answers a request, on the rack of a machine's page (Papyrus caravan-machine-page-call, variant A;
// the owner's pick of 2026-11-08 from the mockup https://claude.ai/artifact/2EL6P9Uq4DmWUScrwSMhuC). They are the board's own drops
// (cable-flow.js CableFlow): a dash of 1px with round caps every 26px, a lap of 380 ms, both ways at once, clear at the two ends, coming up
// over 600 ms and going down over 900 ms, on the one clock of every drop on the page. A cell split over a card and the RAM answers on both
// at once, so its drops run on both of its blocks; a track for each request it answers, up to four.
import { CableFlow } from "./cable-flow.js";

/**
 * The layer of drops over a rack's lanes (`.machine-rack-lanes`), drawn from what the blocks say: a block whose cell answers says how many
 * requests (`data-calls`, MachineHeadLive.fill), and its drops run from end to end of it, under none of its words — a track that would cross
 * the block's figure runs up to it and on after it, each run clear at its own ends. The layer is drawn anew at every live patch of the page
 * and every second of the monitor (MachineHeadLive.patch, `tick`), so the drops of a block keep coming up, running and going down by the
 * clock, whatever the number of drawings; a block that stops answering has its drops go down where they were (`CableFlow.ghosts`).
 *
 * Its keys are its own (`SCOPE`): the board's cables and Routing's keep theirs, and one layer's drawing does not end the drops of another.
 */
export class RackFlow {
  static SCOPE = "rack:";
  /** Where a block's tracks run, px from its middle, by how many requests it answers (more than four share the fourth's look). */
  static TRACKS = { 1: [0], 2: [-4.5, 4.5], 3: [-7, 0, 7], 4: [-8.25, -2.75, 2.75, 8.25] };
  /** How large a drop is, px: the stroke of `.cable-flow` (cables.css), so a track crosses the block's figure when a drop on it would touch the
   *  figure's box. The room the drops leave either side of the figure. */
  static DROP = 4.5;
  static GAP = 7;
  /** How far from a block's two ends a run begins and ends, px: the block's own edge and the gap after it are no place for a drop. */
  static INSET = { start: 3, end: 5 };
  /** A run shorter than this, px, has no room for a drop. */
  static SHORTEST = 16;

  /** The tracks of a block whose cell answers `calls` requests: their offsets from its middle, px. */
  static tracks(calls) {
    const n = Math.min(4, Math.max(0, Math.floor(Number(calls) || 0)));
    return n ? RackFlow.TRACKS[n] : [];
  }

  /**
   * The runs of drops along one block: `box` is its rectangle and `words` the label and amount rectangles (null when empty), both in the layer's
   * pixels ({left, right, top, bottom}); `calls` how many requests its cell answers. → [{track, part, y, x1, x2}], `part` "whole", or "0"/"1"
   * for runs on either side of a word, and "2" past both words.
   */
  static runs(box, words, calls) {
    const tracks = RackFlow.tracks(calls);
    if (!box || !tracks.length) return [];
    const middle = (box.top + box.bottom) / 2;
    const round = (v) => Math.round(v * 10) / 10;
    const start = box.left + RackFlow.INSET.start;
    const end = box.right - RackFlow.INSET.end;
    const out = [];
    const half = RackFlow.DROP / 2;
    const labels = [words].flat().filter(word => word && word.right > word.left).sort((a,b) => a.left - b.left);
    tracks.forEach((offset, track) => {
      const at = middle + offset;
      const y = round(at);
      const spans = [];
      let from = start;
      for (const word of labels) {
        if (at + half <= word.top || at - half >= word.bottom) continue;
        spans.push([from, word.left - RackFlow.GAP]);
        from = Math.max(from, word.right + RackFlow.GAP);
      }
      spans.push([from, end]);
      spans.forEach(([x1, x2], i) => {
        if (x2 - x1 < RackFlow.SHORTEST) return;
        out.push({ track, part: spans.length > 1 ? String(i) : "whole", y, x1: round(x1), x2: round(x2) });
      });
    });
    return out;
  }

  /** The drops of one block as markup, on the board's clock: each run its twin, keyed by the cell, the lane, the track and the run. `stage`: the
   *  cell's prefill/decode, the rim's colour (issue #45). */
  static blockHtml(cellId, lane, box, words, calls, now, stage = "") {
    const tracks = RackFlow.tracks(calls).length;
    return RackFlow.runs(box, words, calls).map(({ track, part, y, x1, x2 }) => CableFlow.twin(`M${x1} ${y}H${x2}`, "", now, {
      key: `${RackFlow.SCOPE}${cellId}|${lane}|${track}|${part}`, from: { x: x1, y }, to: { x: x2, y },
      shift: Math.round((track * CableFlow.LAP_MS) / Math.max(1, tracks)), stage,
    })).join("");
  }

  /**
   * Draws the layer over `lanes`, the rack's column of lanes: its svg is made when it is missing (a drawing of the page writes the column
   * anew), and written only when its drops change — none drawn and none going down leaves it as it is.
   */
  static draw(lanes, now = Date.now()) {
    if (typeof lanes?.querySelectorAll !== "function" || typeof lanes.getBoundingClientRect !== "function") return;
    let svg = lanes.querySelector(":scope > .machine-rack-flow");
    const blocks = [...lanes.querySelectorAll(".ui-lane-blk[data-calls]")];
    if (!svg && !blocks.length && !RackFlow.going()) return;
    if (!svg) {
      lanes.insertAdjacentHTML("beforeend", '<svg class="machine-rack-flow" aria-hidden="true" focusable="false"></svg>');
      svg = lanes.querySelector(":scope > .machine-rack-flow");
    }
    const frame = lanes.getBoundingClientRect();
    const rel = (r) => ({ left: r.left - frame.left, right: r.right - frame.left, top: r.top - frame.top, bottom: r.bottom - frame.top });
    CableFlow.round(RackFlow.SCOPE);
    let html = "";
    for (const block of blocks) {
      const lane = block.closest(".ui-lane")?.dataset?.tId || "";
      const words = ["strong","span"].map(tag => block.querySelector(tag)?.getBoundingClientRect())
        .filter(box => box?.width > 0).map(rel);
      html += RackFlow.blockHtml(block.dataset.machinePick || "", lane, rel(block.getBoundingClientRect()), words, block.dataset.calls, now, block.dataset.stage || "");
    }
    html += CableFlow.ghosts(now, RackFlow.SCOPE);
    svg.setAttribute("viewBox", `0 0 ${Math.max(1, Math.round(frame.width))} ${Math.max(1, Math.round(frame.height))}`);
    if (svg.innerHTML !== html) svg.innerHTML = html;
  }

  /** Whether the clock still keeps drops of a rack — drawn or going down: a rack with no block that answers is drawn while they go. */
  static going() {
    return [...CableFlow.seen.keys()].some((key) => key.startsWith(RackFlow.SCOPE));
  }

  /** Every rack of the page, drawn: the board's tick of the monitor calls this each second (topology-activity.js), as it redraws its charts. */
  static redraw(root = globalThis.document, now = Date.now()) {
    for (const lanes of root?.querySelectorAll?.(".machine-rack-lanes") || []) RackFlow.draw(lanes, now);
  }
}
