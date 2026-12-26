// The Models column of Routing: a machine as its video cards (issue #754; the owner, 2026-12-22, of the mock-ups: «Плитки карт»).
//
// Under the machine's name stands the count of its models, then a tile for each card in the order of their numbers: the models of the on-demand group
// that has the card, and before them one outside every group that stands on it. The bar under a name is the card's memory: the models that stand take
// it one after another, the share of any other starts at the card's beginning, so the eye sees who fits beside whom. Last stands the tile of the models
// that do not come up by themselves, most of them folded under one button.
//
// What a model does is its state (model-state.js), what it takes is its room (model-room.js). Here is only where it stands and what of it is said. A
// sentence with a figure or a name in it says its own direction (`dir`): in Arabic it is read from the right, on a page laid from the left.
import { CardRoom } from "./placement.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { PathLine } from "./launch-path-line.js";
import { MachineMap } from "./machine-head.js";
import { ModelMark } from "./model-mark.js";
import { ModelQueue } from "./model-queue.js";
import { OnDemandWaits } from "./on-demand.js";
import { OnDemandJoin } from "./on-demand-joins.js";
import { PoolParts } from "./pool-parts.js";
import { RackFace } from "./rack-face.js";
import { RackScale } from "./rack-scale.js";
import { escapeHtml } from "./utils.js";

/** A video card as the head of its tile says it. */
export class TileCard {
  constructor(index, node, scale) {
    const gpu = (node?.gpus || []).find((one) => String(one?.index) === String(index)), said = CardRoom.said(gpu?.memoryFreeMiB);
    this.index = index;
    this.name = MachineMap.cardName(gpu?.name);
    this.total = CardRoom.said(gpu?.memoryTotalMiB);
    this.free = said ?? CardRoom.freeMiB(gpu);
    // Its total less its use, where the machine does not say what is free: the machine's page marks it the same way.
    this.about = said === null ? "≈" : "";
    this.share = Number((scale.bar({ device: "card", total: this.total }) / 100).toFixed(4));
  }

  get label() { return [`GPU ${this.index}`, this.name].filter(Boolean).join(" · "); }

  /** Whether its memory is known: without it the tile has no bars. */
  get measured() { return this.total > 0 && this.free !== null; }

  /** «свободно 9,0 из 31,8 ГиБ»: the card's own measure, the figure of the machine's page. */
  get room() {
    if (!this.measured) return t("machineMapNoCard");
    return t("pbTileFree", { free: this.about + RackFace.amount(this.free * 2 ** 20, false), total: RackFace.amount(this.total * 2 ** 20) });
  }
}

/** A local model as its row says it, on a card's tile and among those that stand on none. */
export class ModelRow {
  /** @param page what is the page's own: `entryName(key)` the name the entry knows it by */
  constructor(out, reading, page) {
    const key = ModelQueue.outputKey(out.id);
    Object.assign(this, { out, key, reading, page, state: reading.state(out), room: reading.room(out), queue: reading.queue(key) });
    this.name = reading.cells.name(out);
  }

  get look() { return this.state.look; }

  /** Whether a pool's row names it. */
  get named() { return this.reading.uses.get(this.key)?.length > 0; }

  /** `place` — on a tile, its card is said where the tile has two or the model stands on two, and its memory; `bar` — what stands under the name. */
  html({ place = false, size = false, bar = "" } = {}) {
    const { out, key, name, look, reading: { cells, closed }, page } = this, id = escapeHtml(key);
    const copies = cells.copies(out), port = PoolParts.enginePort(out);
    const beside = (copies > 1 ? `<span class="pb-copies" title="${escapeHtml(t("pbCopiesTitle", { n: String(copies) }))}">×${copies}</span>` : "")
      + (port ? `<span class="pb-cell-port">:${port}</span>` : "");
    const chips = PoolParts.closedHtml(closed.get(PoolParts.denyKey(key))) + this.queueHtml()
      + (this.named || this.reading.poolsUnknown ? "" : PoolParts.unusedHtml()) + (place && this.room.label ? PoolParts.gpuHtml(this.room.cards) : "")
      + (size ? `<span class="pb-model-size" data-t="pb-model-size" title="${escapeHtml(this.room.title)}">${escapeHtml(this.room.words)}</span>` : "");
    return `<div class="pb-model machine" data-look="${look}" data-pb-model data-pb-key="${id}" data-pb-node="model:${id}" data-output="${escapeHtml(String(out.id))}"`
      + ` data-name="${escapeHtml(name)}" data-entry-name="${escapeHtml(page.entryName(key))}" data-t="pb-model" data-t-id="${id}" data-t-state="${look}">${PoolParts.pullHtml("model")}`
      + `<span class="pb-model-head">${PoolParts.modelGrabHtml()}${ModelMark.html(look, { grouped: !!this.state.group })}${PoolParts.jobHtml(cells.jobs(out))}<span class="pb-model-name">${PathLine.html(name)}</span>`
      + `${beside}<span class="pb-chips">${chips}</span></span>${bar}</div>`;
  }

  /** Who waits for the model and how many it answers; of one that answers nobody, only who waits. */
  queueHtml() {
    const chip = this.queue.chip(this.state.serves);
    return chip ? `<span class="pb-queue-chip${chip.waiting ? " waiting" : ""}" data-t="pb-queue-chip" title="${escapeHtml(chip.title)}">${escapeHtml(chip.text)}</span>` : "";
  }
}

/** The tile of a card, or of the two cards of one group: its head, the models that stand or start there, and what it says when there are none. */
class CardTile {
  /**
   * @param cards its cards (TileCard)
   * @param group the on-demand group that has them; null — none
   * @param rows its models: those outside the group that stand on it, then the group's in the group's order
   * @param guests every model outside the groups that stands on a card of the tile, one drawn on another card's tile too
   * @param machine whose tile it is (MachineTiles)
   */
  constructor(fields) { Object.assign(this, fields); }

  html() {
    const { cards, group, rows } = this, name = cards.map((card) => card.label).join(", ");
    return `<div class="pb-tile" role="group" tabindex="-1" aria-label="${escapeHtml(name)}" data-t="pb-tile" data-t-id="gpu-${cards[0].index}"`
      + `${group ? ` data-pb-tile-group="${escapeHtml(group.id)}"` : ""}>${cards.map((card, i) => this.headHtml(card, i)).join("")}${this.notesHtml()}`
      + `${this.rowsHtml(rows)}</div>`;
  }

  headHtml(card, i) {
    const name = [card.name, this.group || this.machine.unread ? "" : t("pbTileNoGroup")].filter(Boolean).join(" · ");
    return `<p class="pb-tile-card" data-t="pb-tile-card">${PoolParts.gpuHtml([card.index])}<span>${escapeHtml(name)}</span>${this.sayHtml(card, i)}</p>`;
  }

  /** The one thing at the right of a card's line: what is wrong with the card, else how much of it is free. A narrow column cuts it: the hover has it whole. */
  sayHtml(card, i) {
    const { group, machine } = this, say = (words, more = "", why = []) => `<em dir="auto"${more} title="${escapeHtml([words, ...why].join(". "))}">${escapeHtml(words)}</em>`;
    if (machine.silent) return say(t("pbTileSilent"));
    if (group?.on === false && !i) return say(t("pbMarkGroupOff"), ' class="warn" data-t="pb-tile-news"') + machine.page.switches.buttonHtml(group);
    const barred = this.guestsOn(card).filter((row) => row.look === "bar");
    if (!barred.length) return say(card.room);
    const why = t(barred.every((row) => row.state.holder.stopping) ? "pbTileHeldStops" : "pbTileHeldStays");
    return say(t("pbTileHeld", { name: barred.map((row) => row.name).join(", ") }), ' class="warn" data-t="pb-tile-news"', [why]);
  }

  guestsOn(card) { return this.guests.filter((row) => row.room.cards.includes(card.index)); }

  notesHtml() {
    const { group, rows, guests, cards, machine } = this, { switches } = machine.page;
    if (machine.silent) return "";
    const refusal = group ? switches.refusal(group) : "";
    const line = (html, more = "") => `<p class="pb-tile-note${more ? " warn" : ""}" dir="auto" data-t="pb-tile-note"${more}>${html}</p>`, note = (words, more) => line(escapeHtml(words), more);
    // One of two cards that is drawn on the first: this card has it too. A card's line that names it says so already.
    const away = guests.filter((row) => !rows.includes(row) && row.look !== "bar" && cards.some((card) => row.room.cards.includes(card.index)));
    // Taken in from here, an assembly may wait for its machine first (issue #763): the group is as it was, and the press did not fail. Its name stands
    // apart: the line's direction is its words' and not the first letter's, or an Arabic line that begins with a Latin name is written from the left (#772).
    const joins = (group?.joins || []).map((row) => new OnDemandJoin(row))
      .map((one) => line(`<bdi>${escapeHtml(one.name)}</bdi>: ${escapeHtml(one.words)}`, one.refused ? ' data-t-state="refused"' : ""));
    return (refusal ? note(refusal, ' role="alert"') + switches.waysHtml(group) : "") + joins.join("") + away.map((row) => note(t("pbTileHeld", { name: row.name }))).join("")
      + (rows.length || guests.length ? "" : note(t(group ? "pbTileEmpty" : "pbTileNobody")));
  }

  rowsHtml(rows) {
    const { cards, machine } = this, two = cards.length > 1;
    // A card's memory from its beginning: what the ones that stand on it take, one after another. One drawn on another tile stands here first.
    const taken = new Map(cards.map((card) => [card.index, this.guestsOn(card).filter((row) => !rows.includes(row)).reduce((sum, row) => sum + row.room.on(card.index), 0)]));
    const bars = !machine.silent && cards.every((card) => card.measured);
    return rows.map((row) => row.html({ place: two || row.room.cards.length > 1, size: !machine.silent, bar: bars ? this.barHtml(row, taken) : "" })).join("");
  }

  /** A part for each card of the tile, as long as the card is large: what the model takes of it. */
  barHtml(row, taken) {
    const { cards } = this, percent = (mib, card) => mib / card.total * 100;
    const parts = cards.map((card) => {
      const mib = row.room.on(card.index), from = row.state.stands ? percent(taken.get(card.index), card) : 0;
      if (row.state.stands) taken.set(card.index, taken.get(card.index) + mib);
      const wide = Math.min(percent(mib, card), Math.max(0, 100 - from));
      return `<i style="flex-grow:${card.total}">${mib ? `<s style="left:${RackScale.two(from)}%;width:${RackScale.two(wide)}%"></s>` : ""}</i>`;
    }).join("");
    return `<span class="pb-room${row.room.source === "none" ? " unsaid" : ""}" style="--k:${cards.length > 1 ? 1 : cards[0].share}" aria-hidden="true">${parts}</span>`;
  }
}

/** A machine's block of the column. */
export class MachineTiles {
  /** The looks of each figure of the count, with its word. Every look a machine that speaks can give is in one of them: the figures' sum is its models. */
  static COUNT = { live: "pbCountLive", up: "pbCountUp", held: "pbCountHeld", bar: "pbCountBar", bad: "pbCountBad", off: "pbCountOff", idle: "pbCountIdle", untold: "pbCountUntold" };
  static COUNTED = { down: "live", ending: "live", ask: "held", again: "bad", dead: "bad", unsure: "bad", goff: "off" };

  /** Those that wait for nothing but a person, or of whom nothing is known: folded while no pool names them, under a button with the count in these words. */
  static FOLDED = { off: "pbTileMoreOff", idle: "pbTileMoreIdle", lost: "pbTileMoreLost" };

  /**
   * @param group the machine as the column names it, with its outputs (routers.js localOutputGroups)
   * @param reading what this drawing of the page reads (PoolReading)
   * @param page what is the page's own: `switches` the groups' presses (GroupSwitches), `entryName` (ModelRow)
   * @param open whether every model of the last tile is shown
   */
  constructor({ group, reading, page, open = false }) {
    Object.assign(this, { group, reading, page, open });
    this.node = reading.cells.nodeAt(group.outs[0]);
    this.silent = !this.node || this.node.online === false || !!this.node.waiting;
    this.said = reading.states.groupsOf(this.node);
    this.rows = group.outs.map((out) => new ModelRow(out, reading, page));
    this.tiles = this.place();
    const placed = new Set(this.tiles.flatMap((tile) => tile.rows));
    this.rest = this.rows.filter((row) => !placed.has(row));
    // A button that hides one row saves nothing.
    const quiet = this.rest.filter((row) => Object.hasOwn(MachineTiles.FOLDED, row.look) && !row.named);
    this.quiet = quiet.length > 1 ? quiet : [];
    this.shown = open ? this.rest : this.rest.filter((row) => !this.quiet.includes(row));
  }

  get unread() { return this.said.unread; }

  static live(group) { return `m:${group.key}`; }

  /** The cards' tiles, in the order of the cards' numbers: a group of two cards stands at its first. */
  place() {
    const { node, rows, said: { groups }, reading: { scale } } = this, tiles = [];
    const outside = rows.filter((row) => !row.state.group && row.room.cards.length);
    const cards = new Set([...(node?.gpus || []).map((gpu) => Number(gpu.index)), ...groups.flatMap((group) => group.cards), ...outside.flatMap((row) => row.room.cards)]);
    for (const index of [...cards].sort((a, b) => a - b)) {
      if (tiles.some((tile) => tile.cards.some((card) => card.index === index))) continue;
      const group = groups.find((one) => one.cards.includes(index)) || null, has = group ? [...group.cards].sort((a, b) => a - b) : [index];
      const guests = outside.filter((row) => row.room.cards.some((card) => has.includes(card)));
      const members = rows.filter((row) => group && row.state.group === group).sort((a, b) => group.cells.indexOf(a.state.cell) - group.cells.indexOf(b.state.cell));
      tiles.push(new CardTile({ machine: this, group, guests, cards: has.map((card) => new TileCard(card, node, scale)),
        rows: [...guests.filter((row) => has.includes(row.room.cards[0])), ...members] }));
    }
    return tiles;
  }

  html() {
    const { group, reading } = this, key = escapeHtml(String(group.key)), name = escapeHtml(String(group.name ?? ""));
    const where = group.address && group.address !== group.name ? ` title="${escapeHtml(String(group.address))}"` : "";
    const closed = PoolParts.closedHtml(PoolParts.hostsOf(group).flatMap((host) => reading.closed.get(`host:${host}`) || []));
    // A mark of two signs ("🎧🌐": hearing and translating) is wider than the slot before the names: the machine gives every row the wider one.
    const wide = [...this.tiles.flatMap((tile) => tile.rows), ...this.shown].some((row) => reading.cells.jobs(row.out).includes("speech-translate"));
    return `<article class="pb-host${wide ? " wide-marks" : ""}" data-pb-live="${escapeHtml(MachineTiles.live(group))}" data-pb-machine="${key}" data-t="pb-machine" data-t-id="${key}"${this.silent ? ' data-t-state="silent"' : ""}>`
      + `<div class="pb-src-head">${PoolParts.gripHtml()}<span class="pb-src-icon" aria-hidden="true">${PoolParts.MONITOR}</span><b${where}>${name}</b>${closed}</div>`
      + `${this.countHtml()}${this.tiles.map((tile) => tile.html()).join("")}${this.restHtml()}</article>`;
  }

  countHtml() {
    if (this.silent) return `<p class="pb-count warn" data-t="pb-machine-cells"><span>${ModelMark.html("lost", { beside: true })}<span dir="auto">${escapeHtml(this.silence)}</span></span></p>`;
    const counts = new Map();
    for (const { look } of this.rows) counts.set(MachineTiles.COUNTED[look] || look, (counts.get(MachineTiles.COUNTED[look] || look) || 0) + 1);
    const grouped = this.rows.every((row) => row.look !== "up" || row.state.group);
    const said = Object.keys(MachineTiles.COUNT).filter((look) => counts.has(look)).map((look) => {
      const n = counts.get(look);
      return `<span>${ModelMark.html(look, { beside: true, grouped })}<b>${Counting.of(lang).figure(n)}</b> ${escapeHtml(t(MachineTiles.COUNT[look], { n }))}</span>`;
    });
    return `<p class="pb-count" data-t="pb-machine-cells">${said.join(" ")}</p>`;
  }

  /** Since when nobody hears the machine; one not heard since the controller started has no such moment. */
  get silence() {
    const at = this.node?.lastSeen;
    return at ? t("pbCountSilent", { time: OnDemandWaits.heard(at, this.reading.now) }) : t("pbCountUnheard");
  }

  /** The last tile: the models of no card and no group. */
  restHtml() {
    const { rest, quiet, shown } = this, [title, why] = this.restSaid;
    if (!rest.length) return "";
    const more = quiet.length ? `<button class="pb-more" type="button" dir="auto" data-pb-more="${escapeHtml(MachineTiles.live(this.group))}" data-t="pb-more" aria-expanded="${this.open}">`
      + `${escapeHtml(this.open ? t("pbFewer") : t(MachineTiles.FOLDED[quiet[0].look], { n: quiet.length }))}</button>` : "";
    return `<div class="pb-tile rest" role="group" aria-label="${escapeHtml(title)}" data-t="pb-tile" data-t-id="rest"><p class="pb-tile-card" data-t="pb-tile-card"><span dir="auto">${escapeHtml(title)}</span>`
      + `${why ? `<em class="warn" dir="auto" title="${escapeHtml(why)}">${escapeHtml(why)}</em>` : ""}</p>${shown.map((row) => row.html()).join("")}${more}</div>`;
  }

  /** What the last tile is called, and why nobody knows more. */
  get restSaid() {
    const { groups, unread, why } = this.said;
    if (this.silent) return [t("pbTileRest"), ""];
    if (unread === "reading") return [why, ""];
    return unread ? [t("pbTileIdle"), why] : [t(groups.length ? "pbTileOutside" : "pbTileNoGroups"), ""];
  }
}
