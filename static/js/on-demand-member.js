import { OnDemandGroup, OnDemandWaits } from "./on-demand.js";
import { t } from "./i18n.js";

/** One assembly of a group as the list says it: what it does now, in one word (`state`) and in its `words`. Read off the
 *  group's answer and the page's clock (OnDemandGroup's `now`), and from nothing else: the words move on the monitor's beat because the clock
 *  does, and the controller's next answer moves it again. */
export class OnDemandMember {
  /** `group` — an OnDemandGroup; `cell` — one assembly of its answer. */
  constructor(group, cell) {
    Object.assign(this, { group, cell: cell || {}, id: String(cell?.cellId || "") });
  }

  /** The order the assemblies of a group stand in (the mockup: «на карте, ждёт, стоит»): the ones on the card, the ones moving onto it or off
   *  it, the ones whose requests wait, a failed one, those of a silent machine, the ones that stand, and last one the fleet no longer has. */
  static ORDER = ["card", "leaving", "coming", "noroom", "waiting", "failed", "silent", "stand", "gone"];

  /** The look of the line by the state: a table, not a branch (machine.css `.on-demand-list-why--…`). */
  static LOOKS = { card: "card", leaving: "swap", coming: "swap", noroom: "noroom", waiting: "wait", failed: "bad", silent: "wait", stand: "stand", gone: "gone" };

  /** What it does now, in one word. A failed start the controller says either by its mark or by the reason its requests hear (`waits`). */
  get state() {
    const { group, cell, id } = this;
    const reason = cell.waits?.reason;
    if (cell.gone) return "gone";
    // Its machine is not heard (issue #761): what its last report said of the process is known no more.
    if (reason === "silent") return "silent";
    if (cell.run) {
      if (cell.run.state === "leaving") return "leaving";
      if (cell.run.state === "starting") return "coming";
      if (reason === "no-room") return "noroom";
      if (Number(group.queue(cell)?.waiting) > 0) return "waiting";
      return ["running", "ready"].includes(cell.run.state) ? "card" : "stand";
    }
    if (group.failed(cell)) return "failed";
    if (reason === "failed") return cell.mark === "open" ? "card" : "stand";
    if (reason === "leaving") return "leaving";
    if (reason === "no-room") return "noroom";
    const lane = group.laneOf(id);
    if (lane?.next === id || reason === "starting" || reason === "draining") return "coming";
    if (lane?.state === "leaving" && lane.holders.length === 1) return "leaving";
    if (lane || cell.mark === "open") return "card";
    if (Number(group.queue(cell)?.waiting) > 0 || reason) return "waiting";
    return "stand";
  }

  get rank() {
    return OnDemandMember.ORDER.indexOf(this.state);
  }

  get look() {
    return OnDemandMember.LOOKS[this.state] || "stand";
  }

  get lineId() {
    return `${this.group.id}|${this.id}`;
  }

  nameMode(calling = false) {
    if (calling) return "cycle";
    if (this.state === "failed") return "status";
    return this.state === "stand" || this.state === "gone" ? "name" : "cycle";
  }

  get timeMs() {
    return this.group.now === null ? Date.now() : Math.round(this.group.now * 1000);
  }

  /** The words of each state, in the page's language. */
  static WORDS = {
    card: () => t("onDemandListOnCard"),
    leaving: () => `${t("onDemandListLeaving")} · ${t("onDemandListFinishing")}`,
    coming: (m) => `${t("onDemandListComing")} · ${m.startWords()}`,
    noroom: () => t("onDemandListNoRoom"),
    waiting: (m) => m.waitWords(),
    failed: (m) => m.group.whyWords(m.cell),
    silent: () => t("pbRowSilent"),
    stand: () => "",
    gone: () => t("onDemandGone"),
  };

  get words() {
    const words = OnDemandMember.WORDS[this.state](this);
    if (this.cell.run) return words;
    const cards = this.group.cardsOf(this.id);
    return cards.length > 1 ? `${words} · GPU ${cards.join(" + ")}` : words;
  }

  /** The hover of the line: why its requests wait or why the fleet no longer has it. */
  get title() {
    if (this.cell.gone) return String(this.cell.gone);
    return this.group.whyWords(this.cell);
  }

  /** What its last start took (OnDemandGroup.start): measured, measured before its settings changed, or never — said, never a zero. */
  startWords() {
    const took = OnDemandGroup.start(this.cell);
    if (!took) return t("onDemandStartUnmeasured");
    return t(took.stale ? "onDemandListStartStale" : "onDemandListStart", { time: OnDemandWaits.approx(took.seconds) });
  }

  /** One whose requests wait: how many and how long the oldest has waited, as the proxy counts them; the word alone where the controller says
   *  they wait and the proxy gave no count. */
  waitWords() {
    const waits = t("onDemandListWaiting");
    const n = Number(this.group.queue(this.cell)?.waiting) || 0;
    if (!(n > 0)) return waits;
    const requests = t("onDemandListRequests", { n });
    const waited = this.group.waited(this.cell);
    return `${waits} · ${waited ? t("onDemandListWaited", { requests, time: waited }) : requests}`;
  }
}
