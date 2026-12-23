// The panel under Routing (the owner, 2026-10-13: of the three mockups he chose "details in a strip below"): what the board points at — a card under the
// pointer, or one pinned by a click — said in one place: its name, the route that lights across the columns, and its details. The cards keep a name and
// what is news; the rest stands here, where it covers no neighbour and moves no cable.
//
// The panel is ALWAYS there (issue #8, 2026-11-12: "давай этот блок внизу всегда отображать. под ним не должно быть контента"): it stands under the
// columns in the flow, nothing scrolls under it, and its height does not change. With nothing pointed at it says what to do and what the marks of the
// page mean (issue #754).
//
// It is one part of the page that lives (pool-live.js): the monitor's beat writes over it where it stands. What each card shows is drawn by its own
// module — a model by model-panel.js, a pool by pool-panel.js —; this is the frame, and it decides nothing. A trace key is the board's own
// (PoolBoard.path): client:<client id>, pool:<id>, row:<pool>/<row>, direct:<pool of one row> (a row of «Напрямую», 1.3.675), model:<key>.
import { t } from "./i18n.js";
import { ModelMark } from "./model-mark.js";
import { escapeHtml } from "./utils.js";

export class PoolDock {
  static LIVE = "dock";

  /** How long the panel goes on saying the last card, ms: the pointer that crosses the gap between two cards does not flash the hint. */
  static LINGER = 300;

  /** The marks of the page with what each means, in the order of their rarity: what a person sees at rest first. */
  static KEY = [["live", "pbMarkLive"], ["held", "pbKeyHeld"], ["ask", "pbMarkAsk"], ["up", "pbMarkUp"], ["off", "pbKeyOff"], ["bad", "pbMarkBad"]];

  /** A trace key → what the panel is about: the kind of card, and its id. A row says its pool; a row of «Напрямую» its model's pool of one row. null —
   *  nothing is pointed at, or the board does not know the key. */
  static aim(key) {
    const [prefix, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    if (!id) return null;
    if (["client", "direct", "pool", "model"].includes(prefix)) return { kind: prefix, id };
    return prefix === "row" ? { kind: "pool", id: id.split("/")[0] } : null;
  }

  /** The whole panel. `reader` — {aim, pinned, name, subHtml, route, detailsHtml} of what is pointed at, or null; `bare` — the page has neither a machine
   *  nor an account. Only a pinned one takes the pointer: any other is `inert`, and a card under it can still be pointed at. */
  html(reader, bare) {
    return `<aside class="pb-dock" data-pb-dock data-pb-live="${PoolDock.LIVE}" data-t="pb-dock" data-t-state="${reader ? reader.aim.kind : "empty"}"${reader?.pinned ? "" : " inert"}>`
      + `${reader ? PoolDock.cardHtml(reader) : PoolDock.emptyHtml(bare)}</aside>`;
  }

  /** The parts carry the card's id: of another card they are other elements, and what was typed for one is not left in a field of the next. A level of the
   *  route with no names says so (—): a pool no client called is not a blank. */
  static cardHtml({ aim, name, subHtml, route, pinned, detailsHtml }) {
    const id = escapeHtml(`${aim.kind}:${aim.id}`), said = escapeHtml(name);
    const line = ({ label, names }) => { const words = escapeHtml(names.join(", ")), what = escapeHtml(label); return `<div><dt title="${what}">${what}</dt><dd title="${words}">${words || "—"}</dd></div>`; };
    return `<div class="pb-dock-id" data-t="pb-dock-id" data-t-id="${id}"><b class="pb-dock-name" title="${said}">${said}</b><span class="pb-dock-sub">${subHtml}</span>`
      + `<dl class="pb-route" data-t="pb-route">${route.map(line).join("")}</dl>`
      + `<span class="pb-dock-foot" data-t="pb-dock-foot">${escapeHtml(t(pinned ? "pbDockPinned" : "pbDockPin"))}</span>`
      + `</div><div class="pb-dock-body" data-t="pb-dock-body" data-t-id="${id}">${detailsHtml}</div>`;
  }

  /** Nothing is pointed at or pinned: what to do, and the key to the marks. A page with nothing on it says where to begin, and has no marks to explain. */
  static emptyHtml(bare) {
    const item = (mark, words) => `<li>${mark}${escapeHtml(t(words))}</li>`;
    const key = PoolDock.KEY.map(([look, words]) => item(ModelMark.html(look, { beside: true }), words)).join("") + item('<i class="pb-next" aria-hidden="true"></i>', "pbKeyNext");
    return `<div class="pb-dock-empty" data-t="pb-dock-empty"><p>${escapeHtml(t(bare ? "pbDockStart" : "pbDockEmpty"))}</p>${bare ? "" : `<ul class="pb-marks-key" data-t="pb-marks-key">${key}</ul>`}</div>`;
  }
}
