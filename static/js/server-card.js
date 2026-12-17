import { CaravanIcon } from "./caravan-icons.js";
import { CARD_FOLD, CardFold } from "./card-fold.js";
import { CellBody } from "./cell-body.js";
import { CellChips } from "./cell-chips.js";
import { CellControls } from "./cell-controls.js";
import { CellError } from "./cell-error.js";
import { CellLabel } from "./cell-label.js";
import { CellLife } from "./cell-life.js";
import { CellMake } from "./cell-make.js";
import { CellName } from "./cell-name.js";
import { CellPlace } from "./cell-place.js";
import { t } from "./i18n.js";
import { ServerLine } from "./server-line.js";
import { topology } from "./state.js";
import { topologyRuntimePanelHtml, topologyServerGroup } from "./topology-activity.js";
import { topologyServerUpstreamHost } from "./topology-proxies.js";
import { escapeHtml } from "./utils.js";

/**
 * The card of one cell on a machine's lane, in the parts that make it: where the cell stands (`life`), what it is made of (`make`), its chips,
 * where it computes, its names, its body, its controls, its errors and its window. Each part reads the ones above it and no other; the card
 * is the one that says which part comes after which, and `html()` is what the lane draws.
 *
 * `fold` asks for the lane's folding: a quiet cell becomes a line whose full card floats open on hover (card-fold.js). Without it — the
 * tests, the detail views — the card is drawn exactly as it always was.
 * `only`: the launcher the machine's chips narrow its cells to ("caravan" or an engine runner's id), "" for all — the lane decides it
 * (nodesLaneHtml). `picks`: the machine's page asks for the entry of each cell it draws (ServerLine).
 */
export class ServerCard {
  /** The HTML of a cell's card, as the board draws it: the one way in for the lane and the pins. */
  static html(node, s, options = {}) {
    return new ServerCard(node, s, options).html();
  }

  constructor(node, s, { fold = false, only = "", picks = null } = {}) {
    this.node = node;
    this.s = s;
    this.fold = fold;
    this.only = only;
    this.picks = picks;
    // A cell is known by its own id and by nothing else (2026-11-08): it holds a port only while it runs — its scout leases one at
    // the start (Papyrus caravan-scout-port-lease) — so its card, its line, its window, its controls (data-cell-id) and the states of
    // what is being done to it (remote-cells.js) all go by the id, and no part of the card names a port.
    this.cellId = String(s.cellId || "");
    // What the card calls the cell, read once (CellName): its blocks, its line, its window and its confirms say it alike.
    this.named = new CellName(s);
    this.life = new CellLife(this);
    this.make = new CellMake(this);
    this.chips = new CellChips(this);
    this.place = new CellPlace(this);
    this.label = new CellLabel(this);
    this.body = new CellBody(this);
    this.controls = new CellControls(this);
    this.errors = new CellError(this);
    this.folded = new ServerLine(this);
  }

  /** The card as the lane draws it: the full card, the folded line, or the mark of a cell the lane hides. */
  html() {
    const { anchorHtml } = this.controls;
    const { cellId, fold, node, only, picks } = this;
    const { engineRunner } = this.make;
    const { foldMode, settle } = this.folded;
    const { isNewReserved } = this.life;
    // The machine's eye hides what is not running. The cell being worked on
    // stays: one just reserved, and the one whose window is open. A hidden cell
    // leaves a mark, not nothing: a cable looks for its handle, and must learn
    // the cell was put away, not lost (cables.js).
    // The machine's chips hide the cells another launcher runs, on the same
    // terms. The mark says which rule hid the cell: the eye counts only its own.
    // The machine's own page hides none: its map and its list of models show every cell,
    // and each needs its window in the page (variant В, 1.3.634).
    const kept = isNewReserved || !!picks;
    const hiddenBy = !fold || kept ? ""
      : (only && only !== (engineRunner ? engineRunner.id : "caravan")) ? "launcher"
        : (CARD_FOLD.hidesIdle(node.id) && CardFold.cellIdle(settle)) ? "idle" : "";
    if (hiddenBy) {
      return `<span hidden data-cell-hidden="${escapeHtml(cellId)}" data-cell-hidden-by="${hiddenBy}"></span>`;
    }
    if (foldMode === "full") return this.cardHtml(anchorHtml);
    return this.folded.html();
  }

  /** The full card (`anchor`: the cable's handle, which the line owns while the card is folded). */
  cardHtml(anchor) {
    const { _vramClaim } = this.place;
    const { bodyBlock, cardCls, progressPanel } = this.body;
    const { bootBtn, delBtn, lifecycleBar, liveBtn, pageBtn, playBtn, stopBtn, talkBtn } = this.controls;
    const { cellId, node, s } = this;
    const { cellTitle } = this.label;
    const { errorBlockHtml } = this.errors;
    const { isReserved, running } = this.life;
    // The cell's own note and its model's (written on /models), under the card's body and in the window's overview: one place.
    const notesHtml = (() => {
      const note = (topology?.cellNotes || {})[cellId];
      // The comment on the cell's model, one for all its quants (written on /models), stands under the cell's own note. The same words on
      // both are said once, as the cell's own.
      const model = (topology?.cellModelNotes || {})[cellId];
      return (note ? `<div class="node-server-note" title="${escapeHtml(note)}">${CaravanIcon.html("note")} ${escapeHtml(note)}</div>` : "")
        + (model && model !== note
          ? `<div class="node-server-note model" data-t="cell-model-note" data-t-id="${escapeHtml(cellId)}"`
            + ` title="${escapeHtml(t("cellModelNoteTip"))}&#10;&#10;${escapeHtml(model)}">${CaravanIcon.html("book")} ${escapeHtml(model)}</div>` : "");
    })();
    return `
    <article class="node-server ${cardCls}"
             data-t="cell-card" data-t-id="${escapeHtml(cellId)}" aria-label="${escapeHtml(t("a11yCell"))} ${escapeHtml(cellTitle)}" data-topology-llama="1" data-cell-id="${escapeHtml(cellId)}" data-llama-host="${escapeHtml(topologyServerUpstreamHost(s, node))}"
             ${_vramClaim ? `data-cell-node="${escapeHtml(String(node.id))}" data-cell-vram="${escapeHtml(_vramClaim)}"` : ""}>
      ${running ? '<span class="cell-beam" aria-hidden="true"></span>' : ""}
      ${anchor}
      <div class="node-ctrl-row">
        ${playBtn}${stopBtn}${bootBtn}${talkBtn}${liveBtn}${pageBtn}${delBtn}
      </div>
      ${lifecycleBar}
      ${bodyBlock
          ? (isReserved
              ? `<div class="node-server-body">${bodyBlock}${(() => `<div class="topology-runtime-panel llama ghost-slots"><div class="topology-runtime-slots-head"><strong>${escapeHtml(t("topologySlots"))} <span class="topology-muted">1</span></strong></div><div class="topology-runtime-slots slot-chips-row"><span class="slot-chip idle"></span></div></div>`)()}</div>${progressPanel}`
              : `<div class="node-server-body">${bodyBlock}${topologyRuntimePanelHtml(topologyServerGroup(s))}</div>${progressPanel}`)
          : progressPanel}
      ${notesHtml}
      ${errorBlockHtml}
    </article>`;
  }
}
