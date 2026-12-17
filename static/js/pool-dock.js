// The strip under Routing (the owner, 2026-10-13: of the three mockups he chose "details in a strip below"):
// what the board's trace points at — a card under the pointer, or one pinned by a click — said in one place:
// its name, the route that lights across the columns, and its details. The cards keep a name and what is news
// (⚠, off, serving); the rest stands here, where it covers no neighbour and moves no cable.
// The strip is ALWAYS there (issue #8, 2026-11-12: "давай этот блок внизу всегда отображать. под ним не должно
// быть контента"): it stands under the columns in the flow, nothing scrolls under it, and with nothing pointed
// at it says what to do (emptyHtml) — the hiding of 2026-10-14 is replaced by that decision.
//
// The board gives the readings (`reader`, PoolBoard.dockReader) and this draws them; it decides nothing.
// A trace key is the board's own (PoolBoard.path): client:<client id>, pool:<id>, row:<pool>/<row>,
// direct:<pool of one row> (a row of «Напрямую», 1.3.675), model:<key>.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class PoolDock {
  // A trace key → what the strip is about: the kind of card, and its id. A row says its pool; a row of
  // «Напрямую» its model's pool of one row. A key the board does not know says nothing: the strip keeps
  // what it said last rather than guess.
  static aim(key) {
    const [prefix, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    if (!id) return null;
    if (prefix === "client") return { kind: "client", id };
    if (prefix === "direct") return { kind: "direct", id };
    if (prefix === "pool") return { kind: "pool", id };
    if (prefix === "row") return { kind: "pool", id: id.split("/")[0] };
    if (prefix === "model") return { kind: "model", id };
    return null;
  }

  // The strip drawn from a reader — {aim, pinned, name, subHtml, route, detailsHtml}. With no reader the board
  // keeps what the strip said last (PoolBoard.paintDock), and the first drawing is emptyHtml. A level of the
  // route with no names says so (—): a pool no client called is not a blank.
  html(reader) {
    const route = reader.route.map(({ label, names }) => {
      const said = names.join(", ");
      return `<div><dt title="${escapeHtml(label)}">${escapeHtml(label)}</dt><dd title="${escapeHtml(said)}">${said ? escapeHtml(said) : "—"}</dd></div>`;
    }).join("");
    return `<div class="pb-dock-id" data-t="pb-dock-id">`
      + `<b class="pb-dock-name" title="${escapeHtml(reader.name)}">${escapeHtml(reader.name)}</b>`
      + `<span class="pb-dock-sub">${reader.subHtml}</span>`
      + `<dl class="pb-route" data-t="pb-route">${route}</dl>`
      + `<span class="pb-dock-foot" data-t="pb-dock-foot">${escapeHtml(t(reader.pinned ? "pbDockPinned" : "pbDockPin"))}</span>`
      + `</div><div class="pb-dock-body" data-t="pb-dock-body">${reader.detailsHtml}</div>`;
  }

  // The strip with nothing pointed at or pinned: it stays (issue #8) and says what to do. This is the board's
  // first drawing (PoolBoard.dockHtml draws it while nothing has been drawn yet); once a card has been read, the
  // strip keeps that last drawing instead, so the pointer crossing the gap between two cards flashes nothing.
  static emptyHtml() {
    return `<div class="pb-dock-empty" data-t="pb-dock-empty">${escapeHtml(t("pbDockEmpty"))}</div>`;
  }

  // What the strip is about, for its `data-t-state`.
  static state(reader) {
    return reader ? reader.aim.kind : "empty";
  }
}
