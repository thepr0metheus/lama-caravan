// The way a cell's requests come to it, read off the topology. It lived in topology-activity.js until 2026-11-08; a module of its own so
// that a machine's page reads it (the queue of a cell's model, cell-call.js) without the board's activity and everything that imports.
import { topology } from "./state.js";

/**
 * The way a cell's requests come to it: the router output of its machine's model, of which the cell is a copy (the model's `copies`
 * in its machine's `entryModels`, by the cell's id). A request names the model, and the machine's entry hands it to one of the
 * model's running copies; which one is not said. A cell was an output of its own by its port (`srv:<port>`) until 2026-11-07: it
 * holds a port only while it runs now, and its machine's model reaches it (Papyrus caravan-scout-port-lease, step 3).
 *
 * Read off one topology at a time and kept with it: a reading is never changed in place (state.js setTopology puts a new one), so
 * the index of a reading is never stale, and the board's per-second ticks ask it for every card without walking the fleet again.
 */
export class CellOutput {
  static #readings = new WeakMap();

  /** cellId → the output of the model that lists the cell among its copies, for the topology `top`. */
  static index(top) {
    if (!top || typeof top !== "object") return new Map();
    const known = CellOutput.#readings.get(top);
    if (known) return known;
    const found = new Map();
    const outs = (top.routers || []).flatMap((r) => (Array.isArray(r?.outputs) ? r.outputs : []))
      .filter((o) => String(o?.upstreamType || "") === "machine");
    for (const node of top.nodes || []) {
      for (const model of Array.isArray(node?.entryModels) ? node.entryModels : []) {
        const out = outs.find((o) => String(o.hostId || "") === String(node.id) && String(o.upstreamModel || "") === String(model?.id || ""));
        if (!out) continue;
        for (const copy of Array.isArray(model?.copies) ? model.copies : []) {
          if (copy?.id) found.set(String(copy.id), out);
        }
      }
    }
    CellOutput.#readings.set(top, found);
    return found;
  }

  /** The output that reaches cell `cellId`; null for a cell no model of its machine lists — its scout lists no models, or not it. */
  static of(cellId, top = topology) {
    return CellOutput.index(top).get(String(cellId || "")) || null;
  }

  /** The queue the cell's requests stand in: its model's, as the controller names it on the model's output (`slotGroup`, the key of
   *  the proxy's slotTotals, which the proxy stamps on each request it sends there as `upstream`); "" when nothing names one. */
  static group(cellId, top = topology) {
    return String(CellOutput.of(cellId, top)?.slotGroup || "");
  }

  /** The cells whose requests stand in queue `group`, each once: the copies of one model. */
  static cellsIn(group, top = topology) {
    if (!group) return [];
    const cells = new Map();
    // Each cell is in the topology once, on its machine (issue #85: `server.llamaServers` carried them all a second time).
    const rows = (top?.nodes || []).flatMap((n) => n.servers || []);
    for (const s of rows) {
      const id = String(s?.cellId || "");
      if (id && !cells.has(id) && CellOutput.group(id, top) === group) cells.set(id, s);
    }
    return [...cells.values()];
  }
}
