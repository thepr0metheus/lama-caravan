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
import { OnDemandWaits } from "./on-demand.js";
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
   *  nor an account; `silence` — that the controller does not answer (`oldHtml`). What the panel says of a card takes the pointer and the keyboard only
   *  while the card is pinned: else it is `inert`. On a phone the card scrolls as one (pool-board.css): a drawing of the page leaves it where it was
   *  (`data-pb-scroll`), and another card, another element by its id, begins at its top. */
  html(reader, bare, silence = null) {
    const id = reader && escapeHtml(`${reader.aim.kind}:${reader.aim.id}`), card = reader ? ` data-t-id="${id}" data-pb-scroll="dock-card"` : "";
    return `<aside class="pb-dock" data-pb-dock data-pb-live="${PoolDock.LIVE}" data-t="pb-dock" data-t-state="${reader ? reader.aim.kind : "empty"}">${PoolDock.oldHtml(silence)}`
      + `<div class="pb-dock-in" data-t="pb-dock-in"${card}${reader?.pinned ? "" : " inert"}>${reader ? PoolDock.cardHtml(reader, id) : PoolDock.emptyHtml(bare, !!silence)}</div></aside>`;
  }

  /** A line over all the panel says, while the controller does not answer: `silence` — {since, now}, its moments, seconds; null — it answers. What stands on
   *  the page is what it said last (issue #772). The panel keeps its height, and the columns over it their place. The line's own place is always there, so that
   *  a screen reader is told when the words come. The sentence runs its language's way (`bdi`): the Arabic one holds a Latin name and a time. */
  static oldHtml(silence) {
    const words = silence && `<p><bdi>${escapeHtml(t("pbCaravanSilent", { time: OnDemandWaits.heard(silence.since, silence.now) }))}</bdi></p>`;
    return `<div class="pb-dock-old" data-t="pb-dock-old" role="status">${words || ""}</div>`;
  }

  /** The parts carry the card's id: of another card they are other elements, and what was typed for one is not left in a field of the next. A level of the
   *  route with no names says so (—): a pool no client called is not a blank. */
  static cardHtml({ name, subHtml, route, pinned, detailsHtml }, id) {
    const said = escapeHtml(name);
    const line = ({ label, names }) => { const words = escapeHtml(names.join(", ")), what = escapeHtml(label); return `<div><dt title="${what}">${what}</dt><dd title="${words}">${words || "—"}</dd></div>`; };
    return `<div class="pb-dock-id" data-t="pb-dock-id" data-t-id="${id}"><b class="pb-dock-name" title="${said}">${said}</b><span class="pb-dock-sub">${subHtml}</span>`
      + `<dl class="pb-route" data-t="pb-route">${route.map(line).join("")}</dl>`
      + `<span class="pb-dock-foot" data-t="pb-dock-foot">${escapeHtml(t(pinned ? "pbDockPinned" : "pbDockPin"))}</span>`
      + `</div><div class="pb-dock-body" data-t="pb-dock-body" data-t-id="${id}">${detailsHtml}</div>`;
  }

  /** Nothing is pointed at or pinned: what to do, and the key to the marks. A page with nothing on it says where to begin, and has no marks to explain. Of an
   *  `old` page the panel says that instead of what to do: on a phone the marks leave no room for both. */
  static emptyHtml(bare, old) {
    const item = (mark, words) => `<li>${mark}${escapeHtml(t(words))}</li>`;
    const key = PoolDock.KEY.map(([look, words]) => item(ModelMark.html(look, { beside: true }), words)).join("") + item('<i class="pb-next" aria-hidden="true"></i>', "pbKeyNext");
    const todo = old ? "" : `<p>${escapeHtml(t(bare ? "pbDockStart" : "pbDockEmpty"))}</p>`;
    return `<div class="pb-dock-empty" data-t="pb-dock-empty">${todo}${bare ? "" : `<ul class="pb-marks-key" data-t="pb-marks-key">${key}</ul>`}</div>`;
  }
}
