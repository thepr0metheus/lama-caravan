// What the page says to a person who writes to an assembly of a switched-on on-demand group (issue #746): over the message field, before the
// message goes, and under a message that waits.
//
// The assembly may stand: the caravan puts it on its card when a message comes, by the rule it has for the programs' requests. So the field is
// open whatever the assembly does now, and the words over it answer what a person asks before writing: does it work, who is on the card, how
// long will it take. The controller says all of it in the group's answer — where a request of the assembly would go now (`goes`), who leaves the card
// for it and when, or why nobody does (`place`, issue #751), what waits and why (`waits`), who is on the card (`switch.lanes`), what its last start took
// (`lastRun`), why no card takes it (`cardFit`) — and the page only puts it in words: one table of states (`SAYS`), and the strip of the swap is the one Routing draws (OnDemandSwap, issue #743).
//
// The table is the plan's, accepted on 2026-12-22 (#746, section 4); scripts/test_js_on_demand_talk.py holds every row of it by the words seen.
import { Counting } from "./i18n-data.js";
import { CheckRun } from "./check-run.js";
import { lang, t } from "./i18n.js";
import { OnDemandGroup, OnDemandPlace, OnDemandSwap, OnDemandWaits } from "./on-demand.js";
import { escapeHtml } from "./utils.js";

export class OnDemandTalk {
  /** The talk of `cell`, an assembly of `group`; null — the page talks to it as to any assembly: the group is off, or does not read, or the
   *  controller is one of before the switch, or the assembly is gone. `silent`: its machine does not answer, and the rule decides nothing of it
   *  (rust/crates/admin/src/fleet/on_demand/plan.rs); `running`, `loading`: what its machine says it does — the group's own answer says only
   *  that it has its card. */
  static of(group, cell, { silent = false, running = false, loading = false } = {}) {
    return group?.on === true && !group.unreadable && cell && !cell.gone ? new OnDemandTalk(group, cell, { silent, running, loading }) : null;
  }

  constructor(group, cell, machine) {
    const now = OnDemandTalk.now(group, cell);
    Object.assign(this, { group, cell: now, said: cell.waits, place: new OnDemandPlace(group, now) }, machine);
  }

  /** The assembly with what goes on at its card in `waits`. The controller names the failure of its last start there before anything else, for as
   *  long as it keeps it (`wait_reason`, rust/crates/admin/src/fleet/on_demand/marks.rs): the card is cleared for the assembly, or it starts there,
   *  and `waits` still says «failed». The card itself says it then (`lanes`), and this puts it in the words `waits` has for it with no failure. */
  static now(group, cell) {
    const lane = cell.waits?.reason === "failed" ? group.lanes.find((one) => one.next === cell.cellId) : null;
    if (!["starting", "draining"].includes(lane?.state)) return cell;
    const { state: reason, card, since } = lane;
    const leaving = group.cells.filter((one) => one.waits?.reason === "leaving" && one.waits.next === cell.cellId);
    const holders = (leaving.length ? leaving : lane.holders.slice(0, 1)).map((one) => one.cellId);
    const start = OnDemandGroup.start(cell);
    return { ...cell, waits: { reason, card, since, holder: holders[0], holders, expectSeconds: start?.stale ? null : start?.seconds } };
  }

  /** Each state's words: the first of them are read first, over the others. A state with none is one the page has nothing to add to. `sent` — they
   *  stand under a message that waits. */
  static SAYS = {
    // Its messages are refused at once from the moment the controller says so (issue #761); until then they wait.
    silent: ({ said, group, cell }) => [said?.reason === "silent" ? t("onDemandTalkSilentSince", group.why(cell).vars) : t("onDemandTalkSilent")],
    quiet: () => [t("onDemandTalkQuiet")],
    // The run on its card is a check's own and answers the check alone; a message stops it, and comes to the build as it is saved (#778).
    checked: (talk) => [t("onDemandTalkChecked"), talk.lastFailure, talk.start],
    on: () => [],
    starting: (talk) => [talk.onCard("onDemandTalkStarting"), talk.lastFailure, talk.start],
    loading: (talk) => [talk.onCard("onDemandTalkLoading"), talk.lastFailure],
    leaving: (talk) => [talk.onCard("onDemandTalkLeaving"), talk.next],
    free: (talk) => [talk.stands, talk.lastFailure, t("onDemandTalkFree"), talk.start],
    busy: (talk) => [talk.stands, talk.lastFailure, ...talk.residents, talk.start],
    stuck: (talk, sent) => [t("onDemandTalkStuck"), ...talk.residents, t(sent ? "onDemandTalkCancelOrStop" : "onDemandTalkStopAnother"), talk.start],
    held: (talk) => talk.held,
    unreported: ({ cell }) => [OnDemandTalk.MISSES.unreported(cell.goes)],
    none: (talk) => [talk.unfit],
    failed: (talk) => [talk.lastFailure || t("onDemandTalkFailed", { why: t("onDemandTalkWhyUnsaid") }), talk.barred, talk.again],
    unsaid: (talk) => [talk.lastFailure],
  };

  /** Where the group's answer says a message would go on: the assembly has its card, and `waits` says what goes on there. The card is promised
   *  to it while the one on it still answers («draining»): it stands yet. */
  static ON = { starting: "starting", draining: "busy", leaving: "leaving" };

  /** The states whose first words the line of a message that waits says itself («the model is coming onto the card»), or which would be untrue
   *  under it («write to it»). */
  static LINE_SAYS = ["starting", "loading", "free", "busy", "stuck"];

  get state() {
    if (this.silent) return "silent";
    if (this.group.quiet) return "quiet";
    if (CheckRun.apart(this.cell.check)) return "checked";
    const reason = this.cell.goes?.reason;
    if (reason === "busy" && this.keeps) return "stuck";
    if (reason !== "on") return Object.hasOwn(OnDemandTalk.SAYS, reason) ? reason : "unsaid";
    return OnDemandTalk.ON[this.cell.waits?.reason] || (this.running ? "on" : this.loading ? "loading" : "unsaid");
  }

  /** The assembly comes onto its card at this moment. */
  get loads() { return ["starting", "loading"].includes(this.state); }

  /** It comes there whatever becomes of the message: its process is on the way, and the caravan takes no such start back. Before that the card is only
   *  promised to it, and a start that waits for the card's memory goes with the last message for it; one on two cards goes so until it answers
   *  (`revoked`, rust/crates/admin/src/fleet/on_demand/pairs.rs). */
  get comes() { return this.loading && this.loads && !OnDemandPlace.paired(this.cell); }

  words(sent = false) { return OnDemandTalk.SAYS[this.state](this, sent).filter(Boolean); }

  /** The words over the field: "" where there are none. No live region: they change by themselves, and a reader of the page is not interrupted. `told` — the
   *  sentences the line right under them says already, why a message came back (cell-chat.js MessageEnd): one reason is not said twice (#772). */
  html(told = []) {
    const [head, ...more] = this.words().filter((words) => !told.includes(words));
    if (!head) return "";
    return `<div class="cw-chat-over" id="${escapeHtml(this.id)}" data-t="cell-chat-over" data-t-state="${this.state}"><strong>${escapeHtml(head)}</strong>`
      + `${more.length ? ` <span>${escapeHtml(more.join(" "))}</span>` : ""}</div>`;
  }

  /** The name the field is described by. */
  get id() { return `cell-chat-over-${this.cell.cellId}`; }

  /** What stands under a message that waits: the strip of the swap, as Routing draws it, with why the last start failed where it did, or the reason
   *  in words. */
  waitHtml() {
    const { swap } = this;
    const why = swap ? this.lastFailure : this.why;
    return (swap ? swap.html() : "") + (why ? `<p class="cw-chat-why" data-t="cell-chat-why">${escapeHtml(why)}</p>` : "");
  }

  /** The strip of the swap; null — none is to be said, or nobody decides one now. */
  get swap() { return this.silent || this.group.quiet ? null : OnDemandSwap.of(this.group, this.cell); }

  /** The rule takes nobody off the card for it: the room is not enough even so. */
  get keeps() { return this.place.said?.why === "no-room"; }

  /** Nobody leaves the card for it again: with these settings it did not start on a card given to it alone. */
  get barred() { return this.place.said?.why === "failed" ? t("onDemandTalkBarred") : ""; }

  get why() {
    const { state, place: { said } } = this;
    const words = this.words(true).slice(OnDemandTalk.LINE_SAYS.includes(state) ? 1 : 0).join(" ");
    // A last failure still kept is no reason of this wait: the start is tried again (`Goes::of`), and the words name both.
    const queued = ["free", "busy"].includes(state) && !this.lastFailure ? this.group.whyWords(this.cell) : "";
    if (!said?.alone && said?.why !== "unmeasured") return queued || words;
    // The queue's words say that there is no room, and not why all of them leave, nor who will not: a person has something to do about it.
    return this.cell.waits?.reason === "behind" ? `${queued}. ${words}` : words;
  }

  onCard(key) { return t(key, { card: this.place.cards.join(", ") }); }

  /** It stands, and a message brings it onto its card; no card is named where the rule may clear any of several. */
  get stands() {
    return this.place.cards.length > 1 && !OnDemandPlace.paired(this.cell) ? t("onDemandTalkStandsAny") : this.onCard("onDemandTalkStands");
  }

  get start() {
    const start = OnDemandGroup.start(this.cell);
    if (!start) return t("onDemandTalkStartUnmeasured");
    return t(start.stale ? "onDemandTalkStartStale" : "onDemandTalkStart", { time: OnDemandWaits.approx(start.seconds) });
  }

  /** Why the rule does not know what an assembly needs, by the state of its last run. Any other one that says no figure says no reason either. */
  static UNWEIGHED = { stale: "onDemandTalkWhyChanged", unmeasured: "onDemandTalkWhyNew" };

  /** Who is on its card, by name, and what becomes of them when a message comes: as the controller says it, and no word where it says none yet. */
  get residents() {
    const { group, cell, place } = this, { others, names, said, leaving } = place, many = others.length > 1;
    if (!others.length) return [t("onDemandTalkBusyUnsaid")];
    const here = many ? t("onDemandTalkOnMany", { card: place.cards.join(", "), names }) : t("onDemandTalkOn", { name: names });
    if (this.keeps) {
      const lacks = OnDemandWaits.lacks(said, (id) => group.name(id));
      if (lacks) return [here, t(many ? "onDemandTalkKeepsAllLack" : "onDemandTalkKeepsLack", { lacks })];
      return [here, t(many ? "onDemandTalkKeepsAll" : "onDemandTalkKeeps")];
    }
    // One the rule never takes off its card, and what a person does about it.
    if (said?.why === "unmeasured") return [many ? here : "", ...said.cells.flatMap((id) => [t("onDemandTalkStaysUnweighed", { name: group.name(id) }), t("onDemandTalkStopIt")])];
    if (said?.alone && leaving?.length) return [t("onDemandTalkAlone", { why: t(OnDemandTalk.UNWEIGHED[cell.lastRun?.state] || "onDemandTalkWhyUnsaid"), names: group.names(leaving) })];
    if (leaving && !leaving.length) return [here, t("onDemandTalkFits")];
    if (leaving && leaving.length < others.length) return [here, t("onDemandTalkTakesOff", { names: group.names(leaving) })];
    return [here, leaving || place.pairs ? t(many ? "onDemandTalkGiveAll" : "onDemandTalkGives") : ""];
  }

  /** Who the card goes to after this one; "" where the controller names nobody. */
  get next() {
    const name = this.group.name(this.cell.waits.next);
    return name ? t("onDemandTalkNext", { name }) : "";
  }

  get held() {
    const holders = this.cell.waits?.heldBy || this.group.heldBy;
    if (!holders.length) return [t("onDemandTalkBusyUnsaid")];
    if (holders.length > 1) return [t("onDemandTalkHeldMany", { held: OnDemandWaits.heldWords(holders) }), t("onDemandTalkHeldManyRule")];
    const [{ name, cellId, cards }] = holders;
    return [t("onDemandTalkHeld", { card: Array.isArray(cards) ? cards.join(", ") : "?", name: name || cellId }), t("onDemandTalkHeldRule")];
  }

  /** When a message starts it again, where that is no matter of a moment (issue #755). */
  get again() {
    const time = this.group.retryTime(this.cell);
    return time ? t("onDemandTalkRetryAt", { time }) : "";
  }

  /** The last start failed, in the engine's own words, or a person stopped it as it loaded; "" where the controller keeps none. */
  get lastFailure() {
    const { said } = this;
    if (said?.reason === "failed" && said.stopped) return t("onDemandTalkStopped");
    return said?.reason === "failed" ? t("onDemandTalkFailed", { why: OnDemandTalk.bare(said.error) || t("onDemandTalkWhyUnsaid") }) : "";
  }

  /** Whether a message ended by the very failure the group keeps: a person stopped the load, or the words are the same. The refusal of an assembly nobody
   *  leaves a card for again adds that to them, in English; the group says it in the page's language (`barred`). */
  failedBy({ key, error }) {
    const { said } = this;
    if (said?.reason !== "failed") return false;
    return said.stopped ? key === "onDemandWhyStopped" : !!said.error && String(error ?? "").startsWith(said.error);
  }

  /** Whether the start under way went on already at the moment `at` of the controller's clock; not, where nobody says when it began. */
  startedBy(at) {
    const { cell, group } = this, lane = group.laneOf(cell.cellId);
    const since = Number(cell.waits?.since ?? lane?.holders.find((one) => one.cellId === cell.cellId)?.since);
    return since > 0 && at !== null && since <= at;
  }

  /** Words that go inside a sentence: without the full stop they came with. */
  static bare(words) { return String(words || "").trim().replace(/\.$/, ""); }

  /** Why no card of the group takes it: card by card, with the figures the controller weighed. Only a want of memory is «does not fit». */
  get unfit() {
    const fit = this.cell.cardFit || {}, { refused = [] } = fit;
    return t(refused.length && refused.every((miss) => miss.reason === "small") ? "onDemandTalkNoRoom" : "onDemandTalkNoCard", { why: OnDemandTalk.missed(fit) });
  }

  /** The reasons of a `cardFit` no card takes, card by card, as words inside a sentence. The window that moves builds to another version asks too (#760). */
  static missed({ refused = [], needMiB, words }) {
    return refused.map((miss) => OnDemandTalk.MISSES[miss.reason]?.(miss, needMiB)).filter(Boolean).join("; ") || OnDemandTalk.bare(words) || t("onDemandTalkWhyUnsaid");
  }

  /** The controller's reasons of one card (`CardMiss`, rust/crates/admin/src/fleet/on_demand/placement.rs). */
  static MISSES = {
    small: ({ card, totalMiB }, need) => t("onDemandTalkMissSmall", { card, total: OnDemandTalk.gib(totalMiB), need: OnDemandTalk.gib(need) }),
    unsized: ({ card }) => t("onDemandTalkMissUnsized", { card }),
    unreported: ({ card }) => t("onDemandTalkMissUnreported", { card }),
    fp4: ({ card, name }) => t("onDemandTalkMissFp4", { card, name }),
    settings: ({ card, setCard }) => (Number.isInteger(setCard) ? t("onDemandTalkMissSettings", { card, set: setCard }) : t("onDemandTalkMissNoCard")),
  };

  static gib(mib) { return t("trainGib", { n: Counting.of(lang).figure(Number((Number(mib) / 1024).toFixed(1))) }); }
}
