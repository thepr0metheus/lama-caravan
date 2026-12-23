// How many slots a cell has: the count its chips are drawn by, one a slot, and the one its row of facts says.
import { t } from "./i18n.js";
import { topology, ui } from "./state.js";

/** The slots of the queue group a cell answers for (`topologyServerGroup`): how many requests the caravan lets into it at once. The chips
 *  (topology-activity.js) and the fact over them both ask here, so they cannot disagree. */
export class CellSlots {
  constructor(group = "") {
    // The proxy's own count of this server's places: its --parallel, the length of its /slots. While nobody has said it the queue goes by the
    // effective number or the policy's, and so does this.
    const said = group ? Number(ui.latestSystemMonitor?.latest?.agentProxies?.slotTotals?.[group] || 0) : 0;
    this.total = Math.max(1, said || Number(topology?.effectiveSlots || 0) || Number(topology?.proxyPolicy?.maxSlots || 1));
  }

  /** A fact of the Power step's row (stage-parts.js, issue #676). */
  fact() {
    return { id: "slots", word: t("topologySlots"), text: String(this.total), state: "known", live: true };
  }
}
