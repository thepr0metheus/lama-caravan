// The Pools column of Routing, drawn (issue #754; the owner, 2026-12-22, of the mock-ups: «нравится как оно друг над другом было»): a pool's card with
// its rows one under another, the block «Напрямую» of the models called without a pool, and the line over the pools while the proxy is silent.
//
// A row from left to right: the triangle of the one that takes the next request, its number, the mark of what the model does, its name, the card it
// stands on, a word where the mark leaves something unsaid. What each of them says is decided in pool-step.js; here is how it stands on the page. What
// the pool does between its rows, its settings, its history stand in the panel below while the card is pointed at or pinned.
import { CaravanIcon } from "./caravan-icons.js";
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { PoolParts } from "./pool-parts.js";
import { PoolTarget } from "./pool-step.js";
import { escapeHtml } from "./utils.js";

/** A pool: its name, what it does and its rows. Of one row it is one line under the name; of two and more, a ladder with «N in turn» in the head. */
export class PoolCard {
  /** @param steps its rows with the controller's answer who takes the next request (PoolSteps) */
  constructor(steps, swap) { Object.assign(this, { swap, steps, pool: steps.pool, single: steps.rows.length === 1 }); }

  // The proxy's last switches between the pool's rows, newest first.
  static events(pool, runtime) {
    return (runtime.events || []).filter((e) => e.poolId === pool.id).slice(-5).reverse();
  }

  static historyHtml(pool, events, rowName) {
    const name = (id) => {
      const row = (pool.steps || []).find((s) => s.id === id);
      return row ? rowName(row) : String(id || "—");
    };
    return `<div class="pb-history" data-t="pb-history">${events.map((e) => `<div><time>${escapeHtml(Dating.of(lang).clock(Number(e.at)))}</time>`
      + `${escapeHtml(name(e.from))} → ${escapeHtml(name(e.to))}${(e.reasons || []).filter(r => r.reason === "model_deleted")
        .map(r => ` · ${escapeHtml(name(r.stepId))} — ${escapeHtml(t("poolModelDeleted"))}`).join("")}</div>`).join("")}</div>`;
  }

  static live(pool) { return `pool:${pool.id}`; }

  html() {
    const { pool, steps: { rows }, single } = this, id = escapeHtml(String(pool.id));
    // A pool with no row keeps the «＋ row» on its card: it is all it needs.
    return `<article class="pb-card pb-pool${single ? " single" : rows.length ? " turns" : ""}" data-pb-live="${escapeHtml(PoolCard.live(pool))}" data-pb-pool="${id}" data-pool-id="${id}" data-pb-node="pool:${id}"`
      + ` data-t="pb-pool" data-t-id="${id}"><span class="pb-dot in" data-pb-in aria-hidden="true"></span>${this.headHtml()}`
      + `<ol class="pool-ladder pb-rows">${rows.map((row, index) => this.rowHtml(row, index + 1)).join("")}</ol>`
      + `${rows.length ? "" : PoolParts.newOutHtml("new-row", "pb-add-row", t("pbAddRow"), t("pbDragRow"))}</article>`;
  }

  headHtml() {
    const { pool, steps } = this, n = steps.rows.length, name = escapeHtml(t("poolName")), copy = escapeHtml(t("poolCopy")), away = escapeHtml(t("poolDelete"));
    return `<header class="pb-pool-head">${PoolParts.gripHtml()}<span class="pb-pool-id" aria-hidden="true">id:</span>`
      + `<input class="pb-pool-name" data-pb-pool-name value="${escapeHtml(String(pool.name || ""))}" aria-label="${name}" title="${name}" data-t="pb-pool-name">`
      + (steps.nobody ? `<span class="pb-word warn" data-t="pb-pool-nobody" title="${escapeHtml(t("pbPoolNobodyTitle"))}">${escapeHtml(t("pbPoolNobody"))}</span>` : "")
      + (n > 1 ? `<span class="pb-turns" data-t="pb-pool-turns" title="${escapeHtml(t("pbTurnTitle"))}">${CaravanIcon.html("turns")} ${escapeHtml(t("pbPoolTurns", { n: String(n) }))}</span>` : "")
      + `${PoolParts.kindHtml(pool.kind)}<button class="pb-tool" type="button" data-pb-pool-copy data-t="pb-pool-copy" title="${copy}" aria-label="${copy}">${CaravanIcon.html("copy")}</button>`
      + `<button class="pb-tool del" type="button" data-pb-pool-delete data-t="pb-pool-delete" title="${away}" aria-label="${away}">${CaravanIcon.html("delete")}</button></header>`;
  }

  rowHtml(step, number) {
    const { word } = step, at = escapeHtml(step.id), row = escapeHtml(String(step.row.id)), hint = escapeHtml(t("pbRowNext")), order = escapeHtml(t("poolOrder")), remove = escapeHtml(t("poolStepRemove"));
    // Where there is one row, there is nobody to be the next one instead of.
    const next = step.next && !this.single, replace = step.gone && !step.cloud, opened = replace && this.swap?.shows(step);
    const looks = Object.entries({ next, open: step.open, gone: step.gone, dim: step.dim, run: word?.tone === "go", off: step.row.enabled === false }).filter(([, on]) => on).map(([look]) => ` ${look}`).join("");
    return `<li class="pool-rung"><div class="pool-step pb-row${looks}" data-pool-step="${row}" data-pb-row="${row}" data-pb-node="row:${at}" data-t="pb-row" data-t-id="${at}" data-t-state="${escapeHtml(step.look)}"${next ? ` title="${hint}"` : ""}>`
      + (next ? `<i class="pb-next" data-t="pb-row-next" role="img" aria-label="${hint}"></i>` : "")
      + (this.single ? "" : `<span data-pool-grip tabindex="0" role="button" title="${order}" aria-label="${order}">${CaravanIcon.html("grip")}</span><span class="pb-rank">${number}</span>`)
      + step.markHtml(word?.state)
      + (step.open ? `<span class="pb-target open">${escapeHtml(t("pbRowOpen"))}</span>` : step.nameHtml())
      + (word ? `<span class="pb-word ${word.tone}" dir="auto" data-t="pb-row-word" data-t-state="${word.tone}">${escapeHtml(word.text)}</span>` : "")
      + (replace ? `<button class="pb-swap-open" type="button" data-pb-swap-open data-t="pb-swap-open" aria-expanded="${!!opened}" aria-label="${escapeHtml(t("poolReplace") + " · " + step.name)}">${escapeHtml(t("poolReplace"))}</button>` : "")
      + `<button class="pb-tool del" type="button" data-pb-row-remove data-t="pb-row-remove" title="${remove}" aria-label="${remove}">${CaravanIcon.html("delete")}</button>`
      + `<span class="pb-dot out${step.open || step.gone ? " open" : ""}" data-pb-out="row" title="${escapeHtml(t("pbDragRow"))}"></span></div>${opened ? this.swap.html() : ""}</li>`;
  }
}

/** «Напрямую» (the owner, 2026-10-27, option В2): a row for each model a client calls now without a pool — one row a model, whatever number of clients
 *  call it. A client's cable runs to the row, the row's on to its model: no cable crosses the column of pools. */
export class StraightBlock {
  static LIVE = "direct";

  /**
   * @param rows the models called straight (PoolBoard.directRows)
   * @param clients the board's clients (ConsumerCards.of): a row names those that call it
   */
  constructor({ rows, clients, reading }) { Object.assign(this, { rows, clients, reading }); }

  html() {
    const { rows } = this, paths = rows.filter((row) => row.state !== "recent").length;
    const count = paths ? t("pbDirectPaths", { n: String(paths) }) : t(rows.length ? "pbDirectPicked" : "pbDirectNone");
    return `<section class="pb-direct" data-pb-live="${StraightBlock.LIVE}" data-pb-direct-block data-t="pb-direct" data-t-state="${rows.length ? "paths" : "quiet"}">`
      + `<div class="pb-direct-head"><span class="pb-direct-title">${escapeHtml(t("pbDirect"))}</span><span class="pb-direct-sub">${escapeHtml(t("pbDirectSub"))}</span>`
      + `<span class="pb-direct-count" data-t="pb-direct-count">${escapeHtml(count)}</span></div>${rows.map((row) => this.rowHtml(row)).join("")}</section>`;
  }

  rowHtml({ pool, name, target, clients, state, count }) {
    const id = escapeHtml(pool), model = new PoolTarget(target, this.reading);
    // A client the board no longer has is said as no client, never by a number.
    const who = clients.map((one) => String(this.clients.find((client) => String(client.id) === one)?.label || "?")).join(", ");
    const note = escapeHtml(state === "recent" ? t("pbDirectCalled", { who, n: String(count) }) : state === "ended" ? t("pbDirectEnded", { who }) : who);
    return `<div class="pb-direct-row ${state}" data-pb-direct="${id}" data-pb-node="direct:${id}" data-t="pb-direct-row" data-t-id="${id}" data-t-state="${state}"><span class="pb-dot in" data-pb-direct-in aria-hidden="true"></span>`
      + `${model.markHtml()}${model.nameHtml(name, "pb-direct-name")}`
      + `<span class="pb-direct-who" title="${note}">${note}</span><span class="pb-dot out" data-pb-direct-out aria-hidden="true"></span></div>`;
  }
}

/** The line over the pools while the proxy is silent: who would answer is not known then, and the triangles are gone. Its place is always on the page,
 *  so that a screen reader is told when the words come. */
export class ProxyLine {
  static LIVE = "proxy";

  constructor(reading) { this.reading = reading; }

  html() {
    return `<div data-pb-live="${ProxyLine.LIVE}" data-t="pb-proxy" role="status">`
      + `${this.reading.silent ? `<p class="pb-empty pb-silent" data-t="pb-proxy-silent">${escapeHtml(t("pbProxySilent"))}</p>` : ""}</div>`;
  }
}
