// A machine's model in the panel under Routing (issue #754): in one phrase what it does and what comes of a request, under it why, then what it takes of
// which card, who stands there now, when it gives the card up — and its queue, as model-queue.js draws it.
//
// What the model does is decided in model-state.js, what it takes in model-room.js, and the marks' words are the marks' own (model-mark.js). Here are
// only the phrases a mark has no room for: a live model nobody will move off its card, a parked one whose card an assembly outside the group holds, one
// nobody measured. What the phrase says the queue below does not say again.
import { CellError } from "./cell-error.js";
import { t } from "./i18n.js";
import { ModelMark } from "./model-mark.js";
import { QueueTime } from "./model-queue.js";
import { OnDemandTalk } from "./on-demand-talk.js";
import { PoolParts } from "./pool-parts.js";
import { TileCard } from "./pool-tiles.js";
import { RackFace } from "./rack-face.js";
import { escapeHtml } from "./utils.js";

export class ModelPanel {
  /** The looks of a model that holds its card, and of one that would take it: beside these a person sees who stands there now. */
  static HOLDS = ["live", "down", "ending", "bar"];
  static COMES = ["held", "ask", "up", "bad", "again", "dead", "unsure"];

  /** What the panel says otherwise than the mark's own two words. */
  static PHRASES = {
    live: (one) => one.livePhrase,
    held: (one) => one.parkedPhrase,
    ask: (one) => one.parkedPhrase,
    down: () => t("pbDockDown"),
    bar: ({ state: { holder } }) => t("pbDockTwo", { first: ModelMark.say("bar"), second: t(holder.stopping ? "pbDockBarStops" : "pbDockBarStays") }),
    bad: (one) => one.failedPhrase,
    idle: () => t("pbDockIdle"),
  };

  /**
   * @param out the router's output of the model
   * @param machine the machine it stands on, with its other outputs (PoolReading.machines)
   * @param reading what this drawing of the page reads (PoolReading)
   * @param page what is the page's own: `switches` (GroupSwitches), `queue({serves, why})` the markup of the model's queue, `side` the queue's settings
   */
  constructor({ out, machine, reading, page }) {
    const state = reading.state(out), room = reading.room(out);
    Object.assign(this, { out, machine, reading, page, state, room, look: state.look, group: state.group, cell: state.cell });
    this.cards = room.cards.map((index) => new TileCard(index, state.node, reading.scale));
  }

  html() {
    return `<div class="pb-queue-wrap"><div class="pb-queue-main">${this.stateHtml()}<div class="pb-queue-live" data-pb-scroll="dock">${this.queueHtml()}</div></div>${this.page.side}</div>`;
  }

  stateHtml() {
    const { look, group, page } = this, off = ["goff", "ending"].includes(look);
    const line = ([words, tone]) => (words ? `<p class="pb-dock-why ${tone}" dir="auto" data-t="pb-dock-why">${escapeHtml(words)}</p>` : "");
    return `<div class="pb-dock-cell" data-t="pb-dock-cell" data-t-state="${look}"><p class="pb-dock-line">${ModelMark.html(look, { beside: true, grouped: !!group })}`
      + `<b class="pb-dock-phrase" dir="auto" data-t="pb-dock-say">${escapeHtml(this.phrase)}</b>`
      + `${off ? page.switches.buttonHtml(group, { hook: "pb-dock-switch", text: t("pathEnableGroup") }) : ""}</p>`
      + `${line(this.why)}<dl class="pb-facts" data-t="pb-dock-facts">${this.facts.map((fact) => ModelPanel.factHtml(fact)).join("")}</dl></div>`;
  }

  static factHtml([key, html, look = ""]) {
    return `<div class="pb-fact${look && ` ${look}`}" data-t="pb-dock-fact" data-t-id="${key}"><dt>${escapeHtml(t(key))}</dt><dd dir="auto">${html}</dd></div>`;
  }

  /** Whether nobody hears the proxy: then nobody knows who waits, nor when a live model gives its card up. */
  get mute() { return this.reading.silent || !!this.group?.quiet; }

  // ── the phrase ──────────────────────────────────────────────────────

  get phrase() { return ModelPanel.PHRASES[this.look]?.(this) ?? ModelMark.say(this.look, !!this.group); }

  /** A live model answers; whether it stays on its card is another thing: one of a group gives it up, one a person started does not. */
  get livePhrase() {
    if (this.mute || (!this.group && this.state.unread)) return this.cards.length ? t("pbDockLiveCard") : ModelMark.sentence(ModelMark.word("live"));
    return this.group ? ModelMark.say("live") : t("pbDockLiveHand");
  }

  /** A parked one nobody measured comes up on a card that everybody has left (issue #751). */
  get parkedPhrase() {
    const { look, room, state } = this, asked = look === "ask";
    const first = state.jammed && !(asked && this.cleared) ? t("pbDockJam") : asked ? t("pbDockAsk") : ModelMark.say("held");
    const size = { none: "pbDockNever", stale: "pbDockStale" }[room.source];
    return size ? t("pbDockTwo", { first, second: t(size) }) : first;
  }

  /** Whether the controller itself stops every assembly outside the group that stands in this one's way: then it comes up with nobody's help. */
  get cleared() {
    const { group, cell } = this, { pair, takes } = cell.cardFit || {};
    const leaves = (card) => group.heldBy.filter((one) => !one.cards || one.cards.includes(card)).every((one) => one.stopping);
    return pair ? pair.every(leaves) : (takes || group.cards).some(leaves);
  }

  get failedPhrase() {
    const left = this.cell?.waits?.retryAt - this.reading.now;
    return left > 0 ? t("pbDockBadFor", { time: QueueTime.left(left) }) : ModelMark.say("bad");
  }

  /** Whether its group refuses its requests for the silence of its machine (issue #761). */
  get unheard() { return this.cell?.waits?.reason === "silent"; }

  /** The line under the phrase, `[words, tone]`: why it does not start, since when its machine is silent, why nobody knows whether it would start, why
   *  «Switch on» was refused. */
  get why() {
    const { state, look, group, cell, reading, page } = this;
    if (state.failed) return [this.fell, "bad"];
    if (this.unheard) return [group.whyWords(cell), "warn"];
    if (look === "idle") return [reading.states.groupsOf(state.node).why, "warn"];
    return [group ? page.switches.refusal(group) : "", "warn"];
  }

  /** Why it does not start: what keeps every card of its group from it, in the words of the machine's page; the words of its group; or what its machine
   *  keeps of the fall. */
  get fell() {
    const { state, group, cell } = this;
    if (state.fitsNoCard) return OnDemandTalk.of(group, cell).unfit;
    if (group?.failed(cell)) return group.whyWords(cell);
    const server = state.servers.find((one) => one.phase === "failed") || state.servers[0], { crash } = server || {};
    // What it died of alone: behind it the machine writes why it does not raise it by itself, and the phrase above says who does.
    return t("onDemandWhyFailed", { why: CellError.classify(crash?.refused ? crash.reason : server?.lastError, crash?.tail).friendly });
  }

  // ── the facts, each `[its name's key, markup, class]` ───────────────

  get facts() { return [this.card, this.memory, this.load, this.beside, this.shut, this.yields].filter(Boolean); }

  get card() {
    const { cards, group, state } = this;
    if (cards.length) return [cards.length > 1 ? "pbFactCards" : "pbFactCard", cards.map((card) => [PoolParts.gpuHtml([card.index]), escapeHtml(card.name)].filter(Boolean).join(" · ")).join(", ")];
    return group ? ["pbFactCard", escapeHtml(t("pbMarkLost"))] : ["pbFactGroup", escapeHtml(t(state.unread ? "pbMarkLost" : "pbFactNoGroup"))];
  }

  /** Of a silent machine no figure is told: it is of the time the machine was heard. */
  get memory() {
    const { cards, group, look, room } = this;
    if (look === "lost" || !(cards.length || group)) return null;
    return [ModelPanel.HOLDS.includes(look) ? "pbFactHolds" : "pbFactTakes", escapeHtml(room.source === "none" ? t("pbFactNever") : this.share)];
  }

  /** «30,9 из 31,8 ГиБ»: its memory out of its cards' own, and that it was measured before its settings changed. */
  get share() {
    const { cards, room } = this, totals = cards.map((card) => card.total), known = totals.length > 0 && totals.every((mib) => mib > 0);
    const size = known ? t("pbFactOf", { size: room.figure, total: RackFace.amount(totals.reduce((sum, mib) => sum + mib, 0) * 2 ** 20) }) : room.size;
    return room.source === "stale" ? t("pbSizeStale", { size }) : size;
  }

  get load() { return this.state.parked ? ["pbFactLoad", escapeHtml(this.room.load || t("pbFactNever"))] : null; }

  /** Who stands on the cards it would take. */
  get beside() {
    const { cards, look, machine, reading } = this, mine = cards.map((card) => card.index);
    if (!cards.length || !ModelPanel.COMES.includes(look)) return null;
    const there = machine.outs.filter((out) => out !== this.out && reading.state(out).stands && reading.room(out).cards.some((card) => mine.includes(card)));
    return [cards.length > 1 ? "pbFactOnMany" : "pbFactOn", there.map((out) => `<bdi dir="ltr">${escapeHtml(reading.cells.name(out))}</bdi>`).join(", ") || escapeHtml(t("pbFactNobody")), "names"];
  }

  get shut() {
    const words = this.reading.shut(PoolParts.key({ output: this.out.id }));
    return words ? ["pbFactShut", escapeHtml(words)] : null;
  }

  /** When a live model of a group gives its card up: the group's own two figures, once there is somebody to give it to. */
  get yields() {
    const { group, look } = this;
    if (look !== "live" || !group) return null;
    const time = (seconds) => (seconds % 60 ? QueueTime.left(seconds) : t("pbQueueMin", { n: String(seconds / 60) }));
    const wait = group.waitSeconds, slice = time(group.sliceMinutes * 60);
    const words = !this.wanted ? t("pbFactNobodyWaits") : wait ? t("pbFactYieldsAfter", { wait: time(wait), slice }) : t("pbFactYieldsAtOnce", { slice });
    return ["pbFactYields", escapeHtml(words)];
  }

  /** Whether a parked one of the group may come up on a card of this one; where nobody said which cards take it, any may. */
  get wanted() {
    const { group, reading } = this, mine = this.cards.map((card) => card.index);
    return group.cells.some((one) => {
      const found = reading.output(one.output), fits = one.cardFit?.pair || one.cardFit?.takes;
      return !!found && reading.state(found.out).parked && (!fits || fits.some((card) => mine.includes(card)));
    });
  }

  // ── the queue ───────────────────────────────────────────────────────

  /** The places are counted as on the model's tile: of one that answers. Why its requests do not wait is not said again where the line over the queue says it. */
  queueHtml() {
    const { state, group, page } = this;
    if (this.mute) return `<div class="pb-queue-head" data-t="pb-queue-mute">${escapeHtml(t("pbQueueMute"))}</div>`;
    return page.queue({ serves: state.serves, why: !state.failed && !this.unheard && group?.on !== false });
  }
}
