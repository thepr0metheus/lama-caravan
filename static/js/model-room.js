// How much of a machine's cards a local model holds, or takes when it starts (issue #754): the figure at the right of its row on a card's tile, the
// bar under its name, and the facts of the panel below.
//
// One that stands is measured now, by its processes on each card (`gpuMem` of the machine's report); its last run says the figure where nobody measured
// it. One that does not stand is said by its last run (`lastRun` of the group's answer), with what is known of that figure: measured as the assembly
// is set now, or before its settings changed. One that never ran has no figure, and that is said in words, never drawn as nothing taken.
import { CardRoom } from "./placement.js";
import { CellMemory } from "./cell-memory.js";
import { MachineSize } from "./machine-size.js";
import { OnDemandGroup, OnDemandWaits } from "./on-demand.js";
import { t } from "./i18n.js";

export class ModelRoom {
  /** What the figure says of the model beside it, by its look. */
  static TAILS = { up: "pbSizeStarts", down: "pbSizeLeaves", ending: "pbMarkEnding", bar: "pbMarkBar" };

  constructor(state) {
    this.state = state;
    const { cell, look } = state;
    this.run = cell?.lastRun || {};
    this.last = (Array.isArray(this.run.vramMiB) ? this.run.vramMiB : []).map(({ card, mib }) => ({ card: Number(card), mib: CardRoom.said(mib) }));
    // An assembly of a group on its way up holds a part of what it takes: its last run says the whole.
    this.now = state.stood || (state.stands && !(look === "up" && cell)) ? this.standing() : null;
    this.spots = this.now || this.expected();
  }

  /** What its processes hold on each card now, its copies together, in the cards' order. */
  standing() {
    const held = new Map();
    for (const server of this.state.servers) {
      for (const { i, mib } of CellMemory.cards(server)) held.set(Number(i), (held.get(Number(i)) || 0) + mib);
    }
    const { group, cell } = this.state;
    if (!held.size && group) for (const card of group.cardsOf(cell.cellId)) held.set(card, 0);
    if (!held.size && Number.isInteger(cell?.card)) held.set(cell.card, 0);
    return [...held].sort(([a], [b]) => a - b).map(([card, mib]) => ({ card, mib: mib > 0 ? mib : this.lastOn(card), measured: mib > 0 }));
  }

  /** What its last run held on `card`: of a model of one card, wherever it ran; null — nobody measured. */
  lastOn(card) {
    return this.last.length > 1 ? this.last.find((one) => one.card === card)?.mib ?? null : this.last[0]?.mib ?? null;
  }

  /** The cards a start would take and what it takes of each. */
  expected() {
    const { group, cell } = this.state;
    if (!group) return [];
    const pair = cell.cardFit?.pair;
    if (Array.isArray(pair)) return pair.map((card) => ({ card, mib: this.last.find((one) => one.card === card)?.mib ?? null }));
    const ran = this.last.find((one) => group.cards.includes(one.card))?.card;
    const card = [cell.goes?.card, cell.place?.card, ran, cell.cardFit?.takes?.[0], group.cards.length === 1 ? group.cards[0] : null].find(Number.isInteger);
    return card === undefined ? [] : [{ card, mib: this.lastOn(card) }];
  }

  get cards() { return this.spots.map((spot) => spot.card); }

  /** «GPU 1», «GPU 0 + 1»; "" — on no card. */
  get label() { return this.cards.length ? `GPU ${this.cards.join(" + ")}` : ""; }

  /** Of `card` alone, MiB; 0 — nothing of it, or nobody measured. */
  on(card) { return this.spots.find((spot) => spot.card === card)?.mib || 0; }

  /** All of it together; null — not said of one of its cards, or of none. */
  get mib() {
    const said = this.spots.map((spot) => spot.mib);
    return said.length && !said.includes(null) ? said.reduce((sum, mib) => sum + mib, 0) : null;
  }

  /** Whose the figure is: `now` — measured on the cards, `last` — its last run's, `stale` — of a run before its settings changed, `none`. */
  get source() {
    if (this.mib === null) return "none";
    if (this.now?.every((spot) => spot.measured)) return "now";
    if (this.run.state === "stale") return "stale";
    return this.run.formerVersion ? "former" : "last";
  }

  /** «30,9»: the figure alone, for words that say the unit after the card's own memory. */
  get figure() {
    const gib = this.mib / 1024;
    return gib >= 100 ? String(Math.round(gib)) : MachineSize.figure(gib);
  }

  /** «30,9 ГиБ», or that nobody measured it. */
  get size() { return this.mib === null ? t("pbSizeNever") : t("trainGib", { n: this.figure }); }

  /** Give both the memory and the start time the origin of their measurement. */
  describe(size, source = this.source) {
    if (source === "stale") return t("pbSizeStale", { size });
    if (source === "former") return t("pbSizeFormer", { size, version: this.run.formerVersion });
    return size;
  }

  /** The figure at the right of the model's row: the memory, and what is to be known of it or of the model. */
  get words() {
    const { look, parked } = this.state, tail = ModelRoom.TAILS[look];
    if (this.source === "none") return tail ? `${this.size} · ${t(tail)}` : this.size;
    if (tail) return `${this.size} · ${t(tail)}`;
    if (this.source === "stale" || this.source === "former") return this.describe(this.size);
    return parked && this.load ? `${this.size} · ${this.load}` : this.size;
  }

  static TITLES = { now: "pbSizeNowTitle", last: "pbSizeLastTitle", former: "pbSizeFormerTitle", stale: "pbSizeStaleTitle" };

  get title() {
    const { source } = this;
    if (source !== "none") return t(ModelRoom.TITLES[source], { version: this.run.formerVersion });
    return t(this.state.serves ? "pbSizeUnsaidTitle" : "pbSizeNeverTitle");
  }

  /** What its last start took: `{seconds, stale}` — `stale`: its settings changed since; null — nobody measured. */
  get took() { return OnDemandGroup.start(this.state.cell); }

  /** The same in words: «≈25 с», with a word where its settings changed since; "" — nobody measured. */
  get load() {
    const { took } = this;
    if (!took) return "";
    const time = OnDemandWaits.approx(took.seconds);
    return this.describe(time, took.stale ? "stale" : took.formerVersion ? "former" : "last");
  }
}
